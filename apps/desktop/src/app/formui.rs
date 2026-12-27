//! 表单引擎接线：配置缓存 + 输入框懒建/订阅 + pointer 写回 + 徽标过滤 + 跳转定位。
//!
//! 写回归一化走共享字段提交 [`xime_config_core::fieldcommit`]（与 CLI `doc set --key`
//! 同一函数：hex/标量/平台/剪枝），本文件只负责收集参数与管道。

use super::*;
use xime_config_core::fieldcommit;

/// PC 生效的样式字段：右栏表单不渲染（文档标注仅 PC 生效；要编辑走
/// YAML/CLI——descriptor 保留，别处照用）。
const PC_ONLY_FORM_PATHS: &[&str] = &[
    "/style/font_size",
    "/style/candidate_count",
    "/style/show_code_hint",
    "/style/horizontal",
];

/// 深合并：`src` 的键逐字段覆盖 `dst`（双方皆对象递归，否则整体替换）。
fn deep_merge(dst: &mut serde_json::Map<String, Value>, src: &serde_json::Map<String, Value>) {
    for (k, sv) in src {
        let both_obj = matches!(dst.get(k), Some(Value::Object(_))) && sv.is_object();
        if both_obj {
            if let (Some(Value::Object(d)), Some(s)) = (dst.get_mut(k), sv.as_object()) {
                deep_merge(d, s);
            }
        } else {
            dst.insert(k.clone(), sv.clone());
        }
    }
}

/// Hsla → 0xRRGGBB（量化到 8bit，alpha 忽略——与 `parse_color_hex` 对称）。
fn hsla_to_u32(h: &Hsla) -> u32 {
    let rgb = h.to_rgb();
    let q = |v: f32| (v.clamp(0., 1.) * 255.).round() as u32;
    (q(rgb.r) << 16) | (q(rgb.g) << 8) | q(rgb.b)
}

/// 0xRRGGBB → Hsla（不透明；经 Rgba 正规转换）。
fn u32_to_hsla(v: u32) -> Hsla {
    let q = |sh: u32| ((v >> sh) & 0xFF) as f32 / 255.;
    Hsla::from(gpui_kit::Rgba {
        r: q(16),
        g: q(8),
        b: q(0),
        a: 1.,
    })
}

/// 调色板 featured 常用色（品牌蓝/紫 + 语义色 + 键盘常用）。
fn featured_colors() -> Vec<Hsla> {
    [
        0x00_6FEE, 0x78_28C8, 0xE0_4F4F, 0xF5_A524, 0x17_C964, 0xFD_AFB2, 0xFF_FF_FF, 0x11_181C,
    ]
    .into_iter()
    .map(u32_to_hsla)
    .collect()
}

impl Workspace {
    /// 当前 custom 解析缓存（配置小，克隆可接受）。
    pub(super) fn cfg_value(&mut self) -> Value {
        if let Some((t, v)) = &self.form_cache {
            if *t == self.project.custom_text {
                return v.clone();
            }
        }
        let v = form::parse_custom(&self.project.custom_text);
        self.form_cache = Some((self.project.custom_text.clone(), v.clone()));
        v
    }

    /// 表单/方案**显示**值：基座 ∪ custom 深合并（custom 逐字段覆盖）。
    /// 仅显示——方案下拉含基座方案，指针要在合并树上才解析得到；
    /// 写回仍走 `cfg_value`（custom 覆盖语义）。
    pub(super) fn cfg_display(&mut self) -> Value {
        static BASE: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
        let base = BASE
            .get_or_init(|| parser::yaml_to_value(bases::BUILTIN_BASE_YAML).unwrap_or(Value::Null))
            .clone();
        let custom = self.cfg_value();
        let mut merged = base;
        if let Some(c) = custom.as_object() {
            if let Some(m) = merged.as_object_mut() {
                deep_merge(m, c);
            }
        }
        merged
    }

