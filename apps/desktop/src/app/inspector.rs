//! 检查器：六页签（常规/配色/外观/布局手势/校验/YAML）+ 表单引擎接线 + 布局编辑器。

use super::*;

impl Workspace {
    pub(super) fn render_inspector(
        &mut self,
        colors: &ThemeColor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let weak = cx.entity().downgrade();
        // 页签：单行下划线风格（设计工具属性面板）
        let mut tabs = div()
            .flex()
            .flex_row()
            .items_center()
            .h_full()
            .gap(rems(0.25));
        for (i, tab) in InspectorTab::ALL.iter().enumerate() {
            let weak = weak.clone();
            let label = tab.label().to_string();
            let active = *tab == self.inspector_tab;
            tabs = tabs.child(
                div()
                    .id(gpui_kit::ElementId::from(format!("insp-tab-{i}")))
                    .relative()
                    .h_full()
                    .flex()
                    .items_center()
                    .px(rems(0.375))
                    .cursor_pointer()
                    .text_xs()
                    .font_medium()
                    .text_color(if active {
                        colors.foreground
                    } else {
                        colors.muted_foreground
                    })
                    .border_b_2()
                    .border_color(if active {
                        colors.primary
                    } else {
                        colors.background.opacity(0.)
                    })
                    .hover(|s| s.text_color(colors.foreground))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(this) = weak.upgrade() {
                            this.update(cx, |this, cx| {
                                this.inspector_tab = InspectorTab::ALL[i];
                                cx.notify();
                            });
                        }
                    })
                    .child(label),
            );
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.background)
            .border_l_1()
            .border_color(colors.border)
            .child(
                div()
                    .h(px(36.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(rems(0.75))
                    .border_b_1()
                    .border_color(colors.border)
                    .child(tabs),
            )
            .child(match self.inspector_tab {
                InspectorTab::Preview => self.render_preview_controls(colors, window, cx),
                InspectorTab::General => self.render_inspector_general(colors, window, cx),
                InspectorTab::Theme => self.render_inspector_theme(colors, window, cx),
                InspectorTab::Appearance => self.render_inspector_appearance(colors, window, cx),
                InspectorTab::Layout => self.render_inspector_layout(colors, window, cx),
                InspectorTab::Validate => self.render_inspector_validate(colors, cx),
                InspectorTab::Yaml => self.render_inspector_yaml(colors, window, cx),
            })
    }

    pub(super) fn render_inspector_general(
        &mut self,
        colors: &ThemeColor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let root = self.cfg_value();
        let row = |label: SharedString, value: String| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(rems(0.5))
                .py(px(4.))
                .child(
                    div()
                        .flex_shrink_0()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(label),
                )
                .child(
                    div()
                        .text_xs()
                        .font_medium()
                        .text_color(colors.foreground)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(value),
                )
        };
        let dir = self
            .project
            .dir
            .as_ref()
            .map(|d| d.display().to_string())
            .unwrap_or_else(|| "（未命名）".into());
        let target = if self.target == "latest" {
            "最新".into()
        } else {
            self.target.clone()
        };
        let validation = match &self.validation {
            Some(v) if v.errors == 0 && v.warnings == 0 => "通过".into(),
            Some(v) => format!("{} 错误 / {} 警告", v.errors, v.warnings),
            None => "（无配置）".into(),
        };
        let info_card = div()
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
                    .child("工程信息"),
            )
            .child(
                div()
                    .px(rems(0.75))
                    .pb(rems(0.5))
                    .flex()
                    .flex_col()
                    .child(row("工程".into(), self.project.name()))
                    .child(row("目录".into(), dir))
                    .child(row("目标版本".into(), target))
                    .child(row(
                        "模板来源".into(),
                        self.project
                            .meta
                            .template
                            .clone()
                            .unwrap_or_else(|| "—".into()),
                    ))
                    .child(row(
                        "保存状态".into(),
                        if self.project.dir.is_none() {
                            "未命名".into()
                        } else if self.project.dirty {
                            "未保存".into()
                        } else {
                            "已保存".into()
                        },
                    ))
                    .child(row("校验".into(), validation))
                    .child(match &self.stage_selected {
                        Some((id, ptr)) => row(
                            "已选键".into(),
                            format!(
                                "{id}{}",
                                ptr.as_ref().map(|p| format!(" · {p}")).unwrap_or_default()
                            ),
                        ),
                        None => div(),
                    }),
            );
        div().size_full().flex().flex_col().child(
            div().flex_1().overflow_y_scrollbar().child(
                div()
                    .flex()
                    .flex_col()
                    .child(info_card)
                    .child(self.render_form_sections(
                        colors,
                        &["metadata", "style", "advanced"],
                        None,
                        &root,
                        window,
                        cx,
                    )),
            ),
        )
    }

    // ══════════════════════════════════════════════════════════════════
    // 表单引擎（4.3）：descriptor 渲染 + pointer 读写 + 版本徽标
    // ══════════════════════════════════════════════════════════════════

    pub(super) fn render_inspector_yaml(
        &mut self,
        colors: &ThemeColor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        // 格式化消费（on_mouse_down 无 Window）
        if self.yaml_format_pending {
            self.yaml_format_pending = false;
            match self.normalized_yaml() {
                Ok(y) => {
                    self.yaml_editor
                        .update(cx, |e, cx| e.set_value(y.clone(), window, cx));
                    self.commit_yaml(y, cx);
                    self.status = "已格式化（不保留注释）".into();
                }
                Err(e) => self.status = format!("格式化失败：{e}").into(),
            }
        }
        // 非聚焦时跟随 custom_text（表单/撤销/布局改动同步进编辑器）
        let cur = self.yaml_editor.read(cx).value().to_string();
        if cur != self.project.custom_text {
            let fh = self.yaml_editor.focus_handle(cx);
            if !fh.is_focused(window) {
                self.yaml_editor.update(cx, |e, cx| {
                    e.set_value(self.project.custom_text.clone(), window, cx)
                });
            }
        }

        let issues = self
            .validation
            .as_ref()
            .map(|v| (v.errors, v.warnings))
            .unwrap_or((0, 0));
        let weak = cx.entity().downgrade();

        let toolbar = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(rems(0.5))
            .px(rems(0.75))
            .py(rems(0.375))
            .border_b_1()
            .border_color(colors.sidebar_border)
            .child({
                let w = weak.clone();
                div()
                    .id("yaml-format")
                    .cursor_pointer()
                    .text_xs()
                    .px(rems(0.5))
                    .py(rems(0.125))
                    .rounded_md()
                    .bg(colors.sidebar_accent.opacity(0.5))
                    .hover(|s| s.bg(colors.sidebar_accent.opacity(0.8)))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(this) = w.upgrade() {
                            this.update(cx, |t, cx| {
                                t.yaml_format_pending = true;
                                cx.notify();
                            });
                        }
                    })
                    .child("格式化")
            })
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(format!("{} 错 / {} 警", issues.0, issues.1)),
            )
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child("与表单双向同步"),
            );

        div().flex_1().flex().flex_col().child(toolbar).child(
            div()
                .flex_1()
                .overflow_hidden()
                .child(Editor::new(&self.yaml_editor).h(gpui_kit::DefiniteLength::Fraction(1.0))),
        )
    }

    // ―― 校验页签（4.3）：错误/警告/版本兼容分组 + 点击定位 ――

    pub(super) fn render_inspector_validate(
        &mut self,
        colors: &ThemeColor,
        cx: &mut Context<Self>,
    ) -> Div {
        let root = self.cfg_value();
        let catalog = Catalog::builtin();
        let target = if self.target == "latest" {
            catalog
                .latest_version()
                .map(|v| v.version.clone())
                .unwrap_or_else(|| "latest".into())
        } else {
            self.target.clone()
        };
        let report = compat::compat_report(&root, &catalog, &target);
        let summary = self.validation.clone();

        let weak = cx.entity().downgrade();
        let issue_row = |label: String,
                         path: String,
                         weak: &gpui_kit::WeakEntity<Workspace>,
                         colors: &ThemeColor| {
            let w = weak.clone();
            div()
                .id(gpui_kit::ElementId::from(format!("val-{path}-{label}")))
                .flex()
                .flex_col()
                .gap(rems(0.125))
                .px(rems(0.25))
                .py(rems(0.25))
                .rounded_sm()
                .cursor_pointer()
                .hover(|s| s.bg(colors.sidebar_accent.opacity(0.3)))
                .child(div().text_xs().child(label))
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.primary)
                        .child(path.clone()),
                )
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if let Some(this) = w.upgrade() {
                        this.update(cx, |t, cx| t.jump_to_path(&path, cx));
                    }
                })
        };

        let mut col = div().flex().flex_col().gap(rems(0.5)).p(rems(0.75));

        // ―― 错误/警告 ――
        let head = |title: String, n: usize, colors: &ThemeColor| {
            div()
                .text_xs()
                .text_color(colors.muted_foreground)
                .child(format!("{title}（{n}）"))
        };
        col = col.child(head(
            "错误".into(),
            summary.as_ref().map(|v| v.errors).unwrap_or(0),
            colors,
        ));
        match summary.as_ref() {
            Some(v) if v.issues.is_empty() => {
                col = col.child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child("通过"),
                )
            }
            Some(v) => {
                for issue in &v.issues {
                    let label = format!(
                        "{}{}",
                        issue.message,
                        if issue.severity.is_empty() {
                            String::new()
                        } else {
                            format!(" · {}", issue.severity)
                        }
                    );
                    col = col.child(issue_row(label, issue.path.clone(), &weak, colors));
                }
            }
            None => {
                col = col.child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child("（无配置）"),
                )
            }
        }
        if let Some(v) = summary.as_ref().filter(|v| !v.notes.is_empty()) {
            col = col.child(head("警告".into(), v.warnings, colors));
            for note in &v.notes {
                col = col.child(
                    div()
                        .px(rems(0.25))
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(note.clone()),
                );
            }
        }

        // ―― 版本兼容分组 ――
        col = col.child(head(
            format!("版本兼容（Xime {target}）"),
            report.unsupported.len(),
            colors,
        ));
        if let (Some(entry), Some(from)) = (&report.resolved_entry, &report.approximated_from) {
            col = col.child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(format!("目录未精确命中——近似自 {entry}（{from}）")),
            );
        }
        if report.unsupported.is_empty() {
            col = col.child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child("无不支持字段"),
            );
        }
        for u in &report.unsupported {
            col = col.child(issue_row(
                format!("{} · 需 ≥ {}", u.feature_id, u.introduced_in),
                u.path.clone(),
                &weak,
                colors,
            ));
        }

        // app_version 建议
        if !report.app_version.satisfied {
            col = col.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(rems(0.25))
                    .p(rems(0.5))
                    .rounded_md()
                    .border_1()
                    .border_color(colors.sidebar_border)
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(format!(
                                "metadata.app_version：当前 {} → 建议 {}",
                                report.app_version.current.as_deref().unwrap_or("（未写）"),
                                report.app_version.suggested,
                            )),
                    )
                    .child({
                        let w = weak.clone();
                        let sug = report.app_version.suggested.clone();
                        div()
                            .id("val-appver-apply")
                            .cursor_pointer()
                            .self_start()
                            .text_xs()
                            .px(rems(0.5))
                            .py(rems(0.125))
                            .rounded_md()
                            .bg(colors.sidebar_accent.opacity(0.6))
                            .hover(|s| s.bg(colors.sidebar_accent.opacity(0.9)))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                if let Some(this) = w.upgrade() {
                                    this.update(cx, |t, cx| {
                                        t.form_types.insert(
                                            "/metadata/app_version".into(),
                                            FieldType::Text,
                                        );
                                        t.commit_form_field(
                                            "/metadata/app_version",
                                            sug.clone(),
                                            cx,
                                        );
                                        t.status = "已应用 app_version 建议".into();
                                    });
                                }
                            })
                            .child("应用建议")
                    }),
            );
        }

        // 按目标版本清理
        if !report.unsupported.is_empty() {
            col = col.child({
                let w = weak.clone();
                div()
                    .id("val-prune")
                    .cursor_pointer()
                    .self_start()
                    .text_xs()
                    .px(rems(0.5))
                    .py(rems(0.125))
                    .rounded_md()
                    .bg(colors.sidebar_accent.opacity(0.5))
                    .hover(|s| s.bg(colors.sidebar_accent.opacity(0.85)))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(this) = w.upgrade() {
                            this.update(cx, |t, cx| {
                                let root = t.cfg_value();
                                let (pruned, removed) =
                                    compat::prune_for_target(&root, &Catalog::builtin(), &t.target);
                                match parser::value_to_yaml(&pruned) {
                                    Ok(y) => {
                                        let n = removed.len();
                                        t.mutate_custom(y, cx);
                                        t.status = format!("已清理 {n} 个不支持字段").into();
                                    }
                                    Err(e) => t.status = format!("清理失败：{e}").into(),
                                }
                            });
                        }
                    })
                    .child("按目标版本清理不支持字段")
            });
        }

        div()
            .flex_1()
            .flex()
            .flex_col()
            .child(div().flex().flex_col().overflow_y_scrollbar().child(col))
    }

    pub(super) fn render_inspector_theme(
        &mut self,
        colors: &ThemeColor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let root = self.cfg_value();
        let options = self.scheme_options.clone();
        let sel: Option<String> = self
            .scheme_edit
            .as_ref()
            .filter(|s| options.contains(s))
            .or(options.first())
            .cloned();

        // 主题页签方案下拉同步
        if self.theme_scheme_items != options {
            self.theme_scheme_items = options.clone();
            self.theme_scheme_select
                .update(cx, |s, cx| s.set_items(options.clone(), window, cx));
        }
        let sel_idx = sel
            .as_ref()
            .and_then(|s| options.iter().position(|o| o == s));
        let cur_idx = self
            .theme_scheme_select
            .read(cx)
            .selected_index(cx)
            .map(|p| p.row);
        if cur_idx != sel_idx {
            self.theme_scheme_select.update(cx, |s, cx| {
                s.set_selected_index(sel_idx.map(IndexPath::new), window, cx)
            });
        }

        let weak = cx.entity().downgrade();
        let act_btn = |id: &'static str, icon: Lucide, tip: &'static str, act: &'static str| {
            let w = weak.clone();
            Button::new(id)
                .ghost()
                .small()
                .icon(lucide(icon, 15., colors.muted_foreground))
                .tooltip(tip)
                .on_click(move |_, _, cx| {
                    if let Some(this) = w.upgrade() {
                        this.update(cx, |t, cx| t.scheme_action(act, cx));
                    }
                })
        };
        let bar = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(rems(0.75))
            .pt(rems(0.625))
            .pb(rems(0.5))
            .border_b_1()
            .border_color(colors.border)
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(colors.foreground.opacity(0.78))
                    .child("配色方案"),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(2.))
                    .child(
                        div().flex_1().min_w_0().child(
                            Select::new(&self.theme_scheme_select)
                                .id("theme-scheme")
                                .small()
                                .w_full(),
                        ),
                    )
                    .child(act_btn("sch-copy", Lucide::Copy, "复制方案", "复制"))
                    .child(act_btn("sch-del", Lucide::Trash, "删除方案", "删除"))
                    .child(act_btn("sch-new", Lucide::Plus, "新建方案", "+ 新建")),
            );

        let scheme_form = match &sel {
            Some(id) => {
                let mut col = div().flex().flex_col();
                col = col.child(self.render_form_sections(
                    colors,
                    &["color_scheme"],
                    Some(id),
                    &root,
                    window,
                    cx,
                ));
                for (bg, label) in [
                    ("keyboard_background", "键盘背景（keyboard_background）"),
                    ("key_background", "按键背景结构（key_background）"),
                    (
                        "candidate_bar_background",
                        "候选栏背景（candidate_bar_background）",
                    ),
                ] {
                    col = col.child(self.render_bg_block(
                        colors,
                        &format!("/color_schemes/{id}/{bg}"),
                        label,
                        &root,
                        window,
                        cx,
                    ));
                }
                col
            }
            None => div()
                .p(rems(0.75))
                .text_xs()
                .text_color(colors.muted_foreground)
                .child("选中或新建方案后编辑颜色"),
        };

        div().size_full().flex().flex_col().child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .overflow_y_scrollbar()
                .child(bar)
                .child(scheme_form),
        )
    }

    /// 方案管理动作：复制 / 删除 / 新建。
    pub(super) fn scheme_action(&mut self, label: &str, cx: &mut Context<Self>) {
        let root = self.cfg_value();
        let schemes = root.get("color_schemes").and_then(Value::as_object);
        let options: Vec<String> = schemes
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default();
        let sel: Option<String> = self
            .scheme_edit
            .as_ref()
            .filter(|s| options.contains(s))
            .or(options.first())
            .cloned();
        match label {
            "+ 新建" => {
                let id = Self::unique_scheme_id(&options, "scheme");
                self.commit_pointer(
                    &format!("/color_schemes/{id}"),
                    Some(Value::Object(Default::default())),
                    cx,
                );
                self.scheme_edit = Some(id);
                self.status = "已新建配色方案".into();
            }
            "复制" => {
                if let (Some(id), Some(map)) = (&sel, schemes) {
                    if let Some(v) = map.get(id) {
                        let new_id = Self::unique_scheme_id(&options, id);
                        self.commit_pointer(
                            &format!("/color_schemes/{new_id}"),
                            Some(v.clone()),
                            cx,
                        );
                        self.status = format!("已复制方案 {id} → {new_id}").into();
                        self.scheme_edit = Some(new_id);
                    }
                }
            }
            "删除" => {
                if let Some(id) = &sel {
                    self.commit_pointer(&format!("/color_schemes/{id}"), None, cx);
                    self.scheme_edit = None;
                    self.status = format!("已删除方案 {id}").into();
                }
            }
            _ => {}
        }
        cx.notify();
    }

    // ―― 外观分区（4.3）：colors / key / shadow / fonts / background ――

    pub(super) fn render_inspector_appearance(
        &mut self,
        colors: &ThemeColor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let root = self.cfg_value();
        let desc = self.render_form_sections(
            colors,
            &[
                "keyboard_colors",
                "keyboard_key",
                "keyboard_background",
                "keyboard_shadow",
                "keyboard_fonts",
            ],
            None,
            &root,
            window,
            cx,
        );
        div()
            .flex_1()
            .flex()
            .flex_col()
            .child(div().flex().flex_col().overflow_y_scrollbar().child(desc))
    }

    // ══════════════════════════════════════════════════════════════════
    // 布局与手势分区（4.3）：段选择 / 行编辑 / 键 chips / 按键检查器
    // ══════════════════════════════════════════════════════════════════

    /// BackgroundConfig 块（方案 `keyboard_background` / `key_background` /
    /// `candidate_bar_background`）：type 三选一 + 条件字段。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_bg_block(
        &mut self,
        colors: &ThemeColor,
        base: &str,
        title: &str,
        root: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let bg_type = ops::get_by_pointer(root, &format!("{base}/type"))
            .and_then(Value::as_str)
            .unwrap_or("solid")
            .to_string();
        let weak = cx.entity().downgrade();
        let type_path = format!("{base}/type");
        let mut type_row = div().flex().flex_row().gap(rems(0.25));
        for t in ["solid", "gradient", "image"] {
            let w = weak.clone();
            let active = bg_type == t;
            let tstr = t.to_string();
            let tp = type_path.clone();
            type_row = type_row.child(
                div()
                    .id(gpui_kit::ElementId::from(format!("bgtype-{base}-{t}")))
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
                                t.form_types.insert(tp.clone(), FieldType::Text);
                                t.commit_form_field(&tp, tstr.clone(), cx);
                            });
                        }
                    })
                    .child(t),
            );
        }

        let mut content = div().flex().flex_col().gap(rems(0.125));
        match bg_type.as_str() {
            "gradient" => {
                content = content
                    .child(self.form_pointer_row(
                        &format!("{base}/colors"),
                        "渐变色标（浅色）",
                        "≥2 个 hex（逗号分隔）才生效",
                        FieldType::StringList,
                        root,
                        colors,
                        window,
                        cx,
                    ))
                    .child(self.form_pointer_row(
                        &format!("{base}/colors_dark"),
                        "渐变色标（深色）",
                        "缺省用浅色 colors",
                        FieldType::StringList,
                        root,
                        colors,
                        window,
                        cx,
                    ))
                    .child(self.form_pointer_row(
                        &format!("{base}/angle"),
                        "渐变角度（度）",
                        "0=左→右，90=下→上",
                        FieldType::Number,
                        root,
                        colors,
                        window,
                        cx,
                    ));
            }
            "image" => {
                content = content
                    .child(self.form_pointer_row(
                        &format!("{base}/src"),
                        "图片（浅色）",
                        "相对 rime/ 或 / 开头相对数据根",
                        FieldType::Text,
                        root,
                        colors,
                        window,
                        cx,
                    ))
                    .child(self.form_pointer_row(
                        &format!("{base}/src_dark"),
                        "图片（深色）",
                        "缺省用浅色 src",
                        FieldType::Text,
                        root,
                        colors,
                        window,
                        cx,
                    ))
                    .child(self.form_pointer_row_opts(
                        &format!("{base}/fit"),
                        "图片适配",
                        "cover=裁切铺满 / contain=完整显示 ...",
                        FieldType::Select,
                        Some(vec![
                            "cover".into(),
                            "contain".into(),
                            "fill".into(),
                            "fit_width".into(),
                            "fit_height".into(),
                            "none".into(),
                        ]),
                        root,
                        colors,
                        window,
                        cx,
                    ))
                    .child(self.form_pointer_row(
                        &format!("{base}/overlay_alpha"),
                        "图片遮罩透明度（浅色）",
                        "0..1 黑色遮罩",
                        FieldType::Number,
                        root,
                        colors,
                        window,
                        cx,
                    ))
                    .child(self.form_pointer_row(
                        &format!("{base}/overlay_alpha_dark"),
                        "图片遮罩透明度（深色）",
                        "缺省用浅色 overlay_alpha",
                        FieldType::Number,
                        root,
                        colors,
                        window,
                        cx,
                    ));
            }
            _ => {
                content = content
                    .child(self.form_pointer_row(
                        &format!("{base}/color"),
                        "纯色（浅色）",
                        "0xRRGGBB / 0xAARRGGBB（忽略 alpha）",
                        FieldType::Color,
                        root,
                        colors,
                        window,
                        cx,
                    ))
                    .child(self.form_pointer_row(
                        &format!("{base}/color_dark"),
                        "纯色（深色）",
                        "缺省用浅色 color",
                        FieldType::Color,
                        root,
                        colors,
                        window,
                        cx,
                    ));
            }
        }

        div()
            .flex()
            .flex_col()
            .gap(rems(0.125))
            .p(rems(0.75))
            .border_t_1()
            .border_color(colors.sidebar_border)
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(title.to_string()),
            )
            .child(type_row)
            .child(content)
    }

    /// 独立 pointer 字段行（非 descriptor 来源：background 等自定义块）。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn form_pointer_row(
        &mut self,
        path: &str,
        label: &str,
        desc: &str,
        ft: FieldType,
        root: &Value,
        colors: &ThemeColor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        self.form_pointer_row_opts(path, label, desc, ft, None, root, colors, window, cx)
    }

    /// 同上 + Select 选项（choice 渲染）。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn form_pointer_row_opts(
        &mut self,
        path: &str,
        label: &str,
        desc: &str,
        ft: FieldType,
        options: Option<Vec<String>>,
        root: &Value,
        colors: &ThemeColor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let d = FieldDescriptor {
            path: path.to_string(),
            label: label.to_string(),
            section: "custom".to_string(),
            field_type: ft,
            description: desc.to_string(),
            default: String::new(),
            options,
            validation: None,
        };
        self.form_row(&d, path, colors, root, window, cx)
    }
}
