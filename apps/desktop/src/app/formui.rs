//! 表单引擎接线：配置缓存 + 输入框懒建/订阅 + pointer 写回 + 徽标过滤 + 跳转定位。

use super::*;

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

    /// 表单提交：文本 → 类型 Value → pointer 写回 → mutate_custom 管道。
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
            let mut v = form::text_value(&text, &ft);
            // 数值型 Select（如 style.dark_mode "0"/"1"/"2"）保持整数类型
            if matches!(ft, FieldType::Select) && matches!(cur, Some(Value::Number(_))) {
                if let Ok(n) = text.parse::<i64>() {
                    v = Value::Number(n.into());
                }
            }
            if cur == Some(&v) {
                return;
            }
            form::apply_set(&mut root, path, v);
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
    /// + 分组标题 + 单字段行。
    pub(super) fn render_form_sections(
        &mut self,
        colors: &ThemeColor,
        titles: &[&str],
        scheme: Option<&str>,
        root: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let catalog = Catalog::builtin();
        let unsupported = form::unsupported_paths(&catalog, &self.target);
        let descriptors = self.descriptors.clone();
        let mut out = div().flex().flex_col();
        out = out.child(self.form_header(colors, cx));
        for title in titles {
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
                let unsup = unsupported.iter().any(|p| pattern_matches(p, &path))
                    || form::feature_badge(&catalog, &path, &self.target).is_some();
                if self.version_filter && unsup {
                    continue;
                }
                rows = rows.child(self.form_row(d, &path, colors, root, window, cx));
                any = true;
            }
            if any {
                out = out.child(
                    div()
                        .flex()
                        .flex_col()
                        .border_b_1()
                        .border_color(colors.border)
                        .child(
                            div()
                                .px(rems(0.75))
                                .pt(rems(0.625))
                                .pb(px(2.))
                                .text_xs()
                                .font_semibold()
                                .text_color(colors.foreground.opacity(0.78))
                                .child(Self::section_title(title)),
                        )
                        .child(div().px(rems(0.75)).pb(rems(0.375)).child(rows)),
                );
            }
        }
        out
    }

    /// 单字段行（Figma 属性面板风格：左侧标签/说明，右侧紧凑控件）。
    pub(super) fn form_row(
        &mut self,
        d: &FieldDescriptor,
        path: &str,
        colors: &ThemeColor,
        root: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let ft = d.field_type;
        self.form_types.insert(path.to_string(), ft);
        let cur = ops::get_by_pointer(root, path);
        let cur_text = form::value_text(cur, &ft);
        let badge = form::feature_badge(&Catalog::builtin(), path, &self.target);
        let highlight = self.inspector_highlight.as_deref() == Some(path);
        let description = d.description.clone();

        let widget: Div = match &ft {
            FieldType::Color => {
                let e = self.form_input(path, window, cx);
                self.sync_input(&e, &cur_text, window, cx);
                let swatch = parse_color_hex(&cur_text)
                    .map(|c| {
                        div()
                            .w(px(18.))
                            .h(px(18.))
                            .flex_shrink_0()
                            .rounded_md()
                            .border_1()
                            .border_color(colors.border)
                            .bg(gpui_kit::rgb(c))
                    })
                    .unwrap_or_else(|| div().w(px(18.)).h(px(18.)));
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
                    .child(swatch)
            }
            FieldType::Boolean => {
                let cur_b = cur.and_then(Value::as_bool);
                let mut row = div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(2.))
                    .p(px(2.))
                    .w_full()
                    .rounded_md()
                    .bg(colors.muted);
                for (label, val, active) in [
                    ("真", true, cur_b == Some(true)),
                    ("假", false, cur_b == Some(false)),
                ] {
                    let weak = cx.entity().downgrade();
                    let p = path.to_string();
                    let mut cell = div()
                        .id(gpui_kit::ElementId::from(format!("fb-{path}-{val}")))
                        .cursor_pointer()
                        .flex_1()
                        .h(px(22.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_sm()
                        .text_xs()
                        .font_medium()
                        .text_color(if active {
                            colors.foreground
                        } else {
                            colors.muted_foreground
                        })
                        .hover(|s| s.text_color(colors.foreground))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            if let Some(this) = weak.upgrade() {
                                this.update(cx, |t, cx| {
                                    // 点已激活项 = 清除（回退默认）
                                    let text = if active {
                                        ""
                                    } else if val {
                                        "true"
                                    } else {
                                        "false"
                                    };
                                    t.commit_form_field(&p, text.to_string(), cx);
                                });
                            }
                        })
                        .child(label);
                    if active {
                        cell = cell
                            .bg(active_pill_bg(colors))
                            .border_1()
                            .border_color(colors.border)
                            .shadow_xs();
                    } else {
                        cell = cell
                            .bg(colors.muted.opacity(0.))
                            .border_1()
                            .border_color(colors.muted.opacity(0.));
                    }
                    row = row.child(cell);
                }
                row
            }
            FieldType::Select => {
                let opts: Vec<String> = d.options.clone().unwrap_or_default();
                if opts.is_empty() {
                    let e = self.form_input(path, window, cx);
                    self.sync_input(&e, &cur_text, window, cx);
                    div().child(Input::new(&e).small().cleanable(true))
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
                            let active = cur
                                .map(|v| {
                                    v.as_str() == Some(o.as_str())
                                        || v.as_i64() == o.parse::<i64>().ok()
                                })
                                .unwrap_or(false);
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
                                            let text =
                                                if active { String::new() } else { otxt.clone() };
                                            t.commit_form_field(&p, text, cx);
                                        });
                                    }
                                })
                                .child(o.clone())
                        }))
                }
            }
            FieldType::Number | FieldType::StringList | FieldType::Text => {
                let e = self.form_input(path, window, cx);
                self.sync_input(&e, &cur_text, window, cx);
                div().child(Input::new(&e).small().cleanable(true))
            }
        };

        div()
            .flex()
            .flex_row()
            .items_start()
            .gap(rems(0.5))
            .py(px(5.))
            .px(rems(0.25))
            .rounded_md()
            .when(highlight, |s| {
                s.bg(colors.accent.opacity(0.6))
                    .border_1()
                    .border_color(colors.primary.opacity(0.6))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(rems(0.25))
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(colors.foreground)
                                    .child(d.label.clone()),
                            )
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
                            }),
                    )
                    .when(!description.is_empty(), |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(colors.muted_foreground)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(description),
                        )
                    }),
            )
            .child(div().w(px(172.)).flex_shrink_0().child(widget))
    }

    /// 输入框显示同步（非聚焦时跟随配置；聚焦中不打断输入）。
    pub(super) fn sync_input(
        &mut self,
        e: &Entity<InputState>,
        want: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let fh = e.focus_handle(cx);
        if !fh.is_focused(window) {
            let cur = e.read(cx).value().to_string();
            if cur != want {
                e.update(cx, |i, cx| i.set_value(want.to_string(), window, cx));
            }
        }
    }

    /// 直接 pointer 写 Value（方案管理/自定义块共用）。
    pub(super) fn commit_pointer(
        &mut self,
        path: &str,
        value: Option<Value>,
        cx: &mut Context<Self>,
    ) {
        let mut root = self.cfg_value();
        match value {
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
        while existing.contains(&id) {
            n += 1;
            id = format!("{base}_{n}");
        }
        id
    }

    // ―― YAML 页签（4.3）：代码编辑器 + 格式化 + 诊断计数 ――

    /// 点击定位：path → 分区页签 + 高亮 + 布局选中（键路径）。
    pub(super) fn jump_to_path(&mut self, path: &str, cx: &mut Context<Self>) {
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
            if self.sections.contains(&sec_name) {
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
                                    break 'outer;
                                }
                            }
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
