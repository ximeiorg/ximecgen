//! 布局与手势分区：行/chip 编辑（数组行/对象行/合并键组）+ 按键检查器（七手势槽）。

use super::*;

/// 键 chip 拖拽载荷（行内换位 / 跨行移动）。
#[derive(Clone, Debug)]
pub(super) struct ChipDrag {
    pub ri: usize,
    pub ei: usize,
    pub id: String,
}

/// 拖拽跟手虚影（中性灰药丸；Render 无主题上下文，取固定色）。
struct ChipGhost(String);

impl Render for ChipGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(rems(0.5))
            .py(px(2.))
            .rounded_md()
            .text_xs()
            .bg(gpui_kit::rgb(0x4A4A4A))
            .text_color(gpui_kit::rgb(0xF0F0F0))
            .child(self.0.clone())
    }
}

impl Workspace {
    /// 拖放落点：同行 = 换位；跨行 = 源摘除 + 目标行插入（行独立，下标不受摘除影响）。
    pub(super) fn chip_drop(
        &mut self,
        src: &ChipDrag,
        dst_ri: usize,
        dst_ei: usize,
        cx: &mut Context<Self>,
    ) {
        let sec = self.layout_sec().unwrap_or_default();
        if src.ri == dst_ri {
            let (a, b) = (src.ei.min(dst_ei), src.ei.max(dst_ei));
            self.commit_rows(
                &sec,
                |rows| {
                    if let Some(items) = rows.get_mut(src.ri).and_then(Self::row_keys_mut) {
                        if a < items.len() && b < items.len() {
                            items.swap(a, b);
                        }
                    }
                },
                cx,
            );
            return;
        }
        let kid = src.id.clone();
        self.commit_rows(
            &sec,
            |rows| {
                if let Some(items) = rows.get_mut(src.ri).and_then(Self::row_keys_mut) {
                    if src.ei < items.len() {
                        items.remove(src.ei);
                    }
                }
                if let Some(items) = rows.get_mut(dst_ri).and_then(Self::row_keys_mut) {
                    items.insert(dst_ei.min(items.len()), Value::String(kid));
                }
            },
            cx,
        );
        self.layout_sel = None;
    }

    /// 选中 chip 左移/右移（行内 swap）。
    pub(super) fn chip_shift(&mut self, ri: usize, ei: usize, dir: isize, cx: &mut Context<Self>) {
        let sec = self.layout_sec().unwrap_or_default();
        self.commit_rows(
            &sec,
            |rows| {
                if let Some(items) = rows.get_mut(ri).and_then(Self::row_keys_mut) {
                    match dir {
                        -1 if ei > 0 => items.swap(ei - 1, ei),
                        1 if ei + 1 < items.len() => items.swap(ei, ei + 1),
                        _ => {}
                    }
                }
            },
            cx,
        );
    }

    /// 选中 chip 删除。
    pub(super) fn chip_del(&mut self, ri: usize, ei: usize, cx: &mut Context<Self>) {
        let sec = self.layout_sec().unwrap_or_default();
        self.commit_rows(
            &sec,
            |rows| {
                if let Some(items) = rows.get_mut(ri).and_then(Self::row_keys_mut) {
                    items.remove(ei.min(items.len().saturating_sub(1)));
                }
            },
            cx,
        );
        self.layout_sel = None;
    }

    /// 段级 rows 数组读写（缺段时创建）。`f` 就地改克隆出的 rows。
    pub(super) fn commit_rows(
        &mut self,
        sec: &str,
        f: impl FnOnce(&mut Vec<Value>),
        cx: &mut Context<Self>,
    ) {
        let mut root = self.cfg_value();
        let rows = root
            .pointer_mut(&format!("/keyboard/{sec}/layout/rows"))
            .and_then(Value::as_array_mut)
            .map(std::mem::take)
            .unwrap_or_default();
        let mut rows = rows;
        f(&mut rows);
        let base = format!("/keyboard/{sec}/layout/rows");
        if rows.is_empty() {
            form::remove_at(&mut root, &base);
        } else {
            form::apply_set(&mut root, &base, Value::Array(rows));
        }
        match parser::value_to_yaml(&root) {
            Ok(y) => self.mutate_custom(y, cx),
            Err(e) => {
                self.status = format!("布局写入失败：{e}").into();
                cx.notify();
            }
        }
    }

    /// 行的键容器（对象行 → keys 数组；数组行 → 自身；标量行 → 升级数组）。
    pub(super) fn row_keys_mut(row: &mut Value) -> Option<&mut Vec<Value>> {
        match row {
            Value::Object(map) => {
                let scalar = map.get("keys").and_then(Value::as_str).map(str::to_string);
                if let Some(s) = scalar {
                    map.insert("keys".into(), Value::Array(vec![Value::String(s)]));
                }
                map.get_mut("keys").and_then(Value::as_array_mut)
            }
            Value::Array(items) => Some(items),
            Value::String(s) => {
                let items = std::mem::take(s);
                *row = Value::Array(vec![Value::String(items)]);
                row.as_array_mut()
            }
            _ => None,
        }
    }

    /// 行 chip 显示 id（数组元素 = 合并键 → 组内拼接）。
    pub(super) fn chip_id(elem: &Value) -> String {
        match elem {
            Value::String(s) => s.clone(),
            Value::Array(items) => items.iter().map(Self::chip_id).collect::<Vec<_>>().join(""),
            other => other.to_string(),
        }
    }

    /// 行元素 id 列表（对象行取 keys；其余整行即元素列表）。
    pub(super) fn row_elems(row: &Value) -> Vec<Value> {
        match row {
            Value::Object(map) => match map.get("keys") {
                Some(Value::Array(items)) => items.clone(),
                Some(Value::String(s)) => vec![Value::String(s.clone())],
                _ => vec![],
            },
            Value::Array(items) => items.clone(),
            Value::String(s) => vec![Value::String(s.clone())],
            _ => vec![],
        }
    }

