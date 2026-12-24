//! 启动屏：模板库区 + 模板详情覆盖层 + 最近工程列表。

use super::*;

impl Workspace {
    /// 启动屏：模板库网格 + 最近工程（点模板 → 套用并进工作台）。
    pub(super) fn render_start(
        &mut self,
        colors: &ThemeColor,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak = cx.entity().downgrade();
        let open_btn = {
            let weak = weak.clone();
            Button::new("start-open")
                .label("打开工程…")
                .small()
                .on_click(move |_, _, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| t.open_project(cx));
                    }
                })
        };
        let recents = self.render_recents(colors, cx);
        let recents_empty = self.recents.is_empty();
        div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_y_scrollbar()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(rems(0.25))
                    .px(rems(2.))
                    .pt(rems(2.))
                    .pb(rems(1.))
                    .child(
                        div()
                            .text_lg()
                            .font_semibold()
                            .child("Xime Config Generator"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(colors.muted_foreground)
                            .child("选择一个模板开始，或继续最近的工程"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(rems(0.5))
                            .pt(rems(0.5))
                            .child(open_btn)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .child("目标版本"),
                            )
                            .child(
                                Select::new(&self.version_select)
                                    .id("start-target-version")
                                    .w(px(140.)),
                            ),
                    ),
            )
            .when(!recents_empty, |s| {
                s.child(
                    div()
                        .px(rems(2.))
                        .pt(rems(1.))
                        .child(
                            div()
                                .pb(rems(0.5))
                                .text_xs()
                                .text_color(colors.muted_foreground)
                                .child("最近工程"),
                        )
                        .child(recents),
                )
            })
            .child(self.render_template_library(colors, cx))
    }

    /// 模板库区：搜索 + 风格 chips + 兼容过滤 + 卡片网格（详情按钮 → 覆盖层）。
    pub(super) fn render_template_library(
        &mut self,
        colors: &ThemeColor,
        cx: &mut Context<Self>,
    ) -> Div {
        let weak = cx.entity().downgrade();
        let q = self.tpl_search.read(cx).value().to_lowercase();
        // 风格 tag（按首次出现序）
        let mut tags: Vec<SharedString> = Vec::new();
        for t in &self.templates {
            for g in &t.tags {
                if !tags.contains(g) {
                    tags.push(g.clone());
                }
            }
        }
        // 过滤：搜索（id/标题/描述/tags）+ 风格单选 + 兼容
        let visible: Vec<usize> = self
            .templates
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                if !q.is_empty() {
                    let hay = format!("{} {} {}", t.id, t.title, t.description).to_lowercase();
                    let tag_hit = t.tags.iter().any(|g| g.to_lowercase().contains(&q));
                    if !hay.contains(&q) && !tag_hit {
                        return false;
                    }
                }
                if let Some(tag) = &self.tpl_tag {
                    if !t.tags.contains(tag) {
                        return false;
                    }
                }
                if self.tpl_compat_only {
                    if let Some(min) = &t.min_app_version {
                        if !version_at_least(&self.target, min) {
                            return false;
                        }
                    }
                }
                true
            })
            .map(|(i, _)| i)
            .collect();

        // 过滤 chip（单选切换；None tag = 全部）
        let chip = |w: gpui_kit::WeakEntity<Self>,
                    tag: Option<SharedString>,
                    label: SharedString,
                    active: bool| {
            div()
                .id(gpui_kit::ElementId::from(format!("tpl-chip-{}", label)))
                .cursor_pointer()
                .rounded_full()
                .border_1()
                .border_color(if active {
                    colors.primary
                } else {
                    colors.border
                })
                .px(rems(0.75))
                .py(rems(0.125))
                .text_xs()
                .text_color(if active {
                    colors.primary
                } else {
                    colors.muted_foreground
                })
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if let Some(this) = w.upgrade() {
                        this.update(cx, |this, cx| {
                            this.tpl_tag = match (&this.tpl_tag, &tag) {
                                (Some(cur), Some(t)) if cur == t => None,
                                (_, t) => t.clone(),
                            };
                            cx.notify();
                        });
                    }
                })
                .child(label)
        };
        let mut chiprow = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(rems(0.5))
            .items_center()
            .child(chip(
                weak.clone(),
                None,
                "全部".into(),
                self.tpl_tag.is_none(),
            ));
        for g in &tags {
            let active = self.tpl_tag.as_ref() == Some(g);
            chiprow = chiprow.child(chip(weak.clone(), Some(g.clone()), g.clone(), active));
        }
        // 兼容 chip（目标非 latest 时才有意义；内部 target 存 "latest"/版本号）
        if self.target != "latest" {
            let active = self.tpl_compat_only;
            let w = weak.clone();
            let label: SharedString = format!("兼容 {}", self.target).into();
            chiprow = chiprow.child(
                div()
                    .id("tpl-chip-compat")
                    .cursor_pointer()
                    .rounded_full()
                    .border_1()
                    .border_color(if active {
                        colors.primary
                    } else {
                        colors.border
                    })
                    .px(rems(0.75))
                    .py(rems(0.125))
                    .text_xs()
                    .text_color(if active {
                        colors.primary
                    } else {
                        colors.muted_foreground
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(this) = w.upgrade() {
                            this.update(cx, |this, cx| {
                                this.tpl_compat_only = !this.tpl_compat_only;
                                cx.notify();
                            });
                        }
                    })
                    .child(label),
            );
        }

        let header = div()
            .pb(rems(0.5))
            .text_xs()
            .text_color(colors.muted_foreground)
            .child(format!(
                "模板库 · {}/{} 个模板",
                visible.len(),
                self.templates.len()
            ));
        let grid: Div = if visible.is_empty() {
            div()
                .pt(rems(1.))
                .text_sm()
                .text_color(colors.muted_foreground)
                .child("无匹配模板")
        } else {
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(rems(1.))
                .children(visible.iter().map(|&i| {
                    let weak = weak.clone();
                    let t = &self.templates[i];
                    let card_id = t.id.to_string();
                    let info_weak = weak.clone();
                    div()
                        .id(("tpl-card", i))
                        .relative()
                        .w(px(252.))
                        .flex()
                        .flex_col()
                        .rounded_lg()
                        .border_1()
                        .border_color(colors.border)
                        .overflow_hidden()
                        .cursor_pointer()
                        .hover(|s| s.bg(colors.sidebar_accent.opacity(0.2)))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            let id = card_id.clone();
                            if let Some(this) = weak.upgrade() {
                                this.update(cx, |this, cx| this.request_template(&id, cx));
                            }
                        })
                        .child(template_thumb(colors, t))
                        .child(
                            // 详情按钮（stop_propagation 挡住卡片套用）
                            div()
                                .id(("tpl-info", i))
                                .absolute()
                                .top(rems(0.5))
                                .right(rems(0.5))
                                .cursor_pointer()
                                .rounded_md()
                                .bg(colors.sidebar.opacity(0.85))
                                .border_1()
                                .border_color(colors.border)
                                .px(rems(0.5))
                                .py(rems(0.125))
                                .text_xs()
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    cx.stop_propagation();
                                    if let Some(this) = info_weak.upgrade() {
                                        this.update(cx, |this, cx| {
                                            this.open_overlay(Overlay::TemplateDetail(i));
                                            cx.notify();
                                        });
                                    }
                                })
                                .child("详情"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(rems(0.125))
                                .p(rems(0.75))
                                .child(div().text_sm().font_medium().child(t.title.clone()))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(colors.muted_foreground)
                                        .child(t.id.clone()),
                                )
                                .child(div().text_xs().text_color(colors.muted_foreground).child(
                                    format!(
                                            "资源 {}{}",
                                            t.assets,
                                            t.min_app_version
                                                .as_ref()
                                                .map(|v| format!(" · ≥{v}"))
                                                .unwrap_or_default()
                                        ),
                                )),
                        )
                }))
        };
        div()
            .px(rems(2.))
            .pt(rems(1.))
            .pb(rems(2.))
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(rems(0.75))
                    .items_center()
                    .pb(rems(0.75))
                    .child(Input::new(&self.tpl_search).cleanable(true).w(px(240.)))
                    .child(chiprow),
            )
            .child(grid)
    }

    /// 模板详情覆盖层：大预览 + 元数据 + 套用。
    pub(super) fn render_template_detail(
        &self,
        colors: &ThemeColor,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(i) = self.router.template_detail() else {
            return div();
        };
        let Some(t) = self.templates.get(i) else {
            return div();
        };
        let weak = cx.entity().downgrade();
        let close = {
            let weak = weak.clone();
            Button::new("tpl-detail-close")
                .label("关闭")
                .small()
                .ghost()
                .on_click(move |_, _, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| {
                            t.close_overlay(OverlayKind::TemplateDetail);
                            cx.notify();
                        });
                    }
                })
        };
        let apply = {
            let weak = weak.clone();
            let id: SharedString = t.id.clone();
            Button::new("tpl-detail-apply")
                .label("套用模板")
                .small()
                .on_click(move |_, _, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| {
                            t.close_overlay(OverlayKind::TemplateDetail);
                            t.request_template(&id, cx);
                        });
                    }
                })
        };
        let preview = match &t.preview {
            Some(p) => div()
                .w_full()
                .h(px(240.))
                .bg(colors.sidebar)
                .overflow_hidden()
                .flex()
                .items_end()
                .justify_center()
                .child(PreviewImage::new(
                    format!("tpl-detail-{}", t.id),
                    p.clone(),
                    px(560.),
                    px(240.),
                )),
            None => div()
                .w_full()
                .h(px(120.))
                .bg(colors.sidebar)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(colors.muted_foreground)
                        .child(t.id.clone()),
                ),
        };
        let tags_row = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(rems(0.375))
            .children(t.tags.iter().map(|g| {
                div()
                    .rounded_full()
                    .border_1()
                    .border_color(colors.border)
                    .px(rems(0.5))
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(g.clone())
            }));
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui_kit::black().opacity(0.4))
            .child(
                div()
                    .w(px(560.))
                    .rounded_xl()
                    .bg(colors.background)
                    .border_1()
                    .border_color(colors.border)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(preview)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(rems(0.5))
                            .p(rems(1.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(rems(0.5))
                                    .child(div().text_sm().font_medium().child(t.title.clone()))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(colors.muted_foreground)
                                            .child(t.id.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .child(t.description.clone()),
                            )
                            .child(tags_row)
                            .child(div().text_xs().text_color(colors.muted_foreground).child(
                                format!(
                                        "资源 {}{}",
                                        t.assets,
                                        t.min_app_version
                                            .as_ref()
                                            .map(|v| format!(" · ≥{v}"))
                                            .unwrap_or_default()
                                    ),
                            ))
                            .child(div().text_xs().text_color(colors.muted_foreground).child(
                                if t.required_features.is_empty() {
                                    "所需特性：无".to_string()
                                } else {
                                    format!(
                                        "所需特性：{}",
                                        t.required_features
                                            .iter()
                                            .map(|(id, intro)| format!("{id}（≥{intro}）"))
                                            .collect::<Vec<_>>()
                                            .join("、")
                                    )
                                },
                            ))
                            .when(
                                t.min_app_version
                                    .as_ref()
                                    .is_some_and(|v| !version_at_least(&self.target, v)),
                                |d| {
                                    d.child(div().text_xs().text_color(colors.danger).child(
                                        format!(
                                            "当前目标 {} 低于最低要求 {}，套用后可能降级预览",
                                            self.target,
                                            t.min_app_version.as_deref().unwrap_or("")
                                        ),
                                    ))
                                },
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(rems(0.5))
                            .px(rems(1.))
                            .pb(rems(1.))
                            .child(close)
                            .child(apply),
                    ),
            )
    }

    /// 最近工程列表（启动屏 + 左栏共用）。
    pub(super) fn render_recents(&self, colors: &ThemeColor, cx: &mut Context<Self>) -> Div {
        let weak = cx.entity().downgrade();
        div()
            .flex()
            .flex_col()
            .gap(rems(0.25))
            .children(self.recents.iter().enumerate().map(|(i, e)| {
                let weak_row = weak.clone();
                let dir_open = std::path::PathBuf::from(&e.dir);
                let dir_remove = std::path::PathBuf::from(&e.dir);
                div()
                    .id(("recent", i))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.5))
                    .px(rems(0.75))
                    .py(rems(0.375))
                    .rounded_md()
                    .cursor_pointer()
                    .hover(|s| s.bg(colors.sidebar_accent.opacity(0.3)))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        let dir = dir_open.clone();
                        if let Some(this) = weak_row.upgrade() {
                            this.update(cx, |this, cx| this.request_open(dir, cx));
                        }
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .overflow_hidden()
                            .child(
                                div()
                                    .text_sm()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(e.name.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(format!(
                                        "{} · Xime {}",
                                        shorten_home(&e.dir),
                                        if e.target == "latest" {
                                            "最新"
                                        } else {
                                            &e.target
                                        }
                                    )),
                            ),
                    )
                    .child({
                        // 移除（✕）：阻止冒泡避免触发打开
                        let weak = weak.clone();
                        div()
                            .px(rems(0.5))
                            .rounded_sm()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .cursor_pointer()
                            .hover(|s| s.bg(colors.accent.opacity(0.2)))
                            .on_mouse_down(MouseButton::Left, move |_ev, _window, cx| {
                                cx.stop_propagation();
                                let dir = dir_remove.clone();
                                if let Some(this) = weak.upgrade() {
                                    this.update(cx, |this, _| this.remove_recent_dir(&dir));
                                }
                            })
                            .child("✕")
                    })
            }))
    }
}
