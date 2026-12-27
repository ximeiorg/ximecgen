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
        // 页签：图标行（canonical lucide）+ 激活下划线（设计工具属性面板）。
        // 注意头部行必须 flex_shrink_0——否则内容 100% 高会把 36px 头部压扁。
        let mut tabs = div().flex().flex_row().items_center().h_full().gap(px(2.));
        for (i, tab) in InspectorTab::ALL.iter().enumerate() {
            let weak = weak.clone();
            let active = *tab == self.inspector_tab;
            // ghost Button：免费 tooltip（七个裸图标不猜不出来）
            let (icon, tip) = match tab {
                InspectorTab::Preview => (Lucide::Eye, "预览"),
                InspectorTab::General => (Lucide::SlidersHorizontal, "常规"),
                InspectorTab::Theme => (Lucide::Palette, "配色方案"),
                InspectorTab::Appearance => (Lucide::Paintbrush, "外观"),
                InspectorTab::Layout => (Lucide::LayoutGrid, "布局"),
                InspectorTab::Validate => (Lucide::ShieldCheck, "校验"),
            };
            tabs = tabs.child(
                Button::new(gpui_kit::ElementId::from(format!("insp-tab-{i}")))
                    .ghost()
                    .small()
                    .icon(lucide(
                        icon,
                        15.,
                        if active {
                            colors.foreground
                        } else {
                            colors.muted_foreground
                        },
                    ))
                    .tooltip(tip)
                    .on_click(move |_, _, cx| {
                        if let Some(this) = weak.upgrade() {
                            this.update(cx, |this, cx| {
                                this.inspector_tab = InspectorTab::ALL[i];
                                // 手动切页签退出按键聚焦视图
                                this.key_focus = None;
                                cx.notify();
                            });
                        }
                    })
                    .relative()
                    .h_full()
                    .justify_center()
                    .border_b_2()
                    .border_color(if active {
                        colors.primary
                    } else {
                        colors.background.opacity(0.)
                    }),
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
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .px(rems(0.375))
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
            })
    }

    pub(super) fn render_inspector_general(
        &mut self,
        colors: &ThemeColor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let root = self.cfg_display();
        let row = |label: SharedString, value: String, color: Option<Hsla>| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(rems(0.5))
                .px(rems(0.25))
                .py(px(4.))
                .rounded_sm()
                .hover(|s| s.bg(colors.muted.opacity(0.35)))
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
                        .text_color(color.unwrap_or(colors.foreground))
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
        let (validation, val_color) = match &self.validation {
            Some(v) if v.errors == 0 && v.warnings == 0 => ("通过".to_string(), Some(ok_color())),
            Some(v) => (
                format!("{} 错误 / {} 警告", v.errors, v.warnings),
                Some(if v.errors > 0 {
                    err_color()
                } else {
                    warn_color()
                }),
            ),
            None => ("（无配置）".to_string(), None),
        };
        let (save_label, save_color) = if self.project.dir.is_none() {
            ("未命名".to_string(), None)
        } else if self.project.dirty {
            ("未保存".to_string(), Some(warn_color()))
        } else {
            ("已保存".to_string(), Some(ok_color()))
        };
        let info_card = div()
            .flex()
            .flex_col()
            .border_b_1()
            .border_color(colors.border)
            .child(
                div()
                    .px(rems(0.75))
                    .pt(rems(0.75))
                    .pb(rems(0.375))
                    .child(form_section_title(colors, "工程信息")),
            )
            .child(
                div()
                    .px(rems(0.75))
                    .pb(rems(0.5))
                    .flex()
                    .flex_col()
                    .child(row("工程".into(), self.project.name(), None))
                    .child(row("目录".into(), dir, None))
                    .child(row("目标版本".into(), target, None))
                    .child(row(
                        "模板来源".into(),
                        self.project
                            .meta
                            .template
                            .clone()
                            .unwrap_or_else(|| "—".into()),
                        None,
                    ))
                    .child(row("保存状态".into(), save_label, save_color))
                    .child(row("校验".into(), validation, val_color))
                    .child(match &self.stage_selected {
                        Some((id, ptr)) => row(
                            "已选键".into(),
                            format!(
                                "{id}{}",
                                ptr.as_ref().map(|p| format!(" · {p}")).unwrap_or_default()
                            ),
                            Some(colors.primary),
                        ),
                        None => div(),
                    }),
            );
        div().flex_1().min_h_0().flex().flex_col().child(
            div().flex_1().overflow_y_scrollbar().child(
                div()
                    .flex()
                    .flex_col()
                    .child(info_card)
                    .child(self.render_form_sections(
                        colors,
                        // 高级段（邻键纠错/模糊拼音）+ 样式 PC 生效字段不进
                        // 右栏——YAML/CLI 编辑；descriptor 保留
                        &["metadata", "style"],
                        None,
                        &root,
                        false,
                        true,
                        None,
                        window,
                        cx,
                    )),
            ),
        )
    }

    // ══════════════════════════════════════════════════════════════════
    // 表单引擎（4.3）：descriptor 渲染 + pointer 读写 + 版本徽标
    // ══════════════════════════════════════════════════════════════════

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
                         colors: &ThemeColor,
                         dot: Hsla| {
            let w = weak.clone();
            let src_id = format!("val-src-{path}-{label}");
            div()
                .id(gpui_kit::ElementId::from(format!("val-{path}-{label}")))
                .flex()
                .flex_row()
                .items_start()
                .gap(rems(0.375))
                .px(rems(0.25))
                .py(rems(0.25))
                .rounded_sm()
                .cursor_pointer()
                .hover(|s| s.bg(colors.sidebar_accent.opacity(0.3)))
                .child(
                    div()
                        .mt(px(4.))
                        .size(px(5.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(dot),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap(rems(0.125))
                        .child(div().text_xs().child(label))
                        .child(
                            div()
                                .text_xs()
                                .text_color(colors.primary)
                                .child(path.clone()),
                        ),
                )
                .child({
                    // 源码定位：YAML 画板滚动选中该键
                    let w2 = weak.clone();
                    let p2 = path.clone();
                    div()
                        .id(gpui_kit::ElementId::from(src_id))
                        .flex_shrink_0()
                        .mt(px(2.))
                        .px(rems(0.25))
                        .rounded_sm()
                        .text_color(colors.muted_foreground)
                        .hover(|s| {
                            s.bg(colors.accent.opacity(0.25))
                                .text_color(colors.foreground)
                        })
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            cx.stop_propagation();
                            if let Some(this) = w2.upgrade() {
                                this.update(cx, |t, cx| t.yaml_reveal(&p2, cx));
                            }
                        })
                        .child(lucide(Lucide::FileCode, 12., colors.muted_foreground))
                })
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if let Some(this) = w.upgrade() {
                        this.update(cx, |t, cx| t.jump_to_path(&path, cx));
                    }
                })
        };

        let mut col = div().flex().flex_col().gap(rems(0.5)).p(rems(0.75));

        // ―― 错误/警告 ――
        let head = |title: &str, n: usize, colors: &ThemeColor| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(rems(0.5))
                .child(form_section_title(colors, title))
                .child(
                    div()
                        .rounded_full()
                        .bg(colors.muted)
                        .px(rems(0.375))
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(format!("{n}")),
                )
        };
        col = col.child(head(
            "错误",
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
                    col = col.child(issue_row(
                        label,
                        issue.path.clone(),
                        &weak,
                        colors,
                        err_color(),
                    ));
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
        if let Some(v) = summary.as_ref().filter(|v| v.warnings > 0) {
            col = col.child(head("警告", v.warnings, colors));
            for issue in &v.warn_items {
                col = col.child(issue_row(
                    issue.message.clone(),
                    issue.path.clone(),
                    &weak,
                    colors,
                    warn_color(),
                ));
            }
        }
        if let Some(v) = summary.as_ref().filter(|v| v.hints > 0) {
            col = col.child(head("旧 schema 提示（Q-18/Q-22）", v.hints, colors));
            for issue in &v.hint_items {
                col = col.child(issue_row(
                    issue.message.clone(),
                    issue.path.clone(),
                    &weak,
                    colors,
                    hint_color(),
                ));
            }
        }

        // ―― 版本兼容分组 ――
        col = col.child(head(
            &format!("版本兼容（Xime {target}）"),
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
                colors.primary,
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
        let root = self.cfg_display();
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
        // 只在 sel 变化时同步控件（渲染期 set_selected_index 后 selected_index
        // 未必立刻可读——无守卫会每帧 set+notify 成空闲渲染循环）
        if self.theme_synced.as_deref() != sel.as_deref() {
            self.theme_synced = sel.clone();
            self.theme_scheme_select.update(cx, |s, cx| {
                s.set_selected_index(sel_idx.map(IndexPath::new), window, cx)
            });
            cx.notify();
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
            .border_b_1()
            .border_color(colors.border)
            .child(
                div()
                    .px(rems(0.75))
                    .pt(rems(0.75))
                    .pb(rems(0.5))
                    .flex()
                    .flex_col()
                    .gap(rems(0.5))
                    .child(form_section_title(colors, "配色方案")),
            )
            .child(
                div()
                    .px(rems(0.75))
                    .pb(rems(0.5))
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
                    .child(self.scheme_base_popover(colors, &weak))
                    .child(act_btn("sch-new", Lucide::Plus, "新建方案", "+ 新建"))
                    .child(self.scheme_more_popover(colors, &weak)),
            );

        // 动态配色方案：静态颜色由运行时决定 → 字段只读
        let dynamic = sel
            .as_deref()
            .map(|id| {
                ops::get_by_pointer(&root, &format!("/color_schemes/{id}/dynamic_color"))
                    .and_then(Value::as_bool)
                    .unwrap_or(id == "dynamic")
            })
            .unwrap_or(false);
        let scheme_form = match &sel {
            Some(id) => {
                let mut col = div().flex().flex_col();
                // 分层：方案级（color_schemes.<id>）→ 全局后备（keyboard.colors）；
                // 解析顺序 方案级 → 全局后备 → 内置默认，同名键行内出来源徽标
                col = col.child(
                    div()
                        .px(rems(0.75))
                        .pb(rems(0.25))
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child("解析顺序：方案级 → 全局后备 → 内置默认"),
                );
                col = col.child(self.render_form_sections(
                    colors,
                    &["color_scheme"],
                    Some(id),
                    &root,
                    dynamic,
                    true,
                    Some(&[format!("方案级 · color_schemes.{id}")]),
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
                        dynamic,
                        window,
                        cx,
                    ));
                }
                col = col.child(self.render_form_sections(
                    colors,
                    &["keyboard_colors"],
                    None,
                    &root,
                    dynamic,
                    false,
                    Some(&["全局后备 · keyboard.colors".to_string()]),
                    window,
                    cx,
                ));
                col
            }
            None => div()
                .p(rems(0.75))
                .text_xs()
                .text_color(colors.muted_foreground)
                .child("选中或新建方案后编辑颜色"),
        };

        div().flex_1().min_h_0().flex().flex_col().child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .overflow_y_scrollbar()
                .child(bar)
                .when(dynamic, |d| {
                    d.child(
                        div()
                            .mx(rems(0.75))
                            .mt(rems(0.5))
                            .px(rems(0.5))
                            .py(px(4.))
                            .rounded_md()
                            .bg(colors.accent.opacity(0.5))
                            .text_xs()
                            .text_color(colors.accent_foreground)
                            .child("动态配色方案——静态颜色由 Xime 运行时决定，字段只读"),
                    )
                })
                .child(scheme_form),
        )
    }

    /// 方案管理动作：复制 / 删除 / 新建。
    /// 「从基座复制」弹层：基座方案列表（id + 名），点选即整案复制进 custom。
    /// 「方案操作」菜单（⋯）：复制/删除——低频与破坏性操作带文字标签，
    /// 不与工具条图标混排。
    fn scheme_more_popover(
        &mut self,
        colors: &ThemeColor,
        weak: &gpui_kit::WeakEntity<Workspace>,
    ) -> Div {
        let items: [(Lucide, &'static str, &'static str, bool); 2] = [
            (Lucide::Copy, "复制方案", "复制", false),
            (Lucide::Trash, "删除方案", "删除", true),
        ];
        let mut panel = div().w(px(150.)).flex().flex_col().gap(px(1.));
        for (icon, label, act, danger) in items {
            let w = weak.clone();
            let row = div()
                .id(gpui_kit::ElementId::from(format!("sch-more-{act}")))
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.))
                .px(rems(0.5))
                .h(px(26.))
                .rounded_sm()
                .hover(|s| s.bg(colors.muted))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if let Some(t) = w.upgrade() {
                        t.update(cx, |t, cx| {
                            t.scheme_more_pop = false;
                            t.scheme_action(act, cx);
                        });
                    }
                })
                .child(lucide(
                    icon,
                    13.,
                    if danger {
                        err_color()
                    } else {
                        colors.muted_foreground
                    },
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(if danger {
                            err_color()
                        } else {
                            colors.foreground
                        })
                        .child(label),
                );
            panel = panel.child(row);
        }
        let trigger = div()
            .id(gpui_kit::ElementId::from("sch-more-trigger"))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .size(px(28.))
            .rounded_md()
            .hover(|s| s.bg(colors.muted))
            .child(lucide(Lucide::Ellipsis, 15., colors.muted_foreground))
            .on_mouse_down(MouseButton::Left, {
                let w = weak.clone();
                move |_, _, cx| {
                    if let Some(t) = w.upgrade() {
                        t.update(cx, |t, _| t.scheme_more_pop = !t.scheme_more_pop);
                    }
                }
            });
        let ow = weak.clone();
        div().child(
            Popover::new(gpui_kit::ElementId::from("scheme-more-pop"))
                .open(self.scheme_more_pop)
                .w(px(150.))
                .anchor(gpui_kit::Anchor::BottomRight)
                .on_open_change(move |o: &bool, _, cx| {
                    if let Some(t) = ow.upgrade() {
                        t.update(cx, |t, _| t.scheme_more_pop = *o);
                    }
                })
                .trigger(super::formui::SwatchTrigger(trigger))
                .child(panel),
        )
    }

    fn scheme_base_popover(
        &mut self,
        colors: &ThemeColor,
        weak: &gpui_kit::WeakEntity<Workspace>,
    ) -> Div {
        let mut panel = div()
            .w(px(230.))
            .max_h(px(300.))
            .overflow_y_scrollbar()
            .flex()
            .flex_col();
        for (id, name) in base_scheme_list().to_vec() {
            let w = weak.clone();
            let rid = id.clone();
            let row = div()
                .id(gpui_kit::ElementId::from(format!("sch-base-{id}")))
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(6.))
                .px(rems(0.5))
                .h(px(26.))
                .rounded_sm()
                .hover(|s| s.bg(colors.muted))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if let Some(t) = w.upgrade() {
                        t.update(cx, |t, cx| t.scheme_copy_from_base(&rid, cx));
                    }
                })
                .child(div().text_xs().font_medium().child(id.clone()))
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(name),
                );
            panel = panel.child(row);
        }
        let trigger = div()
            .id(gpui_kit::ElementId::from("sch-base-trigger"))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .size(px(28.))
            .rounded_md()
            .hover(|s| s.bg(colors.muted))
            .child(lucide(Lucide::Import, 15., colors.muted_foreground))
            .on_mouse_down(MouseButton::Left, {
                let w = weak.clone();
                move |_, _, cx| {
                    if let Some(t) = w.upgrade() {
                        t.update(cx, |t, _| t.scheme_copy_pop = !t.scheme_copy_pop);
                    }
                }
            });
        let ow = weak.clone();
        div().child(
            Popover::new(gpui_kit::ElementId::from("scheme-copy-pop"))
                .open(self.scheme_copy_pop)
                .w(px(230.))
                .anchor(gpui_kit::Anchor::BottomRight)
                .on_open_change(move |o: &bool, _, cx| {
                    if let Some(t) = ow.upgrade() {
                        t.update(cx, |t, _| t.scheme_copy_pop = *o);
                    }
                })
                .trigger(super::formui::SwatchTrigger(trigger))
                .child(panel),
        )
    }

    /// 从基座整案复制到 custom（同 id 覆盖；此后在方案列表可编辑）。
    pub(super) fn scheme_copy_from_base(&mut self, id: &str, cx: &mut Context<Self>) {
        self.scheme_copy_pop = false;
        let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).unwrap_or(Value::Null);
        let Some(src) = base.get("color_schemes").and_then(|o| o.get(id)).cloned() else {
            self.status = format!("基座无方案 {id}").into();
            cx.notify();
            return;
        };
        self.commit_pointer(&format!("/color_schemes/{id}"), Some(src), cx);
        self.scheme_edit = Some(id.to_string());
        self.stage_scheme = Some(id.to_string());
        self.sync_preview(cx);
        self.status = format!("已从基座复制方案 {id}").into();
        cx.notify();
    }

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
                self.scheme_edit = Some(id.clone());
                self.stage_scheme = Some(id);
                self.sync_preview(cx);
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
                        self.scheme_edit = Some(new_id.clone());
                        self.stage_scheme = Some(new_id);
                        self.sync_preview(cx);
                    }
                }
            }
            "删除" => {
                if let Some(id) = &sel {
                    self.commit_pointer(&format!("/color_schemes/{id}"), None, cx);
                    self.scheme_edit = None;
                    if self.stage_scheme.as_deref() == Some(id.as_str()) {
                        self.stage_scheme = None;
                        self.sync_preview(cx);
                    }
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
        let root = self.cfg_display();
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
            false,
            true,
            None,
            window,
            cx,
        );
        div().flex_1().min_h_0().flex().flex_col().child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .overflow_y_scrollbar()
                .child(desc),
        )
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
        readonly: bool,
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
                    .when(!readonly, |d| {
                        d.on_mouse_down(MouseButton::Left, {
                            move |_, _, cx| {
                                if let Some(this) = w.upgrade() {
                                    this.update(cx, |t, cx| {
                                        t.form_types.insert(tp.clone(), FieldType::Text);
                                        t.commit_form_field(&tp, tstr.clone(), cx);
                                    });
                                }
                            }
                        })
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
                        readonly,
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
                        readonly,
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
                        readonly,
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
                        readonly,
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
                        readonly,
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
                        readonly,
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
                        readonly,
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
                        readonly,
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
                        readonly,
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
                        readonly,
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
            .child(div().pb(px(2.)).child(form_section_title(colors, title)))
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
        readonly: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        self.form_pointer_row_opts(
            path, label, desc, ft, None, root, colors, readonly, window, cx,
        )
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
        readonly: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        self.form_pointer_row_core(
            path, label, desc, ft, options, false, root, colors, readonly, window, cx,
        )
    }

    /// 同上但强制下拉：短枚举也走真下拉（布局类型等）。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn form_pointer_row_dropdown(
        &mut self,
        path: &str,
        label: &str,
        desc: &str,
        ft: FieldType,
        options: Option<Vec<String>>,
        root: &Value,
        colors: &ThemeColor,
        readonly: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        self.form_pointer_row_core(
            path, label, desc, ft, options, true, root, colors, readonly, window, cx,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn form_pointer_row_core(
        &mut self,
        path: &str,
        label: &str,
        desc: &str,
        ft: FieldType,
        options: Option<Vec<String>>,
        dropdown: bool,
        root: &Value,
        colors: &ThemeColor,
        readonly: bool,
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
            dropdown,
            validation: None,
        };
        self.form_row(&d, path, colors, root, readonly, window, cx)
    }
}

/// 基座方案列表（id + 显示名；`dynamic` 为运行时保留不列；进程级缓存）。
fn base_scheme_list() -> &'static [(String, String)] {
    static CACHE: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| {
        let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).unwrap_or(Value::Null);
        base.get("color_schemes")
            .and_then(Value::as_object)
            .map(|o| {
                o.iter()
                    .filter(|(k, _)| k.as_str() != "dynamic")
                    .map(|(k, v)| {
                        (
                            k.clone(),
                            v.get("name")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}