    /// 颜色选择器懒建 + 订阅（调色板/滑杆提交 → hex 写回表单管道）。
    /// Change 即提交（拖动实时预览）；`commit_form_field` 有同值短路。
    pub(super) fn color_picker_state(
        &mut self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ColorPickerState> {
        if let Some(e) = self.color_picker_states.get(path) {
            return e.clone();
        }
        let e = cx.new(|cx| {
            let mut s = ColorPickerState::new(window, cx);
            // HSLA 页优先（滑杆 + hex 输入自由度最高；Palette 页可一键切回）
            s.set_active_tab(1, cx);
            s
        });
        let weak = cx.entity().downgrade();
        let p = path.to_string();
        let sub = window.subscribe(&e, cx, move |_e: Entity<ColorPickerState>, ev, _w, cx| {
            if let ColorPickerEvent::Change(Some(hsla)) = ev {
                if let Some(this) = weak.upgrade() {
                    this.update(cx, |t, cx| {
                        let hex = hsla_to_u32(hsla);
                        t.commit_form_field(&p, format!("0x{hex:08X}"), cx);
                    });
                }
            }
        });
        self.color_subs.push(sub);
        self.color_picker_states.insert(path.to_string(), e.clone());
        e
    }

    /// 颜色行自绘选择器：色块触发器 + 无级面板（2D 饱和/明度面 + hue 条 +
    /// featured 常用色）。`ColorPickerState` 只做值容器与提交管道——拖拽即
    /// `update_color`（Change → hex 写回），面板不依赖组件的格子色板。
    pub(super) fn color_widget(
        &mut self,
        path: &str,
        cur_text: &str,
        colors: &ThemeColor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        const CP_W: f32 = 240.;
        const CP_SQ_H: f32 = 150.;
        const CP_HUE_H: f32 = 14.;
        let cp = self.color_picker_state(path, window, cx);
        // 配置 → picker 静默同步（set_value 不发事件防环）
        if let Some(u) = parse_color_hex(cur_text) {
            let same = cp.read(cx).value().is_some_and(|v| hsla_to_u32(&v) == u);
            if !same {
                cp.update(cx, |s, cx| s.set_value(u32_to_hsla(u), window, cx));
            }
        }
        let val = cp.read(cx).value();
        let cur = val.unwrap_or(gpui_kit::Hsla {
            h: 0.,
            s: 0.,
            l: 0.5,
            a: 1.,
        });
        let open = cp.read(cx).is_open();
        let weak = cx.entity().downgrade();

        // ―― 2D 饱和/明度面 ――
        let pick_sq = {
            let w = weak.clone();
            let p = path.to_string();
            move |pos: gpui_kit::Point<gpui_kit::Pixels>,
                  window: &mut Window,
                  cx: &mut gpui_kit::App| {
                let Some(this) = w.upgrade() else {
                    return;
                };
                this.update(cx, |t, cx| {
                    let Some(o) = t.color_sq_origin else {
                        return;
                    };
                    let s = ((pos.x - o.x) / px(CP_W)).clamp(0., 1.);
                    let l = (1. - (pos.y - o.y) / px(CP_SQ_H)).clamp(0., 1.);
                    let h = t
                        .color_picker_states
                        .get(&p)
                        .and_then(|e| e.read(cx).value())
                        .map(|v| v.h)
                        .unwrap_or(0.);
                    if let Some(e) = t.color_picker_states.get(&p) {
                        e.update(cx, |st, cx| {
                            st.update_color(gpui_kit::Hsla { h, s, l, a: 1. }, window, cx)
                        });
                    }
                });
            }
        };
        let sq_origin_w = weak.clone();
        let square = div()
            .id(gpui_kit::ElementId::from(format!("cp-sq-{path}")))
            .w(px(CP_W))
            .h(px(CP_SQ_H))
            .relative()
            .overflow_hidden()
            .rounded_md()
            .cursor_pointer()
            .bg(gpui_kit::Hsla {
                h: cur.h,
                s: 1.,
                l: 0.5,
                a: 1.,
            }
            .to_rgb())
            .on_prepaint(move |bounds, _, cx| {
                if let Some(t) = sq_origin_w.upgrade() {
                    t.update(cx, |t, _| t.color_sq_origin = Some(bounds.origin));
                }
            })
            // 白 → 透明（左→右）
            .child(div().absolute().inset_0().bg(gpui_kit::linear_gradient(
                90.,
                gpui_kit::linear_color_stop(gpui_kit::white(), 0.),
                gpui_kit::linear_color_stop(gpui_kit::white().opacity(0.), 1.),
            )))
            // 透明 → 黑（上→下）
            .child(div().absolute().inset_0().bg(gpui_kit::linear_gradient(
                180.,
                gpui_kit::linear_color_stop(gpui_kit::black().opacity(0.), 0.),
                gpui_kit::linear_color_stop(gpui_kit::black(), 1.),
            )))
            // 十字标记
            .child(
                div()
                    .absolute()
                    .left(px(cur.s * CP_W - 5.))
                    .top(px((1. - cur.l) * CP_SQ_H - 5.))
                    .size(px(10.))
                    .rounded_full()
                    .border_2()
                    .border_color(gpui_kit::white())
                    .shadow_sm(),
            )
            .on_mouse_down(MouseButton::Left, {
                let f = pick_sq.clone();
                move |ev, w, cx| f(ev.position, w, cx)
            })
            .on_mouse_move({
                let f = pick_sq;
                move |ev, w, cx| {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        f(ev.position, w, cx);
                    }
                }
            });

        // ―― hue 条（6 段两两渐变拼无级） ――
        let pick_hue = {
            let w = weak.clone();
            let p = path.to_string();
            move |pos: gpui_kit::Point<gpui_kit::Pixels>,
                  window: &mut Window,
                  cx: &mut gpui_kit::App| {
                let Some(this) = w.upgrade() else {
                    return;
                };
                this.update(cx, |t, cx| {
                    let Some(o) = t.color_hue_origin else {
                        return;
                    };
                    // gpui `Hsla.h` 为 0..1 归一制（非度）——与 hue 条 stop/标记一致
                    let h = ((pos.x - o.x) / px(CP_W)).clamp(0., 1.);
                    let (s, l) = t
                        .color_picker_states
                        .get(&p)
                        .and_then(|e| e.read(cx).value())
                        .map(|v| (v.s, v.l))
                        .unwrap_or((1., 0.5));
                    if let Some(e) = t.color_picker_states.get(&p) {
                        e.update(cx, |st, cx| {
                            st.update_color(gpui_kit::Hsla { h, s, l, a: 1. }, window, cx)
                        });
                    }
                });
            }
        };
        let hue_origin_w = weak.clone();
        let mut hue = div()
            .id(gpui_kit::ElementId::from(format!("cp-hue-{path}")))
            .w(px(CP_W))
            .h(px(CP_HUE_H))
            .flex()
            .flex_row()
            .rounded_md()
            .overflow_hidden()
            .relative()
            .cursor_pointer()
            .on_prepaint(move |bounds, _, cx| {
                if let Some(t) = hue_origin_w.upgrade() {
                    t.update(cx, |t, _| t.color_hue_origin = Some(bounds.origin));
                }
            });
        for i in 0..6 {
            let h0 = i as f32 * 60.;
            let stop = |h: f32| {
                gpui_kit::Hsla {
                    h: (h % 360.) / 360.,
                    s: 1.,
                    l: 0.5,
                    a: 1.,
                }
                .to_rgb()
            };
            hue = hue.child(div().flex_1().h_full().bg(gpui_kit::linear_gradient(
                90.,
                gpui_kit::linear_color_stop(stop(h0), 0.),
                gpui_kit::linear_color_stop(stop(h0 + 60.), 1.),
            )));
        }
        hue = hue
            .child(
                div()
                    .absolute()
                    .top(px(1.))
                    .bottom(px(1.))
                    .left(px(cur.h * CP_W - 3.))
                    .w(px(6.))
                    .rounded_full()
                    .border_2()
                    .border_color(gpui_kit::white()),
            )
            .on_mouse_down(MouseButton::Left, {
                let f = pick_hue.clone();
                move |ev, w, cx| f(ev.position, w, cx)
            })
            .on_mouse_move({
                let f = pick_hue;
                move |ev, w, cx| {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        f(ev.position, w, cx);
                    }
                }
            });

        // ―― featured 常用色 ――
        let mut feat = div().flex().flex_row().gap(px(4.)).pt(px(2.));
        let cpw = cp.downgrade();
        for (fi, c) in featured_colors().into_iter().enumerate() {
            let cp2 = cpw.clone();
            feat = feat.child(
                div()
                    .id(gpui_kit::ElementId::from(format!("cp-feat-{path}-{fi}")))
                    .size(px(18.))
                    .rounded_sm()
                    .border_1()
                    .border_color(colors.border)
                    .bg(c.to_rgb())
                    .cursor_pointer()
                    .hover(|s| s.border_color(colors.foreground))
                    .on_mouse_down(MouseButton::Left, move |_, w2, cx| {
                        if let Some(e) = cp2.upgrade() {
                            e.update(cx, |s, cx| s.select_color(c, w2, cx));
                        }
                    }),
            );
        }

