//! 布局与手势分区：行/chip 编辑（数组行/对象行/合并键组）+ 按键检查器（七手势槽）。

use super::*;

impl Workspace {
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
        if self
            .layout_section
            .as_ref()
            .is_some_and(|s| self.sections.contains(s))
        {
            return self.layout_section.clone();
        }
        if self.sections.contains(&self.stage_section) {
            return Some(self.stage_section.clone());
        }
        None
    }

    /// 选中 chip 的 id。
    pub(super) fn layout_sel_key(&self, root: &Value) -> Option<String> {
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
    pub(super) fn layout_chip_add(&mut self, kid: &str, cx: &mut Context<Self>) {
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
                            t.layout_slot_open = Some(slot_open.clone());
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
            let header_row = div()
                .flex()
                .flex_row()
                .items_center()
                .child(header)
                .child(clear);

            let mut body = div().flex().flex_col().gap(rems(0.125)).pl(rems(0.5));
            if open {
                for (field, label) in [
                    ("action", "动作"),
                    ("value", "值"),
                    ("label", "标签"),
                    ("icon", "图标（@前缀）"),
                ] {
                    body = body.child(self.form_pointer_row(
                        &format!("{sp}/{field}"),
                        label,
                        "",
                        FieldType::Text,
                        root,
                        colors,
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
            window,
            cx,
        );

        div()
            .flex()
            .flex_col()
            .gap(rems(0.25))
            .p(rems(0.75))
            .border_t_1()
            .border_color(colors.sidebar_border)
            .child(header)
            .child(width)
            .child(slots)
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child("long_press values 列表等复杂形态在 YAML 视图编辑"),
            )
    }

    pub(super) fn render_inspector_layout(
        &mut self,
        colors: &ThemeColor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let root = self.cfg_value();
        let sections = self.sections.clone();
        let sec = self.layout_sec();

        // 段 chips
        let weak = cx.entity().downgrade();
        let mut chips = div().flex().flex_row().flex_wrap().gap(rems(0.25));
        for name in &sections {
            let w = weak.clone();
            let n = name.clone();
            let active = sec.as_deref() == Some(name.as_str());
            chips = chips.child(
                div()
                    .id(gpui_kit::ElementId::from(format!("lay-sec-{name}")))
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
                                t.layout_section = Some(n.clone());
                                t.layout_sel = None;
                                cx.notify();
                            });
                        }
                    })
                    .child(name.clone()),
            );
        }
        let head = div()
            .flex()
            .flex_col()
            .gap(rems(0.25))
            .p(rems(0.75))
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child("键盘段"),
            )
            .child(chips);

        let body = match sec {
            None => div()
                .p(rems(0.75))
                .text_xs()
                .text_color(colors.muted_foreground)
                .child("配置里没有带 keys 的键盘段"),
            Some(sec) => {
                let mut col = div().flex().flex_col();
                // 段级 layout
                col = col.child(self.form_pointer_row(
                    &format!("/keyboard/{sec}/layout/columns"),
                    "参考列数",
                    "uniform 行宽 = 键数/列数；≤0 忽略",
                    FieldType::Number,
                    &root,
                    colors,
                    window,
                    cx,
                ));
                col = col.child(self.form_pointer_row_opts(
                    &format!("/keyboard/{sec}/layout/row_align"),
                    "行对齐",
                    "uniform=按列宽 / stretch=铺满",
                    FieldType::Select,
                    Some(vec!["uniform".into(), "stretch".into()]),
                    &root,
                    colors,
                    window,
                    cx,
                ));
                // 行列表
                let rows_val = ops::get_by_pointer(&root, &format!("/keyboard/{sec}/layout/rows"));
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
                            .child("（未配置行——用基座布局；添加行后按索引覆盖，缺行回退基座）"),
                    );
                }
                for (ri, row) in rows.iter().enumerate() {
                    col =
                        col.child(self.render_layout_row(colors, &sec, ri, row, &root, window, cx));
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
                                    t.commit_rows(&sec, |rows| rows.push(Value::Array(vec![])), cx);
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
                                .child("Enter 插入选中位置"),
                        ),
                );
                col = col.child(self.layout_inspector(colors, &root, &sec, window, cx));
                col
            }
        };

        div().flex_1().flex().flex_col().child(
            div()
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
                                        if let Some(map) = row.as_object_mut() {
                                            match &v {
                                                Some(x) => map.insert(
                                                    "align".into(),
                                                    Value::String(x.to_string()),
                                                ),
                                                None => map.remove("align"),
                                            };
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

        // chips
        let elems = Self::row_elems(row);
        let mut chip_row = div().flex().flex_row().flex_wrap().gap(rems(0.25));
        for (ei, elem) in elems.iter().enumerate() {
            let id = Self::chip_id(elem);
            let selected = self.layout_sel == Some((ri, ei));
            let w_mv = weak.clone();
            let sec_r = sec.to_string();
            let mut chip = div()
                .id(gpui_kit::ElementId::from(format!("lay-chip-{ri}-{ei}")))
                .cursor_pointer()
                .text_xs()
                .px(rems(0.5))
                .py(rems(0.125))
                .rounded_md()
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
            chip = chip.on_mouse_down(MouseButton::Left, {
                let w = w_mv.clone();
                move |_, _, cx| {
                    if let Some(this) = w.upgrade() {
                        this.update(cx, |t, cx| {
                            t.layout_sel = Some((ri, ei));
                            cx.notify();
                        });
                    }
                }
            });
            // ◀ ▶ ✕
            for (op, dir) in [("◀", -1isize), ("▶", 1), ("✕", 0)] {
                let w = weak.clone();
                let sec_o = sec_r.clone();
                chip = chip.child(
                    div()
                        .id(gpui_kit::ElementId::from(format!(
                            "lay-chipop-{ri}-{ei}-{op}"
                        )))
                        .cursor_pointer()
                        .text_xs()
                        .px(rems(0.25))
                        .text_color(colors.muted_foreground)
                        .hover(|s| s.text_color(colors.foreground))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            if let Some(this) = w.upgrade() {
                                this.update(cx, |t, cx| {
                                    let sec = sec_o.clone();
                                    t.commit_rows(
                                        &sec,
                                        |rows| {
                                            if let Some(items) =
                                                rows.get_mut(ri).and_then(Self::row_keys_mut)
                                            {
                                                match dir {
                                                    -1 if ei > 0 => items.swap(ei - 1, ei),
                                                    1 if ei + 1 < items.len() => {
                                                        items.swap(ei, ei + 1)
                                                    }
                                                    _ if dir == 0 => {
                                                        items.remove(
                                                            ei.min(items.len().saturating_sub(1)),
                                                        );
                                                    }
                                                    _ => {}
                                                }
                                            }
                                        },
                                        cx,
                                    );
                                    t.layout_sel = None;
                                });
                            }
                        })
                        .child(op),
                );
            }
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

        // 行宽（对象行才展示）
        let width_row = if is_object {
            Some(self.form_pointer_row(
                &format!("/keyboard/{sec}/layout/rows/{ri}/width"),
                "行宽",
                "0..1；缺省/含功能键 = 铺满",
                FieldType::Number,
                root,
                colors,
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
            .child(chip_row);
        if let Some(wr) = width_row {
            card = card.child(wr);
        }
        card
    }
}
