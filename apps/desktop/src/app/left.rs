//! 左栏：页签 + 工程文件树 + 资源管理。

use super::*;

impl Workspace {
    pub(super) fn render_left(&mut self, colors: &ThemeColor, cx: &mut Context<Self>) -> Div {
        let weak = cx.entity().downgrade();
        let left_idx = LeftTab::ALL
            .iter()
            .position(|t| *t == self.left_tab)
            .unwrap_or(0);
        // Segmented 页签（macOS NSSegmentedControl 风格）
        let tabs = TabBar::new("left-tabs")
            .segmented()
            .selected_index(left_idx)
            .children(LeftTab::ALL.iter().enumerate().map(|(i, tab)| {
                let weak = weak.clone();
                let label = tab.label().to_string();
                Tab::new().label(label).on_click(move |_, _, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |this, cx| {
                            this.left_tab = LeftTab::ALL[i];
                            cx.notify();
                        });
                    }
                })
            }));
        let content: Div = match self.left_tab {
            LeftTab::Projects => {
                if self.project.dir.is_some() {
                    self.render_project_tree(colors, cx)
                } else {
                    // 无工程：打开工程 + 最近列表
                    let open_btn = {
                        let weak = weak.clone();
                        Button::new("left-open")
                            .label("打开工程…")
                            .small()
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
                        .gap(rems(0.25))
                        .p(rems(0.5))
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
            .child(div().px(rems(0.75)).py(rems(0.5)).child(tabs))
            .child(div().flex_1().overflow_y_scrollbar().child(content))
    }

    /// 左栏「文件」页签：工程文件树（IDE 风格——目录可展开、文件点击选中，
    /// custom 点击跳检查器「原始 YAML」）。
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
        // 树头工程动作：重命名 / 副本 / 删除 / 在文件夹显示
        let mut actions = div().flex().flex_row().gap(rems(0.25)).pt(rems(0.25));
        for (id, label) in [
            ("proj-rename", "重命名"),
            ("proj-copy", "副本"),
            ("proj-delete", "删除"),
            ("proj-reveal", "文件夹"),
        ] {
            let weak_a = weak.clone();
            let label = label.to_string();
            let btn = Button::new(id.to_string())
                .label(label)
                .xsmall()
                .ghost()
                .on_click(move |_, _, cx| {
                    if let Some(this) = weak_a.upgrade() {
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
            actions = actions.child(btn);
        }
        // 右键菜单：工程头（重命名/复制/删除/在文件夹显示/回模板库）
        let w_menu = weak.clone();
        div()
            .flex()
            .flex_col()
            .gap(rems(0.125))
            .p(rems(0.5))
            .child(
                div()
                    .id("proj-tree-header")
                    .flex()
                    .flex_col()
                    .px(rems(0.5))
                    .pb(rems(0.25))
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
                    .child(div().text_sm().font_medium().child(name))
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(shorten_home(&dir.display().to_string())),
                    )
                    .child(actions),
            )
            .child(rows)
            .child(div().flex_1())
            .when(!weak.upgrade().is_some(), |_| div()) // keep weak alive hint
    }

    /// 递归树行（目录先、字典序；`.DS_Store` 隐藏）。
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
        div()
            .flex()
            .flex_col()
            .gap(rems(0.0625))
            .children(entries.into_iter().map(|(fname, is_dir, size)| {
                let custom_owned = custom_rel.to_string();
                let rel = if prefix.is_empty() {
                    fname.clone()
                } else {
                    format!("{prefix}/{fname}")
                };
                let weak_row = weak.clone();
                let selected = self.tree_selected.as_deref() == Some(rel.as_str());
                let is_custom = !is_dir && rel == custom_owned;
                let row = div()
                    .id(gpui_kit::ElementId::from(format!("tree-{rel}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.375))
                    .pl(rems(0.5 + depth as f32 * 0.875))
                    .pr(rems(0.5))
                    .py(rems(0.125))
                    .rounded_sm()
                    .cursor_pointer()
                    .bg(if selected {
                        colors.sidebar_accent.opacity(0.5)
                    } else {
                        colors.sidebar.opacity(0.0)
                    })
                    .hover(|s| s.bg(colors.sidebar_accent.opacity(0.35)))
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
                    let open = self.tree_open.contains(&rel);
                    let icon = if open { "▾" } else { "▸" };
                    let children: Div = if open {
                        self.tree_rows(&dir.join(&fname), &rel, depth + 1, custom_rel, colors, cx)
                    } else {
                        div()
                    };
                    row.child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .w(rems(0.75))
                            .child(icon),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(fname),
                    )
                    .child(children)
                } else {
                    row.child(
                        div()
                            .text_xs()
                            .text_color(if is_custom {
                                colors.primary
                            } else {
                                colors.muted_foreground
                            })
                            .w(rems(0.75))
                            .child(if is_custom { "●" } else { "·" }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(fname.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(format_bytes(size)),
                    )
                }
            }))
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
                .label("导入资源…")
                .small()
                .on_click(move |_, _, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| t.import_resource(cx));
                    }
                })
        };
        let header = div()
            .flex()
            .flex_col()
            .gap(rems(0.375))
            .p(rems(0.5))
            .pb(rems(0.25))
            .child(div().self_stretch().child(import_btn))
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(summary),
            );
        let rows: Div = if report.assets.is_empty() {
            div()
                .px(rems(0.75))
                .text_xs()
                .text_color(colors.muted_foreground)
                .child("暂无资源")
        } else {
            div()
                .flex()
                .flex_col()
                .gap(rems(0.125))
                .px(rems(0.5))
                .children(report.assets.iter().map(|a| {
                    let del = weak.clone();
                    let path = a.path.clone();
                    div()
                        .id(gpui_kit::ElementId::from(format!(
                            "res-row-{}",
                            path.clone()
                        )))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rems(0.5))
                        .rounded_md()
                        .px(rems(0.375))
                        .py(rems(0.125))
                        .hover(|s| s.bg(colors.sidebar_accent.opacity(0.3)))
                        .child(
                            div()
                                .text_xs()
                                .text_color(colors.muted_foreground)
                                .child(kind_label(a.kind)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_xs()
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
                        .child(
                            // ⟳ 替换（同路径覆盖）
                            {
                                let rep = weak.clone();
                                let path2 = path.clone();
                                div()
                                    .id(gpui_kit::ElementId::from(format!(
                                        "res-rep-{}",
                                        path.clone()
                                    )))
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .px(rems(0.25))
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        cx.stop_propagation();
                                        if let Some(this) = rep.upgrade() {
                                            this.update(cx, |t, cx| t.replace_asset(&path2, cx));
                                        }
                                    })
                                    .child("⟳")
                            },
                        )
                        .child(
                            // ✕ 删除（stop_propagation 预留行级事件）
                            div()
                                .id(gpui_kit::ElementId::from(format!(
                                    "res-del-{}",
                                    path.clone()
                                )))
                                .cursor_pointer()
                                .text_xs()
                                .text_color(colors.muted_foreground)
                                .px(rems(0.25))
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    cx.stop_propagation();
                                    if let Some(this) = del.upgrade() {
                                        this.update(cx, |t, cx| t.remove_asset(&path, cx));
                                    }
                                })
                                .child("✕"),
                        )
                }))
        };
        let missing_sec = if report.missing.is_empty() {
            div()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(rems(0.125))
                .px(rems(0.5))
                .pt(rems(0.5))
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.red)
                        .child("缺失引用（配置引用了但磁盘没有）"),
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