        let panel = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(8.))
            .child(square)
            .child(hue)
            .child(feat);

        let trigger = div()
            .id(gpui_kit::ElementId::from(format!("cp-trig-{path}")))
            .size(px(22.))
            .rounded_md()
            .border_1()
            .border_color(colors.border)
            .bg(val
                .map(|v| v.to_rgb())
                .unwrap_or_else(|| colors.muted.to_rgb()))
            .cursor_pointer()
            .hover(|s| s.border_color(colors.foreground));

        let cp_open = cp.downgrade();
        div().child(
            Popover::new(gpui_kit::ElementId::from(format!("cp-pop-{path}")))
                .open(open)
                .w(px(CP_W + 16.))
                .anchor(gpui_kit::Anchor::BottomRight)
                .on_open_change(move |o: &bool, _, cx| {
                    if let Some(e) = cp_open.upgrade() {
                        e.update(cx, |s, cx| s.set_open(*o, cx));
                    }
                })
                .trigger(SwatchTrigger(trigger))
                .child(panel),
        )
    }

    /// 表单输入框懒建 + 订阅（Enter/失焦提交；Change 忽略——防撤销栈洪水）。
    pub(super) fn form_input(
        &mut self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some(e) = self.form_inputs.get(path) {
            return e.clone();
        }
        let e = cx.new(|cx| InputState::new(window, cx));
        let weak = cx.entity().downgrade();
        let p = path.to_string();
        let sub = window.subscribe(
            &e,
            cx,
            move |_e: Entity<InputState>, ev: &InputEvent, _w, cx| {
                if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| {
                            let text = t
                                .form_inputs
                                .get(&p)
                                .map(|i| i.read(cx).value().to_string())
                                .unwrap_or_default();
                            t.commit_form_field(&p, text, cx);
                        });
                    }
                }
            },
        );
        self.form_subs.push(sub);
        self.form_inputs.insert(path.to_string(), e.clone());
        e
    }

    /// 表单提交：文本 → 类型 Value → 共享字段提交（fieldcommit，与 CLI `doc set`
    /// 同源）→ pointer 写回 → mutate_custom 管道。
    /// 空输入 = 删字段（回退基座默认）。
    pub(super) fn commit_form_field(&mut self, path: &str, text: String, cx: &mut Context<Self>) {
        if !self.project.custom_text.trim().is_empty()
            && parser::yaml_to_value(&self.project.custom_text).is_err()
        {
            self.status = "当前 YAML 有语法错误：先修复语法后再编辑表单（避免覆盖配置）".into();
            cx.notify();
            return;
        }
        let ft = match self.form_types.get(path) {
            Some(t) => *t,
            None => return,
        };
        let mut root = self.cfg_value();
        let cur = ops::get_by_pointer(&root, path);
        let cur_text = form::value_text(cur, &ft);
        let text = text.trim().to_string();
        if text == cur_text {
            return;
        }
        if text.is_empty() {
            if !form::is_set(cur) {
                return;
            }
            form::remove_at(&mut root, path);
        } else {
            // 共享字段提交：hex 落盘/数字布尔收敛/平台归一/空值剪枝
            let d = self.descriptors.iter().find(|d| d.path == path);
            let ctx = fieldcommit::FieldCtx::from_descriptor(path, d);
            match fieldcommit::commit_value(cur, form::text_value(&text, &ft), &ctx).into_value() {
                Some(v) => {
                    if cur == Some(&v) {
                        return;
                    }
                    form::apply_set(&mut root, path, v);
                }
                None => {
                    if !form::is_set(cur) {
                        return;
                    }
                    form::remove_at(&mut root, path);
                }
            }
        }
        match parser::value_to_yaml(&root) {
            Ok(y) => self.mutate_custom(y, cx),
            Err(e) => {
                self.status = format!("表单写入失败：{e}").into();
                cx.notify();
            }
        }
    }

    /// 常规页签「浅色/深色主题」下拉：选项 = **用户添加的方案**
    /// （custom `color_schemes` 键，即 `scheme_options`——基座池是框架调色板，
    /// 不进列表；没添加过就是空列表、空选中）。回显值不在列表 → 无选中
    /// （引用可指向基座主题，下拉只负责挑自己加的）。
    /// 选中 → [`Workspace::apply_style_theme`] 提交。
    pub(super) fn style_theme_select(
        &mut self,
        path: &str,
        root: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let cur = ops::get_by_pointer(root, path)
            .and_then(Value::as_str)
            .map(|s| s.to_string());
        let opts: Vec<String> = self.scheme_options.clone();
        let (items, synced, select) = if path.ends_with("/light") {
            (
                &mut self.light_theme_items,
                &mut self.light_theme_synced,
                &self.light_theme_select,
            )
        } else {
            (
                &mut self.dark_theme_items,
                &mut self.dark_theme_synced,
                &self.dark_theme_select,
            )
        };
        if *items != opts {
            *items = opts.clone();
            select.update(cx, |s, cx| s.set_items(opts.clone(), window, cx));
        }
        // 只在回显值变化时同步选中项（无守卫会每帧 set+notify 成空闲渲染循环）
        if synced.as_deref() != cur.as_deref() {
            *synced = cur.clone();
            let idx = cur.as_ref().and_then(|c| opts.iter().position(|o| o == c));
            select.update(cx, |s, cx| {
                s.set_selected_index(idx.map(IndexPath::new), window, cx)
            });
            cx.notify();
        }
        div().child(Select::new(select).small().w_full())
    }

    /// 主题下拉提交：写 `style.color_scheme.{light|dark}`；当前明暗与所编辑
    /// 模式一致时同步舞台方案（预览即时可见；不一致 = 另一模式的引用，
    /// 等切换明暗再生效）。
    pub(super) fn apply_style_theme(&mut self, path: &str, id: String, cx: &mut Context<Self>) {
        self.commit_form_field(path, id.clone(), cx);
        let follows = (path.ends_with("/light") && self.stage_dark == DarkMode::Light)
            || (path.ends_with("/dark") && self.stage_dark == DarkMode::Dark);
        if follows {
            self.stage_scheme = Some(id);
            self.status = "主题下拉已切换".into();
            self.sync_preview(cx);
        }
        cx.notify();
    }

    /// 平台多选提交（`metadata.platform`）：候选值交共享字段提交归一
    /// （0 = 剪枝清除、单元素 → 标量、≥2 → 去重数组，Xime 原生形态）。
    pub(super) fn commit_platform(&mut self, path: &str, sel: Vec<String>, cx: &mut Context<Self>) {
        if !self.project.custom_text.trim().is_empty()
            && parser::yaml_to_value(&self.project.custom_text).is_err()
        {
            self.status = "当前 YAML 有语法错误：先修复语法后再编辑表单（避免覆盖配置）".into();
            cx.notify();
            return;
        }
        let mut root = self.cfg_value();
        let cur = ops::get_by_pointer(&root, path);
        let candidate = if sel.len() == 1 {
            Value::String(sel.into_iter().next().unwrap_or_default())
        } else {
            Value::Array(sel.into_iter().map(Value::String).collect::<Vec<Value>>())
        };
        let d = self.descriptors.iter().find(|d| d.path == path);
        let ctx = fieldcommit::FieldCtx::from_descriptor(path, d);
        match fieldcommit::commit_value(cur, candidate, &ctx).into_value() {
            Some(v) => {
                if cur == Some(&v) {
                    return;
                }
                form::apply_set(&mut root, path, v);
            }
            None => {
                if !form::is_set(cur) {
                    return;
                }
                form::remove_at(&mut root, path);
            }
        }
        match parser::value_to_yaml(&root) {
            Ok(y) => self.mutate_custom(y, cx),
            Err(e) => {
                self.status = format!("表单写入失败：{e}").into();
                cx.notify();
            }
        }
    }

    /// 表单头部：仅显示当前版本支持项开关（紧凑过滤条）。
    pub(super) fn form_header(&mut self, colors: &ThemeColor, cx: &mut Context<Self>) -> Div {
        let weak = cx.entity().downgrade();
        let target = if self.target == "latest" {
            "最新".to_string()
        } else {
            self.target.clone()
        };
        let checked = self.version_filter;
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(rems(0.375))
            .px(rems(0.75))
            .py(px(6.))
            .border_b_1()
            .border_color(colors.border)
            .child(
                div()
                    .id("form-verfilter")
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.375))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(this) = weak.upgrade() {
                            this.update(cx, |t, cx| {
                                t.version_filter = !t.version_filter;
                                cx.notify();
                            });
                        }
                    })
                    .child(
                        div()
                            .size(px(14.))
                            .rounded_sm()
                            .border_1()
                            .border_color(if checked {
                                colors.primary
                            } else {
                                colors.input
                            })
                            .bg(if checked {
                                colors.primary
                            } else {
                                colors.background
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(checked, |d| {
                                d.child(lucide(Lucide::Check, 11., colors.primary_foreground))
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child("仅显示当前版本支持项"),
                    ),
            )
            .child(
                div()
                    .rounded_md()
                    .bg(colors.muted)
                    .px(rems(0.375))
                    .py(px(1.))
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(format!("Xime {target}")),
            )
    }

    /// 分区标题（属性面板分组）。
    fn section_title(section: &str) -> &'static str {
        match section {
            "metadata" => "元数据",
            "style" => "样式",
            "advanced" => "高级",
            "color_scheme" => "颜色",
            "keyboard_colors" => "键盘颜色",
            "keyboard_key" => "按键样式",
            "keyboard_background" => "键盘背景",
            "keyboard_shadow" => "阴影",
            "keyboard_fonts" => "字体",
            _ => "设置",
        }
    }

    /// 分区表单：descriptor 过滤（section ∈ titles；{id} 占位换 scheme）
    /// + 分组标题 + 单字段行。readonly：只读展示值（动态配色方案）。
    ///
    /// `header`：顶部工具条（版本过滤等；同页多段调用只出一次）。
    /// `headings`：逐段标题覆盖（如「方案级 / 全局后备」分层语义）。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_form_sections(
        &mut self,
        colors: &ThemeColor,
        titles: &[&str],
        scheme: Option<&str>,
        root: &Value,
        readonly: bool,
        header: bool,
        headings: Option<&[String]>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let catalog = Catalog::builtin();
        let unsupported = form::unsupported_paths(&catalog, &self.target);
        let descriptors = self.descriptors.clone();
        let mut out = div().flex().flex_col();
        if header {
            out = out.child(self.form_header(colors, cx));
        }
        for (ti, title) in titles.iter().enumerate() {
            let mut rows = div().flex().flex_col();
            let mut any = false;
            for d in descriptors.iter() {
                if d.section != *title {
                    continue;
                }
                let has_id = d.path.contains("{id}");
                // 其余占位（{section}/{key}/{name}）由布局/动作分区自绘，不按字面渲染
                if d.path.contains('{') && !has_id {
                    continue;
                }
                // 配色方案背景字段由 render_bg_block 按 type 条件渲染，避免平铺重复
                if titles.contains(&"color_scheme") && d.path.contains("background") {
                    continue;
                }
                let path = match (has_id, scheme) {
                    (true, Some(id)) => d.path.replace("{id}", id),
                    (true, None) => continue, // 占位字段无方案 → 跳
                    _ => d.path.clone(),
                };
                // dynamic_color 恒不展示：仅动态方案有意义（横幅已说明），
                // 其余方案是噪音——要改走 YAML
                if d.path.ends_with("/dynamic_color") {
                    continue;
                }
                // PC 生效字段不进右栏表单
                if PC_ONLY_FORM_PATHS.contains(&d.path.as_str()) {
                    continue;
                }
                let unsup = unsupported.iter().any(|p| pattern_matches(p, &path))
                    || form::feature_badge(&catalog, &path, &self.target).is_some();
                if self.version_filter && unsup {
                    continue;
                }
                rows = rows.child(self.form_row(d, &path, colors, root, readonly, window, cx));
                any = true;
            }
            if any {
                let heading = headings
                    .and_then(|h| h.get(ti))
                    .map(String::as_str)
                    .unwrap_or_else(|| Self::section_title(title));
                out = out.child(
                    div()
                        .flex()
                        .flex_col()
                        .border_b_1()
                        .border_color(colors.border)
                        .child(
                            div()
                                .px(rems(0.75))
                                .pt(rems(0.75))
                                .pb(rems(0.25))
                                .child(form_section_title(colors, heading)),
                        )
                        .child(div().px(rems(0.75)).pb(rems(0.375)).child(rows)),
                );
            }
        }
        out
    }

    /// 单字段行（Figma 属性面板风格：左侧标签/说明，右侧紧凑控件）。
    /// readonly：右侧渲染文本值（动态配色方案——运行时决定，不可编辑）。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn form_row(
        &mut self,
        d: &FieldDescriptor,
        path: &str,
        colors: &ThemeColor,
        root: &Value,
        readonly: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let ft = d.field_type;
        self.form_types.insert(path.to_string(), ft);
        let cur = ops::get_by_pointer(root, path);
        let cur_text = form::value_text(cur, &ft);
        let badge = form::feature_badge(&Catalog::builtin(), path, &self.target);
        let highlight = self.inspector_highlight.as_deref() == Some(path);
        // 描述次级文本：单行行不再渲染，长说明收进标签旁 ⓘ tooltip
        let hint_desc = d.description.clone();
        // 层级徽标：方案级字段在全局 keyboard.colors 有同名键时标注生效来源
        // （两层都有 = 「方案」压过「全局」；只有全局配了 = 「全局」兜底中）
        let level_badge = if path.starts_with("/color_schemes/") {
            let leaf = path.rsplit('/').next().unwrap_or("");
            let in_global =
                ops::get_by_pointer(root, &format!("/keyboard/colors/{leaf}")).is_some();
            if in_global {
                Some(if ops::get_by_pointer(root, path).is_some() {
                    "方案"
                } else {
                    "全局"
                })
            } else {
                None
            }
        } else {
            None
        };

        let widget: Div = if readonly {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.))
                .when(parse_color_hex(&cur_text).is_some(), |d| {
                    d.child(
                        div()
                            .w(px(14.))
                            .h(px(14.))
                            .flex_shrink_0()
                            .rounded_sm()
                            .border_1()
                            .border_color(colors.border)
                            .bg(gpui_kit::rgb(parse_color_hex(&cur_text).unwrap_or(0))),
                    )
                })
                .child(
                    div()
                        .text_xs()
                        .text_color(if cur_text.is_empty() {
                            colors.muted_foreground
                        } else {
                            colors.foreground
                        })
                        .child(if cur_text.is_empty() {
                            "—".to_string()
                        } else {
                            cur_text.clone()
                        }),
                )
        } else {
            match &ft {
                FieldType::Color => {
                    let e = self.form_input(path, window, cx);
                    self.sync_input(&e, path, &cur_text, window, cx);
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(Input::new(&e).small().cleanable(true)),
                        )
                        .child(self.color_widget(path, &cur_text, colors, window, cx))
                }
                FieldType::Boolean => {
                    let cur_b = cur.and_then(Value::as_bool);
                    // 开关（stage 输出区同款）：未配置 = 默认开（bubble 缺省
                    // true），拨动才显式落盘 true/false
                    let weak = cx.entity().downgrade();
                    let p = path.to_string();
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .w_full()
                        .child(
                            Switch::new(gpui_kit::ElementId::from(format!("fsw-{path}")))
                                .checked(cur_b.unwrap_or(true))
                                .small()
                                .on_change(move |checked, _, cx| {
                                    if let Some(this) = weak.upgrade() {
                                        this.update(cx, |t, cx| {
                                            t.commit_form_field(&p, checked.to_string(), cx);
                                        });
                                    }
                                }),
                        )
                }
                // 显示模式：单选 radio（文本显示；0/1/2 数字落盘）
                FieldType::Select if path == "/style/dark_mode" => {
                    let idx = match cur_text.as_str() {
                        "0" => 0,
                        "1" => 1,
                        _ => 2,
                    };
                    let weak = cx.entity().downgrade();
                    let group =
                        RadioGroup::horizontal(gpui_kit::ElementId::from("fm-dark-mode"))
                            .selected_index(Some(idx))
                            .justify_end()
                            .on_click(move |i, _window, app| {
                                if let Some(this) = weak.upgrade() {
                                    let v = ["0", "1", "2"].get(*i).copied().unwrap_or("2");
                                    this.update(app, |t, cx| {
                                        t.commit_form_field("/style/dark_mode", v.to_string(), cx);
                                    });
                                }
                            })
                            // 「跟随」短标签 + small 尺寸：三项单行放得下
                            // （默认尺寸项宽超控件列 → 折行）
                            .children(["浅色", "深色", "跟随"].iter().enumerate().map(
                                |(i, label)| {
                                    Radio::new(gpui_kit::ElementId::from(format!("fm-dark-{i}")))
                                        .small()
                                        .label(*label)
                                        .checked(idx == i)
                                },
                            ));
                    div().flex().justify_end().child(group)
                }
                // 平台多选：pill 点按切换成员（单值回写标量 / 多值数组 / 全清删除）
                FieldType::Select if path == "/metadata/platform" => {
                    let cur_list: Vec<String> = match cur {
                        Some(Value::Array(a)) => a
                            .iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect(),
                        _ => cur
                            .and_then(Value::as_str)
                            .map(|s| vec![s.to_string()])
                            .unwrap_or_default(),
                    };
                    let opts: Vec<String> = d.options.clone().unwrap_or_default();
                    let p = path.to_string();
                    let weak = cx.entity().downgrade();
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .justify_end()
                        .gap(px(3.))
                        .children(opts.iter().map(|o| {
                            let weak = weak.clone();
                            let p = p.clone();
                            let active = cur_list.contains(o);
                            // 点击后新选集：active = 移出，否则加入
                            let sel: Vec<String> = if active {
                                cur_list
                                    .iter()
                                    .filter(|s| s.as_str() != o.as_str())
                                    .cloned()
                                    .collect()
                            } else {
                                let mut v = cur_list.clone();
                                v.push(o.clone());
                                v
                            };
                            div()
                                .id(gpui_kit::ElementId::from(format!("fmplat-{p}-{o}")))
                                .cursor_pointer()
                                .h(px(24.))
                                .px(rems(0.375))
                                .flex()
                                .items_center()
                                .rounded_md()
                                .text_xs()
                                .font_medium()
                                .border_1()
                                .border_color(if active {
                                    colors.primary.opacity(0.5)
                                } else {
                                    colors.border
                                })
                                .bg(if active {
                                    colors.accent
                                } else {
                                    colors.background
                                })
                                .text_color(if active {
                                    colors.accent_foreground
                                } else {
                                    colors.muted_foreground
                                })
                                .hover(|s| s.border_color(colors.primary.opacity(0.5)))
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    if let Some(this) = weak.upgrade() {
                                        this.update(cx, |t, cx| {
                                            t.commit_platform(&p, sel.clone(), cx);
                                        });
                                    }
                                })
                                .child(o.clone())
                        }))
                }
                FieldType::Select => {
                    let opts: Vec<String> = d.options.clone().unwrap_or_default();
                    if opts.is_empty() {
                        let e = self.form_input(path, window, cx);
                        self.sync_input(&e, path, &cur_text, window, cx);
                        div().child(Input::new(&e).small().cleanable(true))
                    } else if opts.len() > 6 || d.dropdown {
                        // 长枚举（手势动作 30 项等）或强制下拉字段
                        // （布局类型）→ 真下拉；短枚举保持内联 pills 快捷切换
                        let stale = match self.form_selects.get(path) {
                            Some((_, items)) => items != &opts,
                            None => true,
                        };
                        let entity = match self.form_selects.get(path) {
                            Some((e, _)) if !stale => e.clone(),
                            _ => {
                                let st =
                                    cx.new(|cx| SelectState::new(opts.clone(), None, window, cx));
                                let p = path.to_string();
                                cx.subscribe(&st, {
                                    move |this: &mut Self,
                                          st: Entity<SelectState<Vec<String>>>,
                                          ev: &SelectEvent<Vec<String>>,
                                          cx: &mut Context<Self>| {
                                        if let SelectEvent::Confirm(Some(_)) = ev {
                                            if let Some(v) = st.read(cx).selected_value() {
                                                this.commit_form_field(&p, v.clone(), cx);
                                            }
                                        }
                                    }
                                })
                                .detach();
                                self.form_selects
                                    .insert(path.to_string(), (st.clone(), opts.clone()));
                                st
                            }
                        };
                        if stale {
                            entity.update(cx, |s, cx| s.set_items(opts.clone(), window, cx));
                        }
                        let want = cur.and_then(|v| opts.iter().position(|o| enum_opt_match(v, o)));
                        let sel = entity.read(cx).selected_index(cx).map(|p| p.row);
                        if sel != want {
                            entity.update(cx, |s, cx| {
                                s.set_selected_index(want.map(IndexPath::new), window, cx)
                            });
                        }
                        div().w_full().child(
                            Select::new(&entity)
                                .id(gpui_kit::ElementId::from(format!("fsel-{path}")))
                                .small()
                                .w_full(),
                        )
                    } else {
                        let weak = cx.entity().downgrade();
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .justify_end()
                            .gap(px(3.))
                            .children(opts.iter().map(|o| {
                                let weak = weak.clone();
                                let p = path.to_string();
                                let active =
                                    cur.as_ref().map(|v| enum_opt_match(v, o)).unwrap_or(false);
                                let otxt = o.clone();
                                div()
                                    .id(gpui_kit::ElementId::from(format!("fs-{path}-{o}")))
                                    .cursor_pointer()
                                    .h(px(24.))
                                    .px(rems(0.375))
                                    .flex()
                                    .items_center()
                                    .rounded_md()
                                    .text_xs()
                                    .font_medium()
                                    .border_1()
                                    .border_color(if active {
                                        colors.primary.opacity(0.5)
                                    } else {
                                        colors.border
                                    })
                                    .bg(if active {
                                        colors.accent
                                    } else {
                                        colors.background
                                    })
                                    .text_color(if active {
                                        colors.accent_foreground
                                    } else {
                                        colors.muted_foreground
                                    })
                                    .hover(|s| s.border_color(colors.primary.opacity(0.5)))
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        if let Some(this) = weak.upgrade() {
                                            this.update(cx, |t, cx| {
                                                let text = if active {
                                                    String::new()
                                                } else {
                                                    otxt.clone()
                                                };
                                                t.commit_form_field(&p, text, cx);
                                            });
                                        }
                                    })
                                    .child(o.clone())
                            }))
                    }
                }
                // 浅色/深色主题 → 方案池下拉（基座 ∪ custom ∪ 回显值；
                // 代替手输 id——主题从下拉选，不再靠记忆）
                FieldType::Text
                    if matches!(
                        path,
                        "/style/color_scheme/light" | "/style/color_scheme/dark"
                    ) =>
                {
                    self.style_theme_select(path, root, window, cx)
                }
                FieldType::Number | FieldType::StringList | FieldType::Text => {
                    let e = self.form_input(path, window, cx);
                    self.sync_input(&e, path, &cur_text, window, cx);
                    div().child(Input::new(&e).small().cleanable(true))
                }
            }
        };

        // 单行行（左标签定列 + 右控件自适应）：短标签单行对齐，长标签
        // （配色页签 10 字）自然换行不截断；描述次级文本不再占行
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.))
            .py(px(5.))
            .px(rems(0.25))
            .rounded_md()
            .hover(|s| s.bg(colors.muted.opacity(0.35)))
            .when(highlight, |s| {
                s.bg(colors.accent.opacity(0.6))
                    .border_1()
                    .border_color(colors.primary.opacity(0.6))
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(3.))
                    // label 优先：按内容取宽（不占定列）
                    .flex_shrink_0()
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(colors.foreground)
                            .child(d.label.clone()),
                    )
                    // 描述提示：标签旁 ⓘ（悬停 tooltip 显示解释，
                    // 长说明不占标签列；ghost Button 免费 tooltip——页签同款）
                    .when(!hint_desc.is_empty(), |d| {
                        d.child(
                            Button::new(gpui_kit::ElementId::from(format!("hint-{path}")))
                                .ghost()
                                .small()
                                .label("ⓘ")
                                .text_color(colors.muted_foreground)
                                .tooltip(hint_desc),
                        )
                    })
                    .when_some(badge, |d, b| {
                        d.child(
                            div()
                                .rounded_md()
                                .bg(colors.accent)
                                .px(px(4.))
                                .text_xs()
                                .text_color(colors.accent_foreground)
                                .child(b),
                        )
                    })
                    .when_some(level_badge, |d, lv| {
                        d.child(
                            div()
                                .rounded_sm()
                                .px(px(4.))
                                .text_xs()
                                .bg(if lv == "方案" {
                                    colors.accent.opacity(0.35)
                                } else {
                                    colors.muted
                                })
                                .text_color(if lv == "方案" {
                                    colors.foreground
                                } else {
                                    colors.muted_foreground
                                })
                                .child(lv),
                        )
                    }),
            )
            // label 取宽后控件填充剩余
            .child(div().flex_1().min_w_0().child(widget))
    }

    /// 输入框显示同步：**来源文本变化才回写**（且非聚焦时）。
    ///
    /// 不按「失焦」重置——失焦与 Blur 事件派发存在竞态：焦点先丢、
    /// 中间穿插渲染重置、Blur 后才提交，提交会读回旧值（E2E 实测）。
    /// 记录每 pointer 上次同步值，外部改动（YAML 编辑/模板套用/提交后
    /// 显示源变化）才 set_value；用户输入中的旧值留给 blur 提交。
    pub(super) fn sync_input(
        &mut self,
        e: &Entity<InputState>,
        path: &str,
        want: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.form_synced.get(path).map(String::as_str) == Some(want) {
            return;
        }
        self.form_synced.insert(path.to_string(), want.to_string());
        let fh = e.focus_handle(cx);
        if !fh.is_focused(window) {
            let cur = e.read(cx).value().to_string();
            if cur != want {
                e.update(cx, |i, cx| i.set_value(want.to_string(), window, cx));
            }
        }
    }

    /// 直接 pointer 写 Value（方案管理/自定义块共用）；值同样过共享字段提交
    /// （None = 显式删除；Some(剪枝值) 同样删键）。
    pub(super) fn commit_pointer(
        &mut self,
        path: &str,
        value: Option<Value>,
        cx: &mut Context<Self>,
    ) {
        let mut root = self.cfg_value();
        let committed = value.map(|v| {
            let d = self.descriptors.iter().find(|d| d.path == path);
            let ctx = fieldcommit::FieldCtx::from_descriptor(path, d);
            fieldcommit::commit_value(ops::get_by_pointer(&root, path), v, &ctx).into_value()
        });
        match committed.flatten() {
            Some(v) => form::apply_set(&mut root, path, v),
            None => form::remove_at(&mut root, path),
        }
        match parser::value_to_yaml(&root) {
            Ok(y) => self.mutate_custom(y, cx),
            Err(e) => {
                self.status = format!("写入失败：{e}").into();
                cx.notify();
            }
        }
    }

    /// 方案 id 唯一化（`base`、`base_2`…）。
    pub(super) fn unique_scheme_id(existing: &[String], base: &str) -> String {
        let mut id = base.to_string();
        let mut n = 1;
        // `dynamic` 为 Xime 运行时动态配色保留：用户方案永不占用该 id
        while existing.contains(&id) || id == "dynamic" {
            n += 1;
            id = format!("{base}_{n}");
        }
        id
    }

    // ―― YAML 页签（4.3）：代码编辑器 + 格式化 + 诊断计数 ――

    /// 点击定位：path → 分区页签 + 高亮 + 布局选中（键路径）。
    /// YAML 画板已开时追加编辑器定位（滚动选中键 token）。
    pub(super) fn jump_to_path(&mut self, path: &str, cx: &mut Context<Self>) {
        let yaml_open = self.stage_yaml;
        self.jump_to_panel(path, cx);
        if yaml_open {
            self.yaml_reveal(path, cx);
        }
    }

    /// YAML 画板定位：键路径 → 文本字节区间 → 编辑器滚动选中（TODO 4.3）。
    /// 画板未开先切换；选中在 stage render 消费（`yaml_reveal_pending`，
    /// 等编辑器内容与布局就绪后 `set_selected_range` 自带滚动）。
    pub(super) fn yaml_reveal(&mut self, path: &str, cx: &mut Context<Self>) {
        let norm = if path.is_empty() || path.starts_with('/') {
            path.to_string()
        } else {
            format!("/{path}")
        };
        match yaml_key_range(&self.project.custom_text, &norm) {
            Some(range) => {
                self.stage_yaml = true;
                self.yaml_reveal_pending = Some(range);
                self.status = format!("定位 {norm}").into();
            }
            None => {
                self.status = format!("定位 {norm}：源码无文本位置（流式/基座键？）").into();
            }
        }
        cx.notify();
    }

    /// 内层定位（分区页签 + 高亮 + 布局选中）。
    fn jump_to_panel(&mut self, path: &str, cx: &mut Context<Self>) {
        // validator 路径兼容无前导斜杠的旧格式（`metadata/app_name` → `/metadata/app_name`）
        let norm = if path.is_empty() || path.starts_with('/') {
            path.to_string()
        } else {
            format!("/{path}")
        };
        let path = norm.as_str();
        self.inspector_highlight = Some(path.to_string());
        // 键路径 → 布局分区 + chip 选中
        if let Some(rest) = path.strip_prefix("/keyboard/") {
            let sec: String = rest.split('/').take(2).collect::<Vec<_>>().join("/");
            let sec_name = sec.split('/').next().unwrap_or("").to_string();
            // `*_tablet` 被布局下拉过滤（设备变体不是独立页），但 custom 里
            // 是真段——预览点平板键（pointer 指向 tablet 段）也要能跳
            let known = self.sections.contains(&sec_name)
                || self
                    .cfg_value()
                    .pointer(&format!("/keyboard/{sec_name}"))
                    .is_some();
            if known {
                self.layout_section = Some(sec_name.clone());
                if path.contains("/keys/") {
                    let kid = rest
                        .split("/keys/")
                        .nth(1)
                        .and_then(|s| s.split('/').next())
                        .unwrap_or("")
                        .to_string();
                    if !kid.is_empty() {
                        let root = self.cfg_value();
                        let mut found = false;
                        'outer: for (ri, row) in root
                            .pointer(&format!("/keyboard/{sec_name}/layout/rows"))
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .enumerate()
                        {
                            for (ei, elem) in Self::row_elems(row).iter().enumerate() {
                                if Self::chip_id(elem) == kid {
                                    self.layout_sel = Some((ri, ei));
                                    found = true;
                                    break 'outer;
                                }
                            }
                        }
                        // rows 里没有（面板/T9/笔画固定行/基座键）——
                        // 直接按 id 开检查器
                        if !found {
                            self.layout_key = Some(kid.clone());
                        }
                        self.stage_section = sec_name.clone();
                        let pv = self.preview.clone();
                        let props = pv.update(cx, |p, cx| {
                            let mut props = p.props().clone();
                            props.section = sec_name.clone();
                            p.set_props(props.clone(), cx);
                            props
                        });
                        if let Some(w) = self.preview_win.as_ref().and_then(|w| w.upgrade()) {
                            w.update(cx, |root, cx| {
                                let pv = root.preview.clone();
                                pv.update(cx, |p, cx| p.set_props(props, cx));
                            });
                        }
                    }
                }
                self.inspector_tab = InspectorTab::Layout;
                cx.notify();
                return;
            }
        }
        // 方案路径 → 配色分区
        if let Some(rest) = path.strip_prefix("/color_schemes/") {
            if let Some(id) = rest.split('/').next() {
                self.scheme_edit = Some(id.to_string());
                self.stage_scheme = Some(id.to_string());
                self.sync_preview(cx);
            }
            self.inspector_tab = InspectorTab::Theme;
            cx.notify();
            return;
        }
        // descriptor 分区映射
        let tab = {
            let descriptors = self.descriptors.clone();
            descriptors
                .iter()
                .find(|d| path.starts_with(d.path.trim_end_matches("/x").trim_end_matches("/x")))
                .map(|d| match d.section.as_str() {
                    "metadata" | "style" => InspectorTab::General,
                    "color_scheme" => InspectorTab::Theme,
                    _ => InspectorTab::Appearance,
                })
        };
        self.inspector_tab = tab.unwrap_or(InspectorTab::General);
        cx.notify();
    }

    // ―― 配色分区（4.3）：方案增删复制 + 13+ 组颜色 ――
}

