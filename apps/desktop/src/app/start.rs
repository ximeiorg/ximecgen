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
        // Hero 主按钮：白底深字（渐变上不放蓝色 primary，避免撞色）
        let open_btn = {
            let weak = weak.clone();
            let ink: Hsla = gpui_kit::rgb(0x1F_2430).into();
            div()
                .id("start-open")
                .cursor_pointer()
                .rounded_lg()
                .bg(gpui_kit::white())
                .px(rems(1.))
                .py(rems(0.4375))
                .flex()
                .items_center()
                .gap(rems(0.375))
                .shadow_md()
                .hover(|s| s.bg(gpui_kit::white().opacity(0.92)))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| t.open_project(cx));
                    }
                })
                .child(lucide(Lucide::FolderOpen, 14., ink))
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(ink)
                        .child("打开工程…"),
                )
        };
        let recents = self.render_recents(colors, cx);
        let recents_empty = self.recents.is_empty();
        let white = gpui_kit::white();
        div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_y_scrollbar()
            .bg(colors.background)
            .child(
                div().px(rems(2.5)).pt(rems(2.)).pb(rems(1.)).child(
                    div()
                        .relative()
                        .overflow_hidden()
                        .rounded_xl()
                        .shadow_lg()
                        .p(rems(1.5))
                        .shadow_sm()
                        .bg(brand_gradient())
                        .child(
                            div()
                                .absolute()
                                .right(px(-70.))
                                .top(px(-110.))
                                .size(px(300.))
                                .rounded_full()
                                .bg(white.opacity(0.10)),
                        )
                        .child(
                            div()
                                .absolute()
                                .right(px(110.))
                                .bottom(px(-150.))
                                .size(px(260.))
                                .rounded_full()
                                .bg(white.opacity(0.08)),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(px(360.))
                                .top(px(-100.))
                                .size(px(230.))
                                .rounded_full()
                                .bg(white.opacity(0.05)),
                        )
                        .child(
                            div()
                                .relative()
                                .flex()
                                .flex_row()
                                .items_end()
                                .justify_between()
                                .gap(rems(1.5))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(rems(0.375))
                                        .child(
                                            div()
                                                .self_start()
                                                .rounded_full()
                                                .bg(white.opacity(0.18))
                                                .px(rems(0.625))
                                                .py(rems(0.1875))
                                                .text_xs()
                                                .text_color(white)
                                                .child("Xime 配置工作台"),
                                        )
                                        .child(
                                            div()
                                                .text_2xl()
                                                .font_semibold()
                                                .text_color(white)
                                                .child("Xime Config Generator"),
                                        )
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(white.opacity(0.85))
                                                .child("可视化定制 Xime 输入法键盘、主题与手势"),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(rems(0.5))
                                        .child(open_btn)
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(rems(0.375))
                                                .rounded_lg()
                                                .bg(white.opacity(0.16))
                                                .border_1()
                                                .border_color(white.opacity(0.25))
                                                .px(rems(0.75))
                                                .py(rems(0.25))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(white.opacity(0.85))
                                                        .child("目标版本"),
                                                )
                                                .child(
                                                    Select::new(&self.version_select)
                                                        .id("start-target-version")
                                                        .w(px(140.)),
                                                ),
                                        ),
                                ),
                        ),
                ),
            )
            .when(!recents_empty, |s| {
                s.child(
                    div().px(rems(2.5)).pt(rems(0.5)).child(
                        div()
                            .rounded_xl()
                            .shadow_lg()
                            .border_1()
                            .border_color(colors.border)
                            .bg(colors.background)
                            .shadow_xs()
                            .p(rems(1.))
                            .child(
                                div()
                                    .pb(rems(0.5))
                                    .text_sm()
                                    .font_medium()
                                    .child("最近工程"),
                            )
                            .child(recents),
                    ),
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
                .px(rems(0.75))
                .py(rems(0.25))
                .text_xs()
                .font_medium()
                .bg(if active { colors.primary } else { colors.muted })
                .text_color(if active {
                    colors.primary_foreground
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
                    .px(rems(0.75))
                    .py(rems(0.25))
                    .text_xs()
                    .font_medium()
                    .bg(if active { colors.primary } else { colors.muted })
                    .text_color(if active {
                        colors.primary_foreground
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
            .flex()
            .flex_row()
            .items_center()
            .gap(rems(0.5))
            .child(div().text_lg().font_semibold().child("模板库"))
            .child(
                div()
                    .rounded_full()
                    .bg(colors.muted)
                    .px(rems(0.5))
                    .py(rems(0.125))
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(format!("{} / {}", visible.len(), self.templates.len())),
            );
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
                        .rounded_xl()
                        .shadow_lg()
                        .border_1()
                        .border_color(colors.border)
                        .bg(colors.background)
                        .shadow_xs()
                        .overflow_hidden()
                        .cursor_pointer()
                        .hover(|s| s.shadow_md().border_color(colors.primary.opacity(0.45)))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            let id = card_id.clone();
                            if let Some(this) = weak.upgrade() {
                                this.update(cx, |this, cx| this.request_template(&id, cx));
                            }
                        })
                        .child(template_thumb(colors, t))
                        .child(
                            // 详情图标圆钮（悬浮缩略图右上；stop_propagation 挡住卡片套用）
                            div()
                                .id(("tpl-info", i))
                                .absolute()
                                .top(rems(0.5))
                                .right(rems(0.5))
                                .size(px(24.))
                                .cursor_pointer()
                                .rounded_full()
                                .bg(gpui_kit::black().opacity(0.45))
                                .flex()
                                .items_center()
                                .justify_center()
                                .hover(|s| s.bg(gpui_kit::black().opacity(0.65)))
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    cx.stop_propagation();
                                    if let Some(this) = info_weak.upgrade() {
                                        this.update(cx, |this, cx| {
                                            this.open_overlay(Overlay::TemplateDetail(i));
                                            cx.notify();
                                        });
                                    }
                                })
                                .child(lucide(Lucide::Info, 13., gpui_kit::white())),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(rems(0.25))
                                .p(rems(0.875))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .gap(rems(0.5))
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_semibold()
                                                .overflow_hidden()
                                                .text_ellipsis()
                                                .child(t.title.clone()),
                                        )
                                        .when(t.min_app_version.is_some(), |d| {
                                            d.child(
                                                div()
                                                    .rounded_full()
                                                    .bg(colors.accent)
                                                    .px(rems(0.5))
                                                    .py(rems(0.125))
                                                    .text_xs()
                                                    .text_color(colors.accent_foreground)
                                                    .child(format!(
                                                        "≥{}",
                                                        t.min_app_version.as_deref().unwrap_or("")
                                                    )),
                                            )
                                        }),
                                )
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
                                        if t.tags.is_empty() {
                                            String::new()
                                        } else {
                                            format!(" · {}", t.tags.join(" / "))
                                        }
                                    ),
                                )),
                        )
                }))
        };
        div()
            .px(rems(2.5))
            .pt(rems(1.5))
            .pb(rems(2.5))
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(rems(0.75))
                    .items_center()
                    .pt(rems(0.75))
                    .pb(rems(1.))
                    .child(Input::new(&self.tpl_search).cleanable(true).w(px(260.)))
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
                .primary()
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
            .bg(gpui_kit::black().opacity(scrim_opacity()))
            .child(
                div()
                    .w(px(560.))
                    .rounded_xl()
                    .shadow_lg()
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

    /// 最近工程列表（启动屏 + 左栏共用）：名称 + 路径/版本/模板来源/打开时间；
    /// 右键菜单（打开 / 在文件夹中显示 / 从列表移除）。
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
                let mut meta = format!(
                    "{} · Xime {}",
                    shorten_home(&e.dir),
                    if e.target == "latest" {
                        "最新"
                    } else {
                        &e.target
                    }
                );
                if let Some(t) = &e.template {
                    meta.push_str(&format!(" · 模板 {t}"));
                }
                if e.opened.len() >= 10 {
                    meta.push_str(&format!(" · {}", &e.opened[..10]));
                }
                div()
                    .id(("recent", i))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.625))
                    .px(rems(0.625))
                    .py(rems(0.5))
                    .rounded_lg()
                    .cursor_pointer()
                    .hover(|s| s.bg(colors.sidebar_accent.opacity(0.55)))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        let dir = dir_open.clone();
                        if let Some(this) = weak_row.upgrade() {
                            this.update(cx, |this, cx| this.request_open(dir, cx));
                        }
                    })
                    .context_menu({
                        // 右键菜单：打开 / 在文件夹中显示 / 从列表移除
                        let w_menu = weak.clone();
                        let dir_menu = std::path::PathBuf::from(&e.dir);
                        move |menu: PopupMenu, _window, _cx| {
                            let mk = |label: &'static str,
                                      act: fn(
                                &mut Workspace,
                                &mut Context<Workspace>,
                                std::path::PathBuf,
                            )| {
                                let w = w_menu.clone();
                                let dir = dir_menu.clone();
                                PopupMenuItem::new(label).on_click(move |_, _, cx| {
                                    if let Some(this) = w.upgrade() {
                                        this.update(cx, |t, cx| act(t, cx, dir.clone()));
                                    }
                                })
                            };
                            menu.item(mk("打开", |t, cx, dir| {
                                t.request_open(dir, cx);
                            }))
                            .item(mk("在文件夹中显示", |t, cx, dir| {
                                t.reveal_path(&dir, cx);
                            }))
                            .item(PopupMenuItem::separator())
                            .item(mk(
                                "从列表移除",
                                |t, _cx, dir| {
                                    t.remove_recent_dir(&dir);
                                },
                            ))
                        }
                    })
                    .child(lucide(Lucide::FolderClock, 16., colors.muted_foreground))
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
                                    .child(meta),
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