    /// 当前编辑段。
    pub(super) fn layout_sec(&self) -> Option<String> {
        if let Some(s) = self.layout_section.as_ref() {
            // layout_section_items = 下拉段 ∪ custom tablet 段（渲染期同步）
            if self.sections.contains(s) || self.layout_section_items.contains(s) {
                return Some(s.clone());
            }
        }
        if self.sections.contains(&self.stage_section) {
            return Some(self.stage_section.clone());
        }
        None
    }

    /// 选中 chip 的 id。
    pub(super) fn layout_sel_key(&self, root: &Value) -> Option<String> {
        if let Some(k) = self.layout_key.clone() {
            return Some(k);
        }
        let (ri, ei) = self.layout_sel?;
        let sec = self.layout_sec()?;
        let rows =
            ops::get_by_pointer(root, &format!("/keyboard/{sec}/layout/rows"))?.as_array()?;
        let row = rows.get(ri)?;
        Self::row_elems(row).get(ei).map(Self::chip_id)
    }

    /// 删除手势槽（清除按钮）。
    pub(super) fn commit_slot_remove(&mut self, sp: &str, cx: &mut Context<Self>) {
        let mut root = self.cfg_value();
        form::remove_at(&mut root, sp);
        match parser::value_to_yaml(&root) {
            Ok(y) => self.mutate_custom(y, cx),
            Err(e) => {
                self.status = format!("写入失败：{e}").into();
                cx.notify();
            }
        }
    }

    /// 插入 chip（新键输入 Enter）。
    /// 提交段布局类型（/keyboard/{sec}/type；下拉或自定义输入共用）。
    pub(super) fn commit_sec_type(&mut self, t: &str, cx: &mut Context<Self>) {
        let Some(sec) = self.layout_sec() else {
            return;
        };
        let mut r = self.cfg_value();
        if let Some(m) = r
            .pointer_mut(&format!("/keyboard/{sec}"))
            .and_then(Value::as_object_mut)
        {
            m.insert("type".into(), Value::String(t.to_string()));
        }
        if let Ok(y) = parser::value_to_yaml(&r) {
            self.mutate_custom(y, cx);
        }
        self.layout_sel = None;
        self.layout_key = None;
    }

    pub(super) fn layout_chip_add(&mut self, kid: &str, cx: &mut Context<Self>) {
        // 行内添加（行尾 ＋ 激活）优先：追加到该行
        if let Some(ri) = self.layout_row_add.take() {
            let sec = self.layout_sec().unwrap_or_default();
            self.commit_rows(
                &sec,
                |rows| {
                    while rows.len() <= ri {
                        rows.push(Value::Array(vec![]));
                    }
                    if let Some(items) = rows.get_mut(ri).and_then(Self::row_keys_mut) {
                        items.push(Value::String(kid.into()));
                    }
                },
                cx,
            );
            cx.notify();
            return;
        }
        // 侧列（layout.left / right）追加目标次之
        if let Some(target) = self.layout_list_target.take() {
            let mut root = self.cfg_value();
            let arr = root.pointer_mut(&target).and_then(Value::as_array_mut);
            match arr {
                Some(items) => items.push(Value::String(kid.to_string())),
                None => form::apply_set(
                    &mut root,
                    &target,
                    Value::Array(vec![Value::String(kid.to_string())]),
                ),
            }
            if let Ok(y) = parser::value_to_yaml(&root) {
                self.mutate_custom(y, cx);
            }
            cx.notify();
            return;
        }
        let Some(sec) = self.layout_sec() else { return };
        let at = self.layout_sel;
        self.commit_rows(
            &sec,
            |rows| {
                let ri = at
                    .map(|(r, _)| r.min(rows.len().saturating_sub(1)))
                    .unwrap_or(0);
                if let Some(row) = rows.get_mut(ri) {
                    let items = Self::row_keys_mut(row);
                    if let Some(items) = items {
                        let at_ei = at.map(|(_, e)| e + 1).unwrap_or(items.len());
                        items.insert(at_ei.min(items.len()), Value::String(kid.into()));
                    }
                }
            },
            cx,
        );
    }