/// Popover trigger 包装：色块 Div + `Selectable`（Popover 触发器约束）。
pub(super) struct SwatchTrigger(pub(super) gpui_kit::Stateful<gpui_kit::Div>);

impl gpui_kit::base::Selectable for SwatchTrigger {
    fn selected(self, _: bool) -> Self {
        self
    }
    fn is_selected(&self) -> bool {
        false
    }
}

impl gpui_kit::IntoElement for SwatchTrigger {
    type Element = gpui_kit::Stateful<gpui_kit::Div>;
    fn into_element(self) -> Self::Element {
        self.0
    }
}

/// 键路径 → `custom_text` 中键 token 的字节区间（YAML 编辑器定位用）。
///
/// - 走查：块映射/列表键行 + 缩进栈跟踪当前路径；路径中的数字/`*` 段
///   （数组下标/通配）透明跳过（走查器不产出下标段）。
/// - 回退：末行含 `leaf:` 的行（流式映射/走查错位时兜底）。
pub(super) fn yaml_key_range(text: &str, path: &str) -> Option<std::ops::Range<usize>> {
    let segs: Vec<&str> = path
        .trim_matches('/')
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    if segs.is_empty() {
        return None;
    }
    let leaf = *segs.last().unwrap();
    // 数组下标/通配段：走查器不产出，比较时透明跳过
    let opaque = |s: &str| s.parse::<usize>().is_ok() || s == "*";

    // ―― 走查 ――
    let mut stack: Vec<(usize, usize)> = Vec::new(); // (键缩进, 已消费段数)
    let mut j = 0usize; // segs 游标
    let mut off = 0usize; // 行起始字节偏移
    for line in text.split_inclusive('\n') {
        let len = line.len();
        let body = line.trim_end_matches(['\n', '\r']);
        let mut indent = body.len() - body.trim_start().len();
        let mut rest = &body[indent..];
        if rest.starts_with('#') {
            off += len;
            continue;
        }
        // 列表 dash 透明剥离（`- key: v`；纯 `- v` 随后被键解析拒掉）
        while rest.starts_with('-')
            && (rest.len() == 1 || rest.as_bytes()[1] == b' ' || rest.as_bytes()[1] == b'\t')
        {
            let t = rest[1..].trim_start_matches([' ', '\t']);
            indent += rest.len() - t.len();
            rest = t;
        }
        if rest.is_empty() {
            off += len;
            continue;
        }
        let (kname, _, kend) = match parse_yaml_key(rest) {
            Some(t) => t,
            None => {
                off += len;
                continue;
            }
        };
        while let Some(&(ind, _)) = stack.last() {
            if ind >= indent {
                stack.pop();
            }
        }
        while j < segs.len() && opaque(segs[j]) {
            j += 1;
        }
        let matched = j < segs.len() && kname == segs[j];
        if matched {
            j += 1;
        }
        stack.push((indent, j));
        if matched && j == segs.len() {
            let base = off + indent; // 行首 + 键缩进 = rest 起点
            return Some(base..base + kend);
        }
        off += len;
    }

    // ―― 回退：最后一个 `leaf:` 行（流式映射等走查不到的形态）――
    let mut off = 0usize;
    let mut hit: Option<(usize, usize)> = None;
    for line in text.split_inclusive('\n') {
        let len = line.len();
        let body = line.trim_end_matches(['\n', '\r']);
        let start = body.len() - body.trim_start().len();
        if let Some((n, _, kend)) = parse_yaml_key(&body[start..]) {
            if n == leaf {
                hit = Some((off + start, off + start + kend));
            }
        }
        off += len;
    }
    hit.map(|(a, b)| a..b)
}

