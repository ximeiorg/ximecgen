//! 左栏：编辑器风格侧栏（文件树 / 资源管理）。

use super::*;

impl Workspace {
    pub(super) fn render_left(&mut self, colors: &ThemeColor, cx: &mut Context<Self>) -> Div {
        let weak = cx.entity().downgrade();
        // 顶部页签：下划线风格（编辑器侧栏），右侧打开工程按钮
        let mut tabs = div()
            .flex()
            .flex_row()
            .items_center()
            .h_full()
            .gap(rems(0.25));
        for (i, tab) in LeftTab::ALL.iter().enumerate() {
            let w = weak.clone();
            let active = *tab == self.left_tab;
            let icon = match tab {
                LeftTab::Projects => Lucide::FileText,
                LeftTab::Resources => Lucide::Palette,
            };
            tabs = tabs.child(
                div()
                    .id(gpui_kit::ElementId::from(format!("left-tab-{i}")))
                    .relative()
                    .h_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.25))
                    .px(rems(0.5))
                    .cursor_pointer()
                    .text_xs()
                    .font_medium()
                    .text_color(if active {
                        colors.foreground
                    } else {
                        colors.muted_foreground
                    })
                    .hover(|s| s.text_color(colors.foreground))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(this) = w.upgrade() {
                            this.update(cx, |this, cx| {
                                this.left_tab = LeftTab::ALL[i];
                                cx.notify();
                            });
                        }
                    })
                    .child(lucide(
                        icon,
                        14.,
                        if active {
                            colors.foreground
                        } else {
                            colors.muted_foreground
                        },
                    ))
                    .child(tab.label())
                    .when(active, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left(rems(0.25))
                                .right(rems(0.25))
                                .bottom(px(-1.))
                                .h(px(2.))
                                .rounded_full()
                                .bg(colors.primary),
                        )
                    }),
            );
        }
        let open_weak = weak.clone();
        let open_btn = Button::new("left-open-project")
            .ghost()
            .xsmall()
            .icon(lucide(Lucide::FolderOpen, 15., colors.muted_foreground))
            .tooltip("打开工程…")
            .on_click(move |_, _, cx| {
                if let Some(this) = open_weak.upgrade() {
                    this.update(cx, |t, cx| t.open_project(cx));
                }
            });
        let header = div()
            .h(px(36.))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px(rems(0.75))
            .border_b_1()
            .border_color(colors.border)
            .child(tabs)
            .child(open_btn);

        let content: Div = match self.left_tab {
            LeftTab::Projects => {
                if self.project.dir.is_some() {
                    self.render_project_tree(colors, cx)
                } else {
                    let open_btn = {
                        let weak = weak.clone();
                        Button::new("left-open")
                            .label("打开工程…")
                            .small()
                            .icon(lucide(Lucide::FolderOpen, 14., colors.foreground))
                            .on_click(move |_, _, cx| {
                                if let Some(this) = weak.upgrade() {
                                    this.update(cx, |t, cx| t.open_project(cx));
                                }
                            })
                    };
                    let recents = self.render_recents(colors, cx);
                    div()
                        .flex()
                        .flex_col()
                        .gap(rems(0.5))
                        .p(rems(0.75))
                        .child(div().self_stretch().child(open_btn))
                        .child(recents)
                }
            }
            LeftTab::Resources => self.render_resources(colors, cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.sidebar)
            .border_r_1()
            .border_color(colors.sidebar_border)
            .child(header)
            .child(div().flex_1().overflow_y_scrollbar().child(content))
    }

    /// 左栏「文件」页签：工程头 + 编辑器风格文件树（目录可展开、行选中）。
    pub(super) fn render_project_tree(
        &mut self,
        colors: &ThemeColor,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(dir) = self.project.dir.clone() else {
            return div();
        };
        let name = dir
            .file_name()
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_default();
        let weak = cx.entity().downgrade();
        let custom_rel = self.project.meta.custom.clone();
        let rows = self.tree_rows(&dir, "", 0, &custom_rel, colors, cx);

        // 工程头动作：图标按钮（重命名 / 副本 / 文件夹 / 删除）
        let actions = [
            ("proj-rename", Lucide::Pencil, "重命名工程…"),
            ("proj-copy", Lucide::Copy, "创建副本"),
            ("proj-reveal", Lucide::ExternalLink, "在文件夹中显示"),
            ("proj-delete", Lucide::Trash, "删除工程…"),
        ];
        let mut action_row = div().flex().flex_row().items_center().gap(px(1.));
        for (id, icon, tip) in actions {
            let w = weak.clone();
            let btn = Button::new(id)
                .ghost()
                .xsmall()
                .icon(lucide(icon, 14., colors.muted_foreground))
                .tooltip(tip)
                .on_click(move |_, _, cx| {
                    if let Some(this) = w.upgrade() {
                        this.update(cx, |t, cx| match id {
                            "proj-rename" => t.rename_project(cx),
                            "proj-copy" => t.duplicate_project(cx),
                            "proj-delete" => {
                                t.ask_confirm(PendingAction::DeleteProject(
                                    t.project.dir.clone().unwrap_or_default(),
                                ));
                                cx.notify();
                            }
                            _ => t.show_in_folder(cx),
                        });
                    }
                });
            action_row = action_row.child(btn);
        }

        // 右键菜单：工程头（重命名/复制/删除/在文件夹显示/回模板库）
        let w_menu = weak.clone();
        let header = div()
            .id("proj-tree-header")
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(rems(0.75))
            .pt(rems(0.75))
            .pb(rems(0.5))
            .context_menu(move |menu: PopupMenu, _window, _cx| {
                let mk = |label: &'static str,
                          w: &gpui_kit::WeakEntity<Workspace>,
                          act: fn(
                    &mut Workspace,
                    &mut Context<Workspace>,
                    &std::path::Path,
                )| {
                    let w = w.clone();
                    PopupMenuItem::new(label).on_click(move |_, _, cx| {
                        if let Some(this) = w.upgrade() {
                            this.update(cx, |t, cx| {
                                let dir = t.project.dir.clone().unwrap_or_default();
                                act(t, cx, &dir);
                            });
                        }
                    })
                };
                let w1 = w_menu.clone();
                let w2 = w_menu.clone();
                let w3 = w_menu.clone();
                let w4 = w_menu.clone();
                let w5 = w_menu.clone();
                menu.item(mk("重命名工程…", &w1, |t, cx, _| {
                    t.rename_project(cx)
                }))
                .item(mk("创建副本", &w2, |t, cx, _| t.duplicate_project(cx)))
                .item(PopupMenuItem::separator())
                .item(mk("在文件夹中显示", &w3, |t, cx, _| {
                    t.show_in_folder(cx)
                }))
                .item(mk("删除工程…", &w4, |t, cx, d| {
                    t.ask_confirm(PendingAction::DeleteProject(d.to_path_buf()));
                    cx.notify();
                }))
                .item(PopupMenuItem::separator())
                .item(mk("返回模板库", &w5, |t, cx, _| {
                    t.router.set_page(Page::Start);
                    cx.notify();
                }))
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(rems(0.25))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(rems(0.375))
                            .min_w_0()
                            .child(lucide(Lucide::FolderOpen, 15., colors.primary))
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(colors.foreground)
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(name),
                            ),
                    )
                    .child(action_row),
            )
            .child(
                div()
                    .pl(px(21.))
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(shorten_home(&dir.display().to_string())),
            );

        let section_label = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px(rems(0.875))
            .pt(rems(0.5))
            .pb(rems(0.25))
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(colors.muted_foreground)
                    .child("工程文件"),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(shorten_home(&self.project.meta.custom)),
            );

        div()
            .flex()
            .flex_col()
            .child(header)
            .child(div().h(px(1.)).bg(colors.border))
            .child(section_label)
            .child(div().px(rems(0.375)).pb(rems(0.5)).child(rows))
    }

    /// 递归树行（目录先、字典序；`.DS_Store` 隐藏）。目录子项在行下方缩进。
    pub(super) fn tree_rows(
        &self,
        dir: &std::path::Path,
        prefix: &str,
        depth: usize,
        custom_rel: &str,
        colors: &ThemeColor,
        cx: &mut Context<Self>,
    ) -> Div {
        let weak = cx.entity().downgrade();
        let mut entries: Vec<(String, bool, u64)> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let fname = e.file_name().to_string_lossy().to_string();
                if fname == ".DS_Store" {
                    continue;
                }
                let is_dir = e.path().is_dir();
                let size = if is_dir {
                    0
                } else {
                    e.metadata().map(|m| m.len()).unwrap_or(0)
                };
                entries.push((fname, is_dir, size));
            }
        }
        entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let mut col = div().flex().flex_col().gap(px(1.));
        for (fname, is_dir, size) in entries {
            let custom_owned = custom_rel.to_string();
            let rel = if prefix.is_empty() {
                fname.clone()
            } else {
                format!("{prefix}/{fname}")
            };
            let weak_row = weak.clone();
            let selected = self.tree_selected.as_deref() == Some(rel.as_str());
            let is_custom = !is_dir && rel == custom_owned;
            let open = is_dir && self.tree_open.contains(&rel);
            let icon_color = if selected || is_custom {
                colors.primary
            } else {
                colors.muted_foreground
            };
            let mut row = div()
                .id(gpui_kit::ElementId::from(format!("tree-{rel}")))
                .flex()
                .flex_row()
                .items_center()
                .gap(rems(0.25))
                .h(px(28.))
                .pl(px(6. + depth as f32 * 14.))
                .pr(rems(0.5))
                .rounded_md()
                .cursor_pointer()
                .bg(if selected {
                    colors.list_active
                } else {
                    colors.sidebar.opacity(0.)
                })
                .hover(|s| s.bg(colors.list_hover))
                .on_mouse_down(MouseButton::Left, {
                    let rel2 = rel.clone();
                    move |_, _, cx| {
                        cx.stop_propagation();
                        if let Some(this) = weak_row.upgrade() {
                            this.update(cx, |this, cx| {
                                if is_dir {
                                    if !this.tree_open.remove(&rel2) {
                                        this.tree_open.insert(rel2.clone());
                                    }
                                } else {
                                    this.tree_selected = Some(rel2.clone());
                                    if rel2 == custom_owned {
                                        // custom → 检查器「原始 YAML」
                                        this.inspector_tab = InspectorTab::Yaml;
                                    }
                                    this.status = format!("已选 {rel2}").into();
                                }
                                cx.notify();
                            });
                        }
                    }
                });
            if is_dir {
                let child_dir = dir.join(&fname);
                row = row
                    .child(lucide(
                        if open {
                            Lucide::ChevronDown
                        } else {
                            Lucide::ChevronRight
                        },
                        12.,
                        colors.muted_foreground,
                    ))
                    .child(lucide(
                        if open {
                            Lucide::FolderOpen
                        } else {
                            Lucide::Folder
                        },
                        14.,
                        icon_color,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .font_medium()
                            .text_color(colors.foreground)
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(fname),
                    );
                let mut wrap = div().flex().flex_col().gap(px(1.)).child(row);
                if open {
                    wrap = wrap.child(self.tree_rows(
                        &child_dir,
                        &rel,
                        depth + 1,
                        custom_rel,
                        colors,
                        cx,
                    ));
                }
                col = col.child(wrap);
            } else {
                row = row
                    .child(div().w(px(12.)))
                    .child(lucide(
                        if is_custom {
                            Lucide::FileCode
                        } else {
                            Lucide::FileText
                        },
                        14.,
                        icon_color,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .when(is_custom || selected, |d| d.font_medium())
                            .text_color(if selected || is_custom {
                                colors.foreground
                            } else {
                                colors.foreground.opacity(0.86)
                            })
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(fname.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(format_bytes(size)),
                    );
                col = col.child(row);
            }
        }
        col
    }

    /// 左栏「资源」页签：工程白名单资源列表（导入/删除/缺失提示）。
    pub(super) fn render_resources(&mut self, colors: &ThemeColor, cx: &mut Context<Self>) -> Div {
        let weak = cx.entity().downgrade();
        let Some(dir) = self.project.dir.clone() else {
            let open_btn = {
                let weak = weak.clone();
                Button::new("res-open")
                    .label("打开工程…")
                    .small()
                    .on_click(move |_, _, cx| {
                        if let Some(this) = weak.upgrade() {
                            this.update(cx, |t, cx| t.open_project(cx));
                        }
                    })
            };
            return div()
                .flex()
                .flex_col()
                .gap(rems(0.5))
                .p(rems(0.75))
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child("资源在工程目录 sounds/ themes/ fonts/ 下；先打开或新建工程。"),
                )
                .child(open_btn);
        };
        // 报告：custom 解析失败退化为纯扫描（无引用信息）
        let report = parser::yaml_to_value(&self.project.custom_text)
            .ok()
            .map(|v| xime_layouts::check_resources(&dir, &v))
            .unwrap_or_default();
        let summary = format!(
            "{} 项 · {}{}{}",
            report.assets.len(),
            format_bytes(report.total_bytes),
            if report.unreferenced.is_empty() {
                String::new()
            } else {
                format!(" · 未引用 {}", report.unreferenced.len())
            },
            if report.missing.is_empty() {
                String::new()
            } else {
                format!(" · 缺失 {}", report.missing.len())
            },
        );
        let import_btn = {
            let weak = weak.clone();
            Button::new("res-import")
                .label("导入资源")
                .outline()
                .small()
                .icon(lucide(Lucide::Plus, 14., colors.foreground))
                .on_click(move |_, _, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| t.import_resource(cx));
                    }
                })
        };
        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(rems(0.5))
            .px(rems(0.75))
            .pt(rems(0.75))
            .pb(rems(0.5))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(colors.foreground)
                            .child("工程资源"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(summary),
                    ),
            )
            .child(import_btn);
        let rows: Div = if report.assets.is_empty() {
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(rems(0.375))
                .py(rems(2.))
                .px(rems(1.))
                .child(lucide(Lucide::Palette, 28., colors.muted_foreground))
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(colors.foreground)
                        .child("暂无资源"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child("导入声音、字体或主题到工程目录"),
                )
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(1.))
                .px(rems(0.375))
                .children(report.assets.iter().map(|a| {
                    let del = weak.clone();
                    let rep = weak.clone();
                    let path = a.path.clone();
                    let kind_icon = match a.kind {
                        xime_layouts::AssetKind::Sound => Lucide::Volume2,
                        xime_layouts::AssetKind::Font => Lucide::Type,
                        xime_layouts::AssetKind::Theme => Lucide::Palette,
                    };
                    div()
                        .id(gpui_kit::ElementId::from(format!(
                            "res-row-{}",
                            path.clone()
                        )))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rems(0.375))
                        .h(px(30.))
                        .rounded_md()
                        .px(rems(0.375))
                        .hover(|s| s.bg(colors.list_hover))
                        .child(lucide(kind_icon, 14., colors.muted_foreground))
                        .child(
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(colors.foreground)
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(a.path.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(colors.muted_foreground)
                                .child(format_bytes(a.bytes)),
                        )
                        .child({
                            let path2 = path.clone();
                            div()
                                .id(gpui_kit::ElementId::from(format!(
                                    "res-rep-{}",
                                    path.clone()
                                )))
                                .cursor_pointer()
                                .size(px(20.))
                                .rounded_md()
                                .flex()
                                .items_center()
                                .justify_center()
                                .hover(|s| s.bg(colors.muted))
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    cx.stop_propagation();
                                    if let Some(this) = rep.upgrade() {
                                        this.update(cx, |t, cx| t.replace_asset(&path2, cx));
                                    }
                                })
                                .child(lucide(Lucide::Replace, 13., colors.muted_foreground))
                        })
                        .child({
                            div()
                                .id(gpui_kit::ElementId::from(format!(
                                    "res-del-{}",
                                    path.clone()
                                )))
                                .cursor_pointer()
                                .size(px(20.))
                                .rounded_md()
                                .flex()
                                .items_center()
                                .justify_center()
                                .hover(|s| s.bg(colors.muted))
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    cx.stop_propagation();
                                    if let Some(this) = del.upgrade() {
                                        this.update(cx, |t, cx| t.remove_asset(&path, cx));
                                    }
                                })
                                .child(lucide(Lucide::X, 13., colors.muted_foreground))
                        })
                }))
        };
        let missing_sec = if report.missing.is_empty() {
            div()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(rems(0.125))
                .mx(rems(0.75))
                .mt(rems(0.5))
                .p(rems(0.5))
                .rounded_md()
                .bg(colors.red.opacity(0.08))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rems(0.25))
                        .text_xs()
                        .font_medium()
                        .text_color(colors.red)
                        .child(lucide(Lucide::TriangleAlert, 13., colors.red))
                        .child("缺失引用"),
                )
                .children(report.missing.iter().map(|r| {
                    div()
                        .text_xs()
                        .text_color(colors.red)
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(r.path.clone())
                }))
        };
        div()
            .flex()
            .flex_col()
            .child(header)
            .child(rows)
            .child(missing_sec)
    }
}