    pub(super) fn layout_inspector(
        &mut self,
        colors: &ThemeColor,
        root: &Value,
        sec: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(kid) = self.layout_sel_key(root) else {
            return div();
        };
        let base = format!("/keyboard/{sec}/keys/{kid}");
        let weak = cx.entity().downgrade();
        // 段内 keys 列表（可不来自行：面板/T9/手写键）
        let keys_names: Vec<String> = root
            .pointer(&format!("/keyboard/{sec}/keys"))
            .and_then(Value::as_object)
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default();
        let mut key_chips = div().flex().flex_row().flex_wrap().gap(rems(0.25));
        // 空段不出「keys (0)」空行
        if !keys_names.is_empty() {
            key_chips = key_chips.px(rems(0.5)).py(rems(0.5)).child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(format!("keys（{}）", keys_names.len())),
            );
        }
        for kname in &keys_names {
            let w = weak.clone();
            let kn = kname.clone();
            let active = kname == &kid;
            key_chips = key_chips.child(
                div()
                    .id(gpui_kit::ElementId::from(format!("lay-key-{sec}-{kname}")))
                    .cursor_pointer()
                    .text_xs()
                    .px(rems(0.5))
                    .py(rems(0.125))
                    .rounded_md()
                    .bg(if active {
                        colors.sidebar_accent.opacity(0.8)
                    } else {
                        colors.sidebar.opacity(0.4)
                    })
                    .text_color(if active {
                        colors.foreground
                    } else {
                        colors.muted_foreground
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(this) = w.upgrade() {
                            this.update(cx, |t, cx| {
                                t.layout_key = Some(kn.clone());
                                t.layout_sel = None;
                                cx.notify();
                            });
                        }
                    })
                    .child(kname.clone()),
            );
        }
        // 按键检查器头
        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                div().text_sm().child(format!("按键检查器：{kid}")).child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(base.to_string()),
                ),
            )
            .child({
                let w = weak.clone();
                div()
                    .id("layout-key-clear")
                    .cursor_pointer()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .hover(|s| s.text_color(colors.foreground))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(this) = w.upgrade() {
                            this.update(cx, |t, cx| {
                                t.layout_sel = None;
                                t.layout_key = None;
                                // 聚焦视图：收起回完整结构页
                                t.key_focus = None;
                                cx.notify();
                            });
                        }
                    })
                    .child("收起 ✕")
            });

        // 手势槽
        const SLOTS: [&str; 7] = [
            "tap",
            "double_tap",
            "long_press",
            "swipe_up",
            "swipe_down",
            "swipe_left",
            "swipe_right",
        ];
        let mut slots = div().flex().flex_col().gap(rems(0.25));
        for slot in SLOTS {
            let sp = format!("{base}/{slot}");
            let sp_clear = sp.clone();
            let cur = ops::get_by_pointer(root, &sp);
            let summary = match cur {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Object(m)) => {
                    let mut parts = vec![];
                    for k in ["action", "value", "label", "icon"] {
                        if let Some(v) = m.get(k).and_then(Value::as_str).filter(|s| !s.is_empty())
                        {
                            parts.push(format!("{k}:{v}"));
                        }
                    }
                    if parts.is_empty() {
                        "（空对象）".into()
                    } else {
                        parts.join(" · ")
                    }
                }
                _ => "（未配置）".into(),
            };
            let open = self.layout_slot_open.as_deref() == Some(slot)
                || (self.layout_slot_open.is_none() && slot == "tap");
            // 槽头
            let weak_h = weak.clone();
            let slot_open = slot.to_string();
            let header = div()
                .id(gpui_kit::ElementId::from(format!("slot-{slot}")))
                .flex()
                .flex_row()
                .items_center()
                .gap(rems(0.375))
                .cursor_pointer()
                .py(rems(0.125))
                .child(div().text_xs().w(px(64.)).child(slot))
                .child(
                    div()
                        .flex_1()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(summary),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(if open { "▾" } else { "▸" }),
                )
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if let Some(this) = weak_h.upgrade() {
                        this.update(cx, |t, cx| {
                            t.layout_slot_open =
                                if t.layout_slot_open.as_deref() == Some(slot_open.as_str()) {
                                    None
                                } else {
                                    Some(slot_open.clone())
                                };
                            cx.notify();
                        });
                    }
                });
            // 清除槽
            let weak_c = weak.clone();
            let clear = div()
                .id(gpui_kit::ElementId::from(format!("slot-clear-{slot}")))
                .cursor_pointer()
                .text_xs()
                .text_color(colors.muted_foreground)
                .hover(|s| s.text_color(colors.foreground))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if let Some(this) = weak_c.upgrade() {
                        this.update(cx, |t, cx| {
                            t.form_inputs.remove(&sp_clear);
                            t.commit_slot_remove(&sp_clear, cx);
                        });
                    }
                })
                .child("清除");
            // 未配置槽不出「清除」（没东西可清）
            let header_row = div()
                .flex()
                .flex_row()
                .items_center()
                .child(header)
                .when(cur.is_some(), |d| d.child(clear));

            let mut body = div().flex().flex_col().gap(rems(0.125)).pl(rems(0.5));
            if open {
                for (field, label, desc) in [
                    ("action", "动作", ""),
                    ("value", "值", ""),
                    ("label", "标签", ""),
                    ("icon", "图标", "@前缀图标名（language/emoji/…）"),
                    (
                        "composition",
                        "组合语义",
                        "literal=字面提交（组合态键值按字面上屏）",
                    ),
                    (
                        "use",
                        "预设引用",
                        "keyboard.actions 预设名；只写 use 时其它字段忽略",
                    ),
                ] {
                    if field == "action" {
                        // 动作枚举（gesture.rs GESTURE_ACTIONS ∪ 当前值——
                        // 自定义/未知动作不被下拉吞掉）
                        let mut opts: Vec<String> = xime_config_core::gesture::GESTURE_ACTIONS
                            .iter()
                            .map(|s| s.to_string())
                            .collect();
                        if let Some(cur) = ops::get_by_pointer(root, &format!("{sp}/action"))
                            .and_then(Value::as_str)
                        {
                            if !opts.contains(&cur.to_string()) {
                                opts.push(cur.to_string());
                            }
                        }
                        body = body.child(self.form_pointer_row_opts(
                            &format!("{sp}/{field}"),
                            label,
                            desc,
                            FieldType::Select,
                            Some(opts),
                            root,
                            colors,
                            false,
                            window,
                            cx,
                        ));
                        continue;
                    }
                    if field == "composition" {
                        // 组合语义枚举（gesture.rs 闭集：literal=字面提交）
                        body = body.child(self.form_pointer_row_opts(
                            &format!("{sp}/{field}"),
                            label,
                            desc,
                            FieldType::Select,
                            Some(vec!["literal".to_string()]),
                            root,
                            colors,
                            false,
                            window,
                            cx,
                        ));
                        continue;
                    }
                    if field == "use" {
                        // 预设引用枚举：custom keyboard.actions 预设名键
                        // ∪ 当前值；没配预设（空）→ Select 分支回落手输
                        let mut opts: Vec<String> = root
                            .pointer("/keyboard/actions")
                            .and_then(Value::as_object)
                            .map(|o| o.keys().cloned().collect())
                            .unwrap_or_default();
                        if let Some(cur) =
                            ops::get_by_pointer(root, &format!("{sp}/use")).and_then(Value::as_str)
                        {
                            if !opts.contains(&cur.to_string()) {
                                opts.push(cur.to_string());
                            }
                        }
                        body = body.child(self.form_pointer_row_opts(
                            &format!("{sp}/{field}"),
                            label,
                            desc,
                            FieldType::Select,
                            Some(opts),
                            root,
                            colors,
                            false,
                            window,
                            cx,
                        ));
                        continue;
                    }
                    body = body.child(self.form_pointer_row(
                        &format!("{sp}/{field}"),
                        label,
                        desc,
                        FieldType::Text,
                        root,
                        colors,
                        false,
                        window,
                        cx,
                    ));
                }
                body = body.child(self.form_pointer_row_opts(
                    &format!("{sp}/display"),
                    "绘制",
                    "key=键面 / bubble=气泡 / both=都画",
                    FieldType::Select,
                    Some(vec!["key".into(), "bubble".into(), "both".into()]),
                    root,
                    colors,
                    false,
                    window,
                    cx,
                ));
                body = body.child(self.form_pointer_row(
                    &format!("{sp}/bubble"),
                    "气泡",
                    "false = 不弹气泡直接执行",
                    FieldType::Boolean,
                    root,
                    colors,
                    false,
                    window,
                    cx,
                ));
            }

            slots = slots.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(rems(0.125))
                    .child(header_row)
                    .child(body),
            );
        }

        let width = self.form_pointer_row(
            &format!("{base}/width"),
            "键宽权重",
            ">0 生效；缺省字母 1 / 功能键内置默认",
            FieldType::Number,
            root,
            colors,
            false,
            window,
            cx,
        );

        div()
            .flex()
            .flex_col()
            .gap(rems(0.25))
            .border_t_1()
            .border_color(colors.sidebar_border)
            .child(key_chips)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(rems(0.25))
                    .px(rems(0.5))
                    .py(rems(0.5))
                    .child(header)
                    .child(width)
                    .child(slots)
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child("long_press values 列表等复杂形态在 YAML 视图编辑"),
                    ),
            )
    }

    pub(super) fn render_inspector_layout(
        &mut self,
        colors: &ThemeColor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let root = self.cfg_value();
        // 下拉项 = 布局下拉段 ∪ custom 的 `*_tablet` 段（点平板键跳转后
        // 要能回显/切回 tablet 段）
        let mut sections = self.sections.clone();
        if let Some(kb) = root.pointer("/keyboard").and_then(Value::as_object) {
            for k in kb.keys() {
                if k.ends_with("_tablet") && !sections.contains(k) {
                    sections.push(k.clone());
                }
            }
        }
        // 键盘段下拉（属性面板风格）
        let weak = cx.entity().downgrade();
        if self.layout_section_items != sections {
            self.layout_section_items = sections.clone();
            self.layout_section_select
                .update(cx, |s, cx| s.set_items(sections.clone(), window, cx));
        }
        // 同步后再取段（layout_sec 依赖 layout_section_items 收编 tablet）
        let sec = self.layout_sec();
        let sel_idx = sec
            .as_ref()
            .and_then(|s| sections.iter().position(|n| n == s));
        let cur_idx = self
            .layout_section_select
            .read(cx)
            .selected_index(cx)
            .map(|p| p.row);
        if cur_idx != sel_idx {
            self.layout_section_select.update(cx, |s, cx| {
                s.set_selected_index(sel_idx.map(IndexPath::new), window, cx)
            });
        }
        // 预览点键聚焦视图：右栏只出该键检查器（段/行结构是点击前就知道的，
        // 不再陪跑）；「收起 ✕」回完整结构页
        let focus = self.key_focus.clone();
        let head = if focus.is_some() {
            div()
        } else {
            // 同行布局（与 fields 行同构：标签左 + 下拉右）
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(rems(0.5))
                // 基线 0.5rem（与正文 fields/行卡片同一条线）
                .px(rems(0.5))
                .py(rems(0.5))
                .border_b_1()
                .border_color(colors.border)
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(colors.foreground.opacity(0.78))
                        .child("键盘段"),
                )
                .child(
                    div().flex_1().min_w_0().child(
                        Select::new(&self.layout_section_select)
                            .id("layout-section")
                            .small()
                            .w_full(),
                    ),
                )
        };

        let body = if focus.is_some() {
            match sec {
                None => div()
                    .p(rems(0.75))
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child("没有带 keys 的键盘段"),
                Some(sec) => self.layout_inspector(colors, &root, &sec, window, cx),
            }
        } else {
            match sec {
                None => div()
                    .p(rems(0.75))
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child("配置里没有带 keys 的键盘段"),
                Some(sec) => {
                    let mut col = div().flex().flex_col();
                    // 段级 layout 字段（统一 0.5rem 缩进：fields 0.25 + form_row 0.25，
                    // 与侧列/行卡片/添加行/新键输入同一条基线）
                    let mut fields = div().flex().flex_col();
                    fields = fields
                        .child(self.form_pointer_row(
                            &format!("/keyboard/{sec}/layout/columns"),
                            "uniform 列数",
                            "uniform 行宽 = 键数 ÷ 此列数；未设/≤0 忽略",
                            FieldType::Number,
                            &root,
                            colors,
                            false,
                            window,
                            cx,
                        ))
                        .child(self.form_pointer_row_opts(
                            &format!("/keyboard/{sec}/layout/row_align"),
                            "行对齐",
                            "uniform=按列宽 / stretch=铺满",
                            FieldType::Select,
                            Some(vec!["uniform".into(), "stretch".into()]),
                            &root,
                            colors,
                            false,
                            window,
                            cx,
                        ))
                        .child({
                            // 布局类型：标准单行 form 行（ⓘ 描述 + Select/长枚举
                            // 自动下拉）；自定义类型输入只在当前值不在已知五类时
                            // 出现（编辑非常规形态才需要）。
                            // type = 段的渲染形态（full 全键盘/t9/笔画/手写/面板三列）；
                            // 行键排列是 layout.rows（键面布局），两者不同层。
                            let cur_type =
                                ops::get_by_pointer(&root, &format!("/keyboard/{sec}/type"))
                                    .and_then(Value::as_str)
                                    .unwrap_or("")
                                    .to_string();
                            let known5 = ["full", "t9", "stroke", "handwriting", "columns"];
                            let mut type_opts: Vec<String> =
                                known5.iter().map(|s| s.to_string()).collect();
                            if let Some(kb) = root.pointer("/keyboard").and_then(Value::as_object) {
                                for sv in kb.values() {
                                    if let Some(t) = sv.get("type").and_then(Value::as_str) {
                                        if !type_opts.contains(&t.to_string()) {
                                            type_opts.push(t.to_string());
                                        }
                                    }
                                }
                            }
                            if !cur_type.is_empty() && !type_opts.contains(&cur_type) {
                                type_opts.push(cur_type.clone());
                            }
                            let custom =
                                !cur_type.is_empty() && !known5.contains(&cur_type.as_str());
                            div()
                                .flex()
                                .flex_col()
                                .child(self.form_pointer_row_dropdown(
                                    &format!("/keyboard/{sec}/type"),
                                    "布局类型",
                                    "段的渲染形态：全键盘/九键/笔画/手写/面板三列；缺省按段名推断",
                                    FieldType::Select,
                                    Some(type_opts),
                                    &root,
                                    colors,
                                    false,
                                    window,
                                    cx,
                                ))
                                .when(custom, |d| {
                                    d.child(div().flex().flex_row().pl(px(2.)).child(
                                        div().flex_1().child(
                                            Input::new(&self.layout_sec_type_new).cleanable(true),
                                        ),
                                    ))
                                })
                        })
                        .child(self.form_pointer_row(
                            &format!("/keyboard/{sec}/schemas"),
                            "绑定输入方案（schemas）",
                            "schema id 列表（逗号分隔）；并集追加",
                            FieldType::StringList,
                            &root,
                            colors,
                            false,
                            window,
                            cx,
                        ))
                        .child(self.form_pointer_row_opts(
                            &format!("/keyboard/{sec}/button_layout"),
                            "键面布局模式",
                            "仅 full 段：standard=居中 / compact=左上",
                            FieldType::Select,
                            Some(vec!["standard".into(), "compact".into()]),
                            &root,
                            colors,
                            false,
                            window,
                            cx,
                        ));
                    // side_symbols 仅 T9/笔画渲染消费（数字面板左列是显式
                    // layout.left 键列表）；其余类型不出该行
                    let side_sym = root
                        .pointer(&format!("/keyboard/{sec}/type"))
                        .and_then(Value::as_str)
                        .and_then(xime_config_core::resolved::parse_section_type)
                        .unwrap_or_else(|| xime_config_core::resolved::infer_section_kind(&sec));
                    if matches!(
                        side_sym,
                        xime_config_core::resolved::SectionKind::T9
                            | xime_config_core::resolved::SectionKind::Stroke
                    ) {
                        fields = fields.child(self.form_pointer_row(
                            &format!("/keyboard/{sec}/side_symbols"),
                            "左侧快捷符号（T9/笔画）",
                            "字符串列表（逗号分隔）；≤4 等分，>4 滚动",
                            FieldType::StringList,
                            &root,
                            colors,
                            false,
                            window,
                            cx,
                        ));
                    }
                    col = col.child(div().px(rems(0.25)).child(fields));
                    // 按键检查器上移：预览点键跳过来直接可见（免滚过行列表）
                    col = col.child(self.layout_inspector(colors, &root, &sec, window, cx));
                    // 面板/T9 侧列（left / right）
                    for (side, label) in [
                        ("left", "左列（键柱/单键）"),
                        ("right", "右列（键柱/单键）"),
                    ] {
                        if ops::get_by_pointer(&root, &format!("/keyboard/{sec}/layout/{side}"))
                            .is_some()
                        {
                            col = col
                                .child(self.render_side_list(colors, &sec, side, label, &root, cx));
                        }
                    }
                    // 行列表
                    let rows_val =
                        ops::get_by_pointer(&root, &format!("/keyboard/{sec}/layout/rows"));
                    let rows = rows_val
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    if rows.is_empty() {
                        col = col.child(
                            div()
                                .text_xs()
                                .text_color(colors.muted_foreground)
                                .p(rems(0.5))
                                .child(
                                    "（未配置行——用基座布局；添加行后按索引覆盖，缺行回退基座）",
                                ),
                        );
                    }
                    for (ri, row) in rows.iter().enumerate() {
                        // 卡片缩进 0.25：边框与 fields/侧列/添加行的 0.5rem 基线对齐
                        col = col.child(div().px(rems(0.25)).pb(rems(0.25)).child(
                            self.render_layout_row(colors, &sec, ri, row, &root, window, cx),
                        ));
                    }
                    // 添加行
                    let weak_a = weak.clone();
                    col = col.child({
                        let w = weak_a.clone();
                        let sec2 = sec.clone();
                        div()
                            .id("layout-row-add")
                            .cursor_pointer()
                            .text_xs()
                            .px(rems(0.5))
                            .py(rems(0.25))
                            .text_color(colors.muted_foreground)
                            .hover(|s| s.text_color(colors.foreground))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                if let Some(this) = w.upgrade() {
                                    this.update(cx, |t, cx| {
                                        let sec = sec2.clone();
                                        t.commit_rows(
                                            &sec,
                                            |rows| rows.push(Value::Array(vec![])),
                                            cx,
                                        );
                                        t.status = "已添加行（选中后输入键 id 插入）".into();
                                    });
                                }
                            })
                            .child("＋ 添加行")
                    });
                    // 新键输入
                    col = col.child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(rems(0.375))
                            .px(rems(0.5))
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&self.layout_new_key).cleanable(true)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .child("Enter 插入选中行（或点侧列＋后追加到该列）"),
                            ),
                    );
                    col = col.child(self.render_actions_block(colors, &root, window, cx));
                    col
                }
            }
        };

        div().flex_1().flex().flex_col().child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .overflow_y_scrollbar()
                .child(head)
                .child(body),
        )
    }

    /// 单行卡片：行头（对齐/宽度/移动/删除）+ chips + 行宽。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_layout_row(
        &mut self,
        colors: &ThemeColor,
        sec: &str,
        ri: usize,
        row: &Value,
        root: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let sec = sec.to_string();
        let sec = sec.as_str();
        let weak = cx.entity().downgrade();
        let is_object = row.is_object();
        let align = if is_object {
            row.get("align")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        } else {
            String::new()
        };

        // align choice（继承/uniform/stretch）
        let sec_owned = sec.to_string();
        let align_choice = |label: &'static str,
                            val: Option<&'static str>,
                            active: bool,
                            weak: &gpui_kit::WeakEntity<Workspace>| {
            let w = weak.clone();
            let v = val.map(str::to_string);
            let sec_a = sec_owned.clone();
            div()
                .id(gpui_kit::ElementId::from(format!("lay-al-{ri}-{label}")))
                .cursor_pointer()
                .text_xs()
                .px(rems(0.375))
                .rounded_sm()
                .bg(if active {
                    colors.sidebar_accent.opacity(0.7)
                } else {
                    colors.sidebar.opacity(0.4)
                })
                .text_color(if active {
                    colors.foreground
                } else {
                    colors.muted_foreground
                })
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if let Some(this) = w.upgrade() {
                        this.update(cx, |t, cx| {
                            let v = v.clone();
                            let sec = sec_a.clone();
                            t.commit_rows(
                                &sec,
                                |rows| {
                                    if let Some(row) = rows.get_mut(ri) {
                                        match &v {
                                            None => {
                                                if let Some(map) = row.as_object_mut() {
                                                    map.remove("align");
                                                }
                                            }
                                            Some(x) => {
                                                // 数组/标量行无对象容器 → 升级对象形态
                                                // {keys: 原行, align}，否则写入被
                                                // as_object_mut 静默吞掉
                                                if !row.is_object() {
                                                    let keys = std::mem::take(row);
                                                    let mut map = serde_json::Map::new();
                                                    map.insert("keys".into(), keys);
                                                    map.insert(
                                                        "align".into(),
                                                        Value::String(x.to_string()),
                                                    );
                                                    *row = Value::Object(map);
                                                } else if let Some(map) = row.as_object_mut() {
                                                    map.insert(
                                                        "align".into(),
                                                        Value::String(x.to_string()),
                                                    );
                                                }
                                            }
                                        }
                                    }
                                },
                                cx,
                            );
                        });
                    }
                })
                .child(label)
        };
        let mut head = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(rems(0.25))
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(format!("行 {ri}")),
            );
        head = head.child(align_choice(
            "继承",
            None,
            !is_object || align.is_empty(),
            &weak,
        ));
        head = head.child(align_choice(
            "uniform",
            Some("uniform"),
            align == "uniform",
            &weak,
        ));
        head = head.child(align_choice(
            "stretch",
            Some("stretch"),
            align == "stretch",
            &weak,
        ));
        head = head.child(div().flex_1());
        // 行移动/删除
        for (label, dir) in [("↑", -1isize), ("↓", 1), ("✕", 0)] {
            let w = weak.clone();
            let sec = sec.to_string();
            head = head.child({
                div()
                    .id(gpui_kit::ElementId::from(format!("lay-rowop-{ri}-{label}")))
                    .cursor_pointer()
                    .text_xs()
                    .px(rems(0.375))
                    .text_color(colors.muted_foreground)
                    .hover(|s| s.text_color(colors.foreground))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(this) = w.upgrade() {
                            this.update(cx, |t, cx| {
                                let sec = sec.clone();
                                match dir {
                                    -1 => t.commit_rows(
                                        &sec,
                                        |rows| {
                                            if ri > 0 {
                                                rows.swap(ri - 1, ri);
                                            }
                                        },
                                        cx,
                                    ),
                                    1 => t.commit_rows(
                                        &sec,
                                        |rows| {
                                            if ri + 1 < rows.len() {
                                                rows.swap(ri, ri + 1);
                                            }
                                        },
                                        cx,
                                    ),
                                    _ => t.commit_rows(
                                        &sec,
                                        |rows| {
                                            if ri < rows.len() {
                                                rows.remove(ri);
                                            }
                                        },
                                        cx,
                                    ),
                                }
                                t.layout_sel = None;
                            });
                        }
                    })
                    .child(label)
            });
        }

        // chips：裸药丸（点击选中 → 键检查器；拖拽换位/跨行移动）
        // + 行尾 ＋ 内联添加；操作按钮收进选中操作条（不再每 chip 三枚）
        let elems = Self::row_elems(row);
        let mut chip_row = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(rems(0.25));
        for (ei, elem) in elems.iter().enumerate() {
            let id = Self::chip_id(elem);
            let selected = self.layout_sel == Some((ri, ei));
            let w_sel = weak.clone();
            let w_drop = weak.clone();
            let id_click = id.clone();
            let mut chip = div()
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .text_xs()
                .px(rems(0.375))
                .py(px(2.))
                .rounded_md()
                .when(selected, |s| {
                    s.border_1().border_color(colors.primary.opacity(0.6))
                })
                .bg(if selected {
                    colors.sidebar_accent.opacity(0.8)
                } else {
                    colors.sidebar.opacity(0.4)
                })
                .text_color(if selected {
                    colors.foreground
                } else {
                    colors.muted_foreground
                })
                .child(id.clone());
            // 拖拽换位/跨行（Div 无 on_drag 方法，走 Interactivity 固有 API）
            chip.interactivity().on_drag(
                ChipDrag {
                    ri,
                    ei,
                    id: id.clone(),
                },
                |v: &ChipDrag, _, _, cx| cx.new(|_| ChipGhost(v.id.clone())),
            );
            chip.interactivity().on_drop({
                move |ev: &ChipDrag, _, cx| {
                    if let Some(this) = w_drop.upgrade() {
                        this.update(cx, |t, cx| t.chip_drop(ev, ri, ei, cx));
                    }
                }
            });
            let chip = chip
                .id(gpui_kit::ElementId::from(format!("lay-chip-{ri}-{ei}")))
                .on_mouse_down(MouseButton::Left, {
                    move |_, _, cx| {
                        if let Some(this) = w_sel.upgrade() {
                            this.update(cx, |t, cx| {
                                t.layout_sel = Some((ri, ei));
                                t.layout_key = Some(id_click.clone());
                                cx.notify();
                            });
                        }
                    }
                });
            chip_row = chip_row.child(chip);
        }
        if elems.is_empty() {
            chip_row = chip_row.child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child("（空行）"),
            );
        }
        // 行尾添加：＋ chip → 内联输入（共享 new-key 输入框，Enter 提交）
        if self.layout_row_add == Some(ri) {
            let w_off = weak.clone();
            chip_row = chip_row
                .child(
                    div()
                        .w(px(90.))
                        .child(Input::new(&self.layout_new_key).cleanable(true)),
                )
                .child(
                    div()
                        .id(gpui_kit::ElementId::from(format!("lay-rowadd-off-{ri}")))
                        .cursor_pointer()
                        .text_xs()
                        .px(rems(0.25))
                        .text_color(colors.muted_foreground)
                        .hover(|s| s.text_color(colors.foreground))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            if let Some(this) = w_off.upgrade() {
                                this.update(cx, |t, _| t.layout_row_add = None);
                            }
                        })
                        .child("✕"),
                );
        } else {
            let w_add = weak.clone();
            chip_row = chip_row.child(
                div()
                    .id(gpui_kit::ElementId::from(format!("lay-rowadd-{ri}")))
                    .cursor_pointer()
                    .text_xs()
                    .px(rems(0.375))
                    .py(px(2.))
                    .rounded_md()
                    .text_color(colors.muted_foreground)
                    .hover(|s| s.text_color(colors.foreground))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(this) = w_add.upgrade() {
                            this.update(cx, |t, cx| {
                                t.layout_row_add = Some(ri);
                                t.layout_sel = None;
                                cx.notify();
                            });
                        }
                    })
                    .child("＋"),
            );
        }

        // 选中操作条（chip 被选中才出现）：左移/右移/删除
        let op_bar = if self.layout_sel.is_some_and(|(r, _)| r == ri) {
            let sel_id = self
                .layout_sel
                .and_then(|(_, e)| Self::row_elems(row).get(e).map(Self::chip_id));
            let mut bar = div()
                .flex()
                .flex_row()
                .items_center()
                .gap(rems(0.25))
                .pt(px(2.))
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(format!("{} ", sel_id.unwrap_or_default())),
                );
            for op in ["◀", "▶", "✕"] {
                let w_op = weak.clone();
                bar = bar.child(
                    div()
                        .id(gpui_kit::ElementId::from(format!("lay-op-{ri}-{op}")))
                        .cursor_pointer()
                        .text_xs()
                        .px(rems(0.375))
                        .rounded_sm()
                        .bg(colors.sidebar.opacity(0.4))
                        .text_color(colors.muted_foreground)
                        .hover(|s| s.text_color(colors.foreground))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            let Some(this) = w_op.upgrade() else {
                                return;
                            };
                            this.update(cx, |t, cx| {
                                let Some((r, e)) = t.layout_sel else {
                                    return;
                                };
                                match op {
                                    "◀" => t.chip_shift(r, e, -1, cx),
                                    "▶" => t.chip_shift(r, e, 1, cx),
                                    _ => t.chip_del(r, e, cx),
                                }
                            });
                        })
                        .child(op),
                );
            }
            bar
        } else {
            div()
        };

        // 行宽（对象行才展示）
        let width_row = if is_object {
            Some(self.form_pointer_row(
                &format!("/keyboard/{sec}/layout/rows/{ri}/width"),
                "行宽",
                "0..1；缺省/含功能键 = 铺满",
                FieldType::Number,
                root,
                colors,
                false,
                window,
                cx,
            ))
        } else {
            None
        };

        let mut card = div()
            .flex()
            .flex_col()
            .gap(rems(0.25))
            .p(rems(0.5))
            .rounded_md()
            .border_1()
            .border_color(colors.sidebar_border)
            .child(head)
            .child(chip_row)
            .child(op_bar);
        if let Some(wr) = width_row {
            card = card.child(wr);
        }
        card
    }

    /// 面板/T9 侧列（layout.left / right）编辑：chips + 删除 + ＋追加目标。
    pub(super) fn render_side_list(
        &mut self,
        colors: &ThemeColor,
        sec: &str,
        side: &str,
        label: &str,
        root: &Value,
        cx: &mut Context<Self>,
    ) -> Div {
        let path = format!("/keyboard/{sec}/layout/{side}");
        let items: Vec<Value> = ops::get_by_pointer(root, &path)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let weak = cx.entity().downgrade();
        let mut row = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(rems(0.25))
            .px(rems(0.5))
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(label.to_string()),
            );
        for (i, item) in items.iter().enumerate() {
            let text = match item {
                Value::String(s) => s.clone(),
                Value::Array(a) => format!(
                    "[{}]",
                    a.iter()
                        .map(|v| v.as_str().unwrap_or("?").to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                ),
                other => other.to_string(),
            };
            let w = weak.clone();
            let p = path.clone();
            row = row.child(
                div()
                    .id(gpui_kit::ElementId::from(format!("side-{sec}-{side}-{i}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.125))
                    .text_xs()
                    .px(rems(0.375))
                    .py(rems(0.125))
                    .rounded_md()
                    .bg(colors.sidebar.opacity(0.4))
                    .child(text)
                    .child(
                        div()
                            .id(gpui_kit::ElementId::from(format!(
                                "side-del-{sec}-{side}-{i}"
                            )))
                            .cursor_pointer()
                            .text_color(colors.muted_foreground)
                            .hover(|s| s.text_color(colors.foreground))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                if let Some(this) = w.upgrade() {
                                    this.update(cx, |t, cx| {
                                        let mut r = t.cfg_value();
                                        if let Some(arr) =
                                            r.pointer_mut(&p).and_then(Value::as_array_mut)
                                        {
                                            if i < arr.len() {
                                                arr.remove(i);
                                            }
                                        }
                                        if let Ok(y) = parser::value_to_yaml(&r) {
                                            t.mutate_custom(y, cx);
                                        }
                                    });
                                }
                            })
                            .child("✕"),
                    ),
            );
        }
        row = row.child({
            let w = weak.clone();
            let p = path.clone();
            div()
                .id(gpui_kit::ElementId::from(format!("side-add-{sec}-{side}")))
                .cursor_pointer()
                .text_xs()
                .px(rems(0.375))
                .py(rems(0.125))
                .rounded_md()
                .text_color(colors.muted_foreground)
                .hover(|s| s.text_color(colors.foreground))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if let Some(this) = w.upgrade() {
                        this.update(cx, |t, cx| {
                            t.layout_list_target = Some(p.clone());
                            t.status = "在下方输入键 id 按 Enter 追加到该列".into();
                            cx.notify();
                        });
                    }
                })
                .child("＋ 添加")
        });
        row
    }

    /// 动作预设（keyboard.actions）：预设 chips + 新建/删除 + 字段编辑。
    pub(super) fn render_actions_block(
        &mut self,
        colors: &ThemeColor,
        root: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let names: Vec<String> = root
            .pointer("/keyboard/actions")
            .and_then(Value::as_object)
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default();
        let sel = self
            .actions_sel
            .clone()
            .filter(|s| names.contains(s))
            .or_else(|| names.first().cloned());
        let weak = cx.entity().downgrade();
        let mut bar = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(rems(0.25))
            // 基线 0.5rem（与 fields/行卡片/添加行同一条线）
            .px(rems(0.5))
            .pt(rems(0.5))
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(format!("动作预设（{}）", names.len())),
            );
        for n in &names {
            let w = weak.clone();
            let nn = n.clone();
            let active = sel.as_deref() == Some(n.as_str());
            bar = bar.child(
                div()
                    .id(gpui_kit::ElementId::from(format!("act-{n}")))
                    .cursor_pointer()
                    .text_xs()
                    .px(rems(0.5))
                    .py(rems(0.125))
                    .rounded_md()
                    .bg(if active {
                        colors.sidebar_accent.opacity(0.7)
                    } else {
                        colors.sidebar.opacity(0.4)
                    })
                    .text_color(if active {
                        colors.foreground
                    } else {
                        colors.muted_foreground
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(this) = w.upgrade() {
                            this.update(cx, |t, cx| {
                                t.actions_sel = Some(nn.clone());
                                cx.notify();
                            });
                        }
                    })
                    .child(n.clone()),
            );
        }
        // 新建
        bar = bar.child({
            let w = weak.clone();
            let names2 = names.clone();
            div()
                .id("act-add")
                .cursor_pointer()
                .text_xs()
                .px(rems(0.5))
                .py(rems(0.125))
                .rounded_md()
                .text_color(colors.muted_foreground)
                .hover(|s| s.text_color(colors.foreground))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if let Some(this) = w.upgrade() {
                        this.update(cx, |t, cx| {
                            let id = Self::unique_scheme_id(&names2, "preset");
                            t.commit_pointer(
                                &format!("/keyboard/actions/{id}"),
                                Some(Value::Object(Default::default())),
                                cx,
                            );
                            t.actions_sel = Some(id);
                            cx.notify();
                        });
                    }
                })
                .child("+ 新建")
        });
        if let Some(name) = &sel {
            let w = weak.clone();
            let nn = name.clone();
            bar = bar.child(
                div()
                    .id("act-del")
                    .cursor_pointer()
                    .text_xs()
                    .px(rems(0.5))
                    .py(rems(0.125))
                    .rounded_md()
                    .text_color(colors.muted_foreground)
                    .hover(|s| s.text_color(colors.foreground))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(this) = w.upgrade() {
                            this.update(cx, |t, cx| {
                                t.commit_pointer(&format!("/keyboard/actions/{nn}"), None, cx);
                                t.actions_sel = None;
                                cx.notify();
                            });
                        }
                    })
                    .child("删除预设"),
            );
        }

        let mut block = div()
            .flex()
            .flex_col()
            .gap(rems(0.25))
            .px(rems(0.5))
            .py(rems(0.5))
            .border_t_1()
            .border_color(colors.sidebar_border)
            .child(bar);
        if let Some(name) = &sel {
            let b = format!("/keyboard/actions/{name}");
            block = block
                .child(self.form_pointer_row(
                    &format!("{b}/label"),
                    "显示标签",
                    "字符串或数组（多行）",
                    FieldType::Text,
                    root,
                    colors,
                    false,
                    window,
                    cx,
                ))
                .child(self.form_pointer_row_opts(
                    &format!("{b}/action"),
                    "动作",
                    "GestureAction 全集；缺省 commit",
                    FieldType::Select,
                    Some(GESTURE_ACTIONS.iter().map(|s| s.to_string()).collect()),
                    root,
                    colors,
                    false,
                    window,
                    cx,
                ))
                .child(self.form_pointer_row(
                    &format!("{b}/value"),
                    "动作值",
                    "command 命令名 / commit 文本 / select_candidate 序号",
                    FieldType::Text,
                    root,
                    colors,
                    false,
                    window,
                    cx,
                ))
                .child(self.form_pointer_row(
                    &format!("{b}/icon"),
                    "图标",
                    "@ 前缀内置图标 token",
                    FieldType::Text,
                    root,
                    colors,
                    false,
                    window,
                    cx,
                ))
                .child(self.form_pointer_row_opts(
                    &format!("{b}/display"),
                    "绘制位置",
                    "key=键面 / bubble=气泡 / both=都画",
                    FieldType::Select,
                    Some(vec!["key".into(), "bubble".into(), "both".into()]),
                    root,
                    colors,
                    false,
                    window,
                    cx,
                ))
                .child(self.form_pointer_row(
                    &format!("{b}/bubble"),
                    "气泡开关",
                    "false = 不弹气泡直接执行",
                    FieldType::Boolean,
                    root,
                    colors,
                    false,
                    window,
                    cx,
                ))
                .child(self.form_pointer_row_opts(
                    &format!("{b}/composition"),
                    "组合语义",
                    "literal = 字面提交",
                    FieldType::Select,
                    Some(vec!["literal".into()]),
                    root,
                    colors,
                    false,
                    window,
                    cx,
                ));
        } else {
            block = block.child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child("（无动作预设；+ 新建后用 {use: 预设名} 在手势槽引用）"),
            );
        }
        block
    }
}