/// 键行解析：`rest` 起始处的 `key:` token → (键名去引号, token 起=0, token 止)。
/// 裸键不允许空白（`http://x` 值、`12:30` 等不误判）；引号键允许；冒号前允许空白。
fn parse_yaml_key(rest: &str) -> Option<(String, usize, usize)> {
    let (name, after) = match rest.as_bytes().first() {
        Some(&q @ (b'"' | b'\'')) => {
            let close = rest[1..].find(q as char)? + 1; // 闭引号下标
            (rest[1..close].to_string(), close + 1)
        }
        _ => {
            let colon = rest.find(':')?;
            let key = &rest[..colon];
            if key.is_empty() || key.contains(char::is_whitespace) {
                return None;
            }
            (key.to_string(), colon)
        }
    };
    let tail = &rest[after..];
    let pad = tail.len() - tail.trim_start().len();
    if !tail.trim_start().starts_with(':') {
        return None;
    }
    Some((name, 0, after + pad))
}

/// 枚举值 ↔ 选项匹配：字符串相等，或两侧都解析为整数且相等。
/// 裸 `v.as_i64() == o.parse::<i64>().ok()` 会让 `None == None` 成立——
/// 当前值是非数字字符串时全部非数字选项误匹配（行对齐 pill 双选中 quirk）；
/// 数值分支须 zip 后比相等。
pub(super) fn enum_opt_match(v: &Value, o: &str) -> bool {
    v.as_str() == Some(o)
        || v.as_i64()
            .zip(o.parse::<i64>().ok())
            .is_some_and(|(a, b)| a == b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_opt_match_string() {
        assert!(enum_opt_match(&Value::String("uniform".into()), "uniform"));
        assert!(!enum_opt_match(&Value::String("uniform".into()), "stretch"));
    }

    #[test]
    fn enum_opt_match_quirk_regression() {
        // 当前值字符串、选项非数字：裸 `== .ok()` 的 None == None 会全匹配
        let v = Value::String("stretch".into());
        assert!(enum_opt_match(&v, "stretch"));
        assert!(!enum_opt_match(&v, "uniform"));
    }

    #[test]
    fn enum_opt_match_numeric() {
        assert!(enum_opt_match(&Value::from(2), "2"));
        assert!(!enum_opt_match(&Value::from(2), "3"));
        assert!(!enum_opt_match(&Value::String("2".into()), "3"));
    }

    // ―― yaml_key_range（YAML 编辑器定位）――

    fn range_at<'t>(text: &'t str, path: &str) -> &'t str {
        let r = yaml_key_range(text, path).unwrap_or_else(|| panic!("{path} 未定位"));
        &text[r]
    }

    #[test]
    fn yaml_range_simple_nested() {
        let t = "metadata:\n  author: me\n  app_name: T\n";
        assert_eq!(range_at(t, "/metadata/app_name"), "app_name");
        assert_eq!(range_at(t, "/metadata"), "metadata");
        // 无前导斜杠等价
        assert_eq!(range_at(t, "metadata/app_name"), "app_name");
    }

    #[test]
    fn yaml_range_list_and_numeric_seg() {
        let t = "keyboard:\n  qwerty:\n    layout:\n      rows:\n        - width: 15\n          keys: 3\n        - width: 10\n          keys: 4\n";
        // 数字下标段透明跳过（走查器不产出下标）
        assert_eq!(range_at(t, "/keyboard/qwerty/layout/rows/1/width"), "width");
        assert_eq!(range_at(t, "/keyboard/qwerty/layout/rows/1/keys"), "keys");
        // 容器段（无下标）
        assert_eq!(range_at(t, "/keyboard/qwerty/layout/rows"), "rows");
    }

    #[test]
    fn yaml_range_sibling_shadowing() {
        // 无关子树（colors）夹在中间，缩进栈须正确弹出
        let t = "keyboard:\n  qwerty:\n    colors:\n      background: red\n      rim: blue\n  number:\n    keys:\n      a:\n        corner_radius: 8\n";
        assert_eq!(
            range_at(t, "/keyboard/number/keys/a/corner_radius"),
            "corner_radius"
        );
    }

    #[test]
    fn yaml_range_quoted_key() {
        let t = "color_schemes:\n  \"我的 方案\":\n    key_back_color: red\n";
        assert_eq!(
            range_at(t, "/color_schemes/我的 方案/key_back_color"),
            "key_back_color"
        );
    }

    #[test]
    fn yaml_range_colon_values_not_key() {
        // `url: http://x` 值含冒号不误判；`12:30` 值不影响键 `time`
        let t = "meta:\n  url: http://x\n  time: 12:30\n  ok: true\n";
        assert_eq!(range_at(t, "/meta/url"), "url");
        assert_eq!(range_at(t, "/meta/time"), "time");
    }

    #[test]
    fn yaml_range_comments_skipped() {
        let t = "# keyboard: fake\nmetadata:\n  # note: x\n  app_name: T\n";
        assert_eq!(range_at(t, "/metadata/app_name"), "app_name");
    }

    #[test]
    fn yaml_range_fallback_and_miss() {
        // 流式映射（走查不中）→ 末行 leaf 回退
        let t = "metadata: {app_name: T, author: me}\nextra:\n  author: other\n";
        assert_eq!(range_at(t, "/metadata/author"), "author");
        // 完全缺失 → None
        assert!(yaml_key_range(t, "/metadata/nope").is_none());
        assert!(yaml_key_range(t, "").is_none());
    }
}
