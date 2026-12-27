//! 预览舞台：渲染/工具条/输出区 + 工具条选择落点 + 预览模式切换。

use super::*;

impl Workspace {
    /// 舞台：顶栏（标题/基座 + 布局下拉）+ 画布（键盘画板 / YAML 卡片）。
    pub(super) fn render_stage(
        &mut self,
        colors: &ThemeColor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let weak = cx.entity().downgrade();
        // 视图列表：布局段（无 section 时单页 qwerty）；YAML 由「键盘 | YAML」
        // 分段开关切换，不进布局下拉
        let views: Vec<(String, bool)> = if self.sections.is_empty() {
            vec![("qwerty".to_string(), !self.stage_yaml)]
        } else {
            self.sections
                .iter()
                .map(|s| (s.clone(), !self.stage_yaml && self.stage_section == *s))
                .collect()
        };
        let labels: Vec<String> = views.iter().map(|(label, _)| label.clone()).collect();
        let selected = views.iter().position(|(_, a)| *a).unwrap_or(0);
        if self.stage_view_items != labels {
            self.stage_view_items = labels.clone();
            self.stage_view_select
                .update(cx, |s, cx| s.set_items(labels, window, cx));
        }
        let cur = self
            .stage_view_select
            .read(cx)
            .selected_index(cx)
            .map(|p| p.row);
        if cur != Some(selected) {
            self.stage_view_select.update(cx, |s, cx| {
                s.set_selected_index(Some(IndexPath::new(selected)), window, cx)
            });
        }

        // 画布内容：YAML 源码编辑器 / 键盘画板
        let content: Div = if self.stage_yaml {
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
            // 定位消费（校验行「源码」/面板定位）：选中键 token + 滚动
            if let Some(range) = self.yaml_reveal_pending.take() {
                self.yaml_editor
                    .update(cx, |e, cx| e.set_selected_range(range, cx));
            }
            let issues = self
                .validation
                .as_ref()
                .map(|v| (v.errors, v.warnings))
                .unwrap_or((0, 0));
            let title = format!(
                "{} · {} 行",
                self.project.meta.custom,
                self.project.custom_text.lines().count()
            );
            div().size_full().bg(canvas_bg(colors)).p(rems(0.75)).child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .rounded_lg()
                    .border_1()
                    .border_color(colors.border)
                    .bg(colors.background)
                    .shadow_md()
                    .child(
                        div()
                            .h(px(32.))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(rems(0.375))
                            .px(rems(0.75))
                            .border_b_1()
                            .border_color(colors.border)
                            .child(lucide(Lucide::FileCode, 14., colors.muted_foreground))
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(colors.foreground)
                                    .child(title),
                            )
                            .child(div().flex_1())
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
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .child("与表单双向同步"),
                            ),
                    )
                    .child(div().flex_1().overflow_hidden().child(
                        Editor::new(&self.yaml_editor).h(gpui_kit::DefiniteLength::Fraction(1.0)),
                    )),
            )
        } else {
            let sec_label = if self.stage_section.is_empty() {
                "qwerty".to_string()
            } else {
                self.stage_section.clone()
            };
            let (dw, dh) = device_dims(self.stage_device);
            let canvas = div()
                .relative()
                .flex_1()
                .w_full()
                .overflow_hidden()
                .bg(canvas_bg(colors))
                .child(div().size_full().p(px(28.)).child(self.preview.clone()))
                // 画板标签（Figma 画框名风格）
                .child(
                    div()
                        .absolute()
                        .top(rems(0.625))
                        .left(rems(0.75))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rems(0.25))
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(lucide(Lucide::Frame, 12., colors.muted_foreground))
                        .child(format!(
                            "{sec_label} · {0} · {dw:.0}×{dh:.0}",
                            device_label(self.stage_device)
                        )),
                )
                // 右下角浮动缩放条
                .child(self.render_canvas_zoom(colors, cx));
            // 输出区（模拟态上屏缓冲）+ 画布（纵向容器占满剩余空间）
            let mut wrap = div().flex_1().w_full().flex().flex_col();
            if self.mode == PreviewMode::Interactive && self.output_visible {
                let text = if self.stage_output.is_empty() {
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child("点按按键模拟上屏…")
                } else {
                    div()
                        .text_sm()
                        .text_color(colors.foreground)
                        .child(self.stage_output.clone())
                };
                let clear: Div = if self.stage_output.is_empty() {
                    div()
                } else {
                    let weak = weak.clone();
                    div().child(
                        div()
                            .id(gpui_kit::ElementId::from("stage-output-clear"))
                            .cursor_pointer()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .px(rems(0.375))
                            .py(rems(0.125))
                            .rounded_md()
                            .hover(|s| s.bg(colors.muted).text_color(colors.foreground))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                if let Some(this) = weak.upgrade() {
                                    this.update(cx, |t, cx| {
                                        t.preview.update(cx, |pv, cx| pv.clear_output(cx));
                                    });
                                }
                            })
                            .child("清空"),
                    )
                };
                wrap = wrap.child(
                    div()
                        .flex_1()
                        .w_full()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(rems(0.5))
                                .mx(rems(0.75))
                                .mt(rems(0.75))
                                .px(rems(0.75))
                                .py(rems(0.375))
                                .rounded_lg()
                                .bg(colors.background)
                                .border_1()
                                .border_color(colors.border)
                                .shadow_xs()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(colors.muted_foreground)
                                        .child("输出"),
                                )
                                .child(div().flex_1().overflow_hidden().child(text))
                                .child(clear),
                        )
                        .child(canvas),
                );
            } else {
                wrap = wrap.child(canvas);
            }
            wrap
        };

        // 顶栏：左标题/基座 + 右模式摘要/布局下拉
        let base_line = {
            let target = if self.target == "latest" {
                "最新".to_string()
            } else {
                self.target.clone()
            };
            match self.preview_base.as_deref() {
                Some(_b) if self.stage_yaml => format!("Xime {target}"),
                Some(b) if b == self.target || self.target == "latest" => {
                    format!("Xime {target} · 基座 {b}")
                }
                Some(b) => format!("Xime {target} · 基座 {b} · 降级近似"),
                None => format!("Xime {target}"),
            }
        };
        let current_title = if self.stage_yaml {
            "xime.custom.yaml".to_string()
        } else if self.stage_section.is_empty() {
            "qwerty".to_string()
        } else {
            self.stage_section.clone()
        };
        let mode_label = match self.mode {
            PreviewMode::Static => "静态",
            PreviewMode::Select => "选择",
            PreviewMode::Interactive => "模拟",
        };
        let header = div()
            .h(px(44.))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(rems(0.75))
            .px(rems(0.75))
            .bg(colors.background)
            .border_b_1()
            .border_color(colors.border)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.375))
                    .min_w_0()
                    .child(lucide(Lucide::LayoutGrid, 15., colors.muted_foreground))
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(colors.foreground)
                            .child("预览舞台"),
                    )
                    .child(lucide(Lucide::ChevronRight, 13., colors.muted_foreground))
                    .child(
                        div()
                            .text_sm()
                            .font_medium()
                            .text_color(colors.foreground)
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(current_title),
                    )
                    .child(
                        div()
                            .ml(rems(0.25))
                            .rounded_md()
                            .bg(colors.muted)
                            .px(rems(0.5))
                            .py(px(2.))
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(base_line),
                    ),
            )
            .child({
                // 键盘专属控件（明暗/预览态设备/布局段）仅键盘视图显示；
                // YAML 视图有自己的标题栏（文件名/格式化/错警），只留视图开关
                let mut row = div().flex().flex_row().items_center().gap(rems(0.5));
                if !self.stage_yaml {
                    row = row
                        .child(self.stage_dark_seg(colors, &weak))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(rems(0.25))
                                .rounded_md()
                                .bg(colors.muted)
                                .px(rems(0.5))
                                .py(px(3.))
                                .text_xs()
                                .text_color(colors.muted_foreground)
                                .child(div().size(px(6.)).rounded_full().bg(colors.primary))
                                .child(format!(
                                    "{mode_label} · {0}",
                                    device_label(self.stage_device)
                                )),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(colors.muted_foreground)
                                .child("布局"),
                        )
                        .child(
                            Select::new(&self.stage_view_select)
                                .id("stage-view-select")
                                .small()
                                .w(px(168.)),
                        );
                }
                // 源码视图开关（键盘画板 ⇄ YAML 编辑器）：不进下拉，直达
                row = row.child({
                    let w_src = weak.clone();
                    let seg =
                        |label: &'static str, on: bool, w: &gpui_kit::WeakEntity<Workspace>| {
                            let w = w.clone();
                            div()
                                .id(gpui_kit::ElementId::from(format!("stage-src-{label}")))
                                .cursor_pointer()
                                .text_xs()
                                .px(rems(0.5))
                                .py(px(2.))
                                .rounded_sm()
                                .when(on, |s| s.bg(colors.sidebar_accent.opacity(0.7)))
                                .text_color(if on {
                                    colors.foreground
                                } else {
                                    colors.muted_foreground
                                })
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    if let Some(this) = w.upgrade() {
                                        this.update(cx, |t, cx| {
                                            t.stage_yaml = label == "YAML";
                                            cx.notify();
                                        });
                                    }
                                })
                                .child(label)
                        };
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(2.))
                        .rounded_md()
                        .bg(colors.muted.opacity(0.6))
                        .p(px(2.))
                        .child(seg("键盘", !self.stage_yaml, &w_src))
                        .child(seg("YAML", self.stage_yaml, &w_src))
                });
                row
            });

        div()
            .size_full()
            .flex()
            .flex_1()
            .flex_col()
            .bg(canvas_bg(colors))
            .child(header)
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(content),
            )
    }

    /// 画布右下角浮动缩放条（适应 / 100% / 重置视图）。
    pub(super) fn render_canvas_zoom(
        &mut self,
        colors: &ThemeColor,
        cx: &mut Context<Self>,
    ) -> Div {
        let weak = cx.entity().downgrade();
        let mut bar = div()
            .absolute()
            .bottom(rems(0.75))
            .right(rems(0.75))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(2.))
            .p(px(2.))
            .rounded_lg()
            .bg(colors.background)
            .border_1()
            .border_color(colors.border)
            .shadow_md();
        for (i, label, active) in [
            (0usize, "适应", self.stage_zoom == PreviewZoom::Fit),
            (1usize, "100%", self.stage_zoom == PreviewZoom::Actual),
        ] {
            let w = weak.clone();
            let mut cell = div()
                .id(gpui_kit::ElementId::from(format!("zoom-bar-{i}")))
                .cursor_pointer()
                .h(px(24.))
                .px(rems(0.5))
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .text_xs()
                .font_medium()
                .hover(|s| s.bg(colors.muted))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if let Some(this) = w.upgrade() {
                        this.update(cx, |t, cx| t.apply_tool_pick(ToolPick::Zoom(i), cx));
                    }
                })
                .child(label);
            cell = if active {
                cell.bg(colors.accent).text_color(colors.accent_foreground)
            } else {
                cell.text_color(colors.muted_foreground)
            };
            bar = bar.child(cell);
        }
        let rw = weak.clone();
        bar = bar
            .child(div().w(px(1.)).h(px(16.)).bg(colors.border).mx(px(1.)))
            .child(
                div()
                    .id("zoom-bar-reset")
                    .cursor_pointer()
                    .size(px(24.))
                    .rounded_md()
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(|s| s.bg(colors.muted))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(this) = rw.upgrade() {
                            this.update(cx, |t, cx| {
                                t.preview.update(cx, |p, cx| p.reset_view(cx));
                                t.status = "视图已重置".into();
                                cx.notify();
                            });
                        }
                    })
                    .child(lucide(Lucide::RotateCcw, 14., colors.muted_foreground)),
            );
        bar
    }

    /// 右栏「预览设置」页签：Figma 属性面板风格（紧凑行 + 分段控件 + 下拉）。
    pub(super) fn render_preview_controls(
        &mut self,
        colors: &ThemeColor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let weak = cx.entity().downgrade();
        // 配色方案下拉同步（默认 + config color_schemes）
        let mut scheme_labels = vec!["默认".to_string()];
        scheme_labels.extend(self.scheme_options.iter().cloned());
        if self.scheme_select_items != scheme_labels {
            self.scheme_select_items = scheme_labels.clone();
            self.scheme_select
                .update(cx, |s, cx| s.set_items(scheme_labels.clone(), window, cx));
        }
        let sel_scheme = self
            .stage_scheme
            .as_ref()
            .and_then(|s| scheme_labels.iter().position(|l| l == s))
            .unwrap_or(0);
        let cur_scheme = self
            .scheme_select
            .read(cx)
            .selected_index(cx)
            .map(|p| p.row);
        if cur_scheme != Some(sel_scheme) {
            self.scheme_select.update(cx, |s, cx| {
                s.set_selected_index(Some(IndexPath::new(sel_scheme)), window, cx)
            });
        }

        let seg = move |id: &'static str,
                        options: Vec<(String, bool)>,
                        pick: fn(usize) -> ToolPick,
                        colors: &ThemeColor,
                        weak: &gpui_kit::WeakEntity<Workspace>| {
            let mut row = div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(2.))
                .p(px(2.))
                .w_full()
                .rounded_md()
                .bg(colors.muted);
            for (i, (label, active)) in options.into_iter().enumerate() {
                let w = weak.clone();
                let pk = pick(i);
                let mut cell = div()
                    .id(gpui_kit::ElementId::from(format!("pc-{id}-{i}")))
                    .cursor_pointer()
                    .flex_1()
                    .h(px(24.))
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
                        if let Some(this) = w.upgrade() {
                            this.update(cx, |t, cx| t.apply_tool_pick(pk.clone(), cx));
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
        };
        let row = |label: &'static str, control: Div| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(rems(0.5))
                .py(px(4.))
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(label),
                )
                .child(div().w(px(176.)).flex_shrink_0().child(control))
        };
        let section = |title: &'static str, body: Div| {
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .px(rems(0.75))
                .py(rems(0.625))
                .border_b_1()
                .border_color(colors.border)
                .child(
                    div()
                        .pb(px(4.))
                        .text_xs()
                        .font_semibold()
                        .text_color(colors.foreground.opacity(0.78))
                        .child(title),
                )
                .child(body)
        };

        let dev_opts = vec![
            (
                "竖屏".to_string(),
                self.stage_device == DeviceProfile::PhonePortrait,
            ),
            (
                "横屏".to_string(),
                self.stage_device == DeviceProfile::PhoneLandscape,
            ),
            (
                "平板".to_string(),
                self.stage_device == DeviceProfile::Tablet,
            ),
        ];
        let dark_opts = vec![
            (
                "系统".to_string(),
                self.stage_dark == DarkMode::FollowSystem,
            ),
            ("浅色".to_string(), self.stage_dark == DarkMode::Light),
            ("深色".to_string(), self.stage_dark == DarkMode::Dark),
        ];
        let zoom_opts = vec![
            ("适应".to_string(), self.stage_zoom == PreviewZoom::Fit),
            ("100%".to_string(), self.stage_zoom == PreviewZoom::Actual),
        ];
        let fit_opts = vec![
            ("键盘".to_string(), self.fit == PreviewFit::Keyboard),
            ("设备".to_string(), self.fit == PreviewFit::Device),
        ];
        let backdrop_opts = vec![
            (
                "无".to_string(),
                self.stage_backdrop == PreviewBackdrop::None,
            ),
            (
                "暖色".to_string(),
                self.stage_backdrop == PreviewBackdrop::Warm,
            ),
            (
                "冷色".to_string(),
                self.stage_backdrop == PreviewBackdrop::Cool,
            ),
            (
                "夜色".to_string(),
                self.stage_backdrop == PreviewBackdrop::Night,
            ),
        ];

        let output_weak = weak.clone();
        let output_switch = Switch::new("preview-output")
            .checked(self.output_visible)
            .small()
            .on_change(move |checked, _, cx| {
                if let Some(this) = output_weak.upgrade() {
                    this.update(cx, |t, cx| {
                        t.output_visible = *checked;
                        t.status = if t.output_visible {
                            "输出区:显示".into()
                        } else {
                            "输出区:隐藏".into()
                        };
                        cx.notify();
                    });
                }
            });

        let reset_weak = weak.clone();
        let reset = Button::new("preview-reset-view")
            .outline()
            .small()
            .icon(lucide(Lucide::RotateCcw, 14., colors.foreground))
            .label("重置缩放 / 平移")
            .on_click(move |_, _, cx| {
                if let Some(this) = reset_weak.upgrade() {
                    this.update(cx, |t, cx| {
                        t.preview.update(cx, |p, cx| p.reset_view(cx));
                        t.status = "视图已重置".into();
                        cx.notify();
                    });
                }
            });

        let body = div()
            .flex()
            .flex_col()
            .child(section(
                "输出",
                div().flex().flex_col().gap(px(2.)).child(row(
                    "显示输出区",
                    div().flex().justify_end().child(output_switch),
                )),
            ))
            .child(section(
                "设备与外观",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(row(
                        "设备",
                        seg("dev", dev_opts, ToolPick::Device, colors, &weak),
                    ))
                    .child(row(
                        "明暗",
                        seg("dark", dark_opts, ToolPick::Dark, colors, &weak),
                    ))
                    .child(row(
                        "配色方案",
                        div().child(
                            Select::new(&self.scheme_select)
                                .id("preview-scheme")
                                .small()
                                .w_full(),
                        ),
                    ))
                    .child(row(
                        "候选栏",
                        seg(
                            "cand",
                            vec![
                                ("示例".to_string(), !self.stage_cand_idle),
                                ("空闲".to_string(), self.stage_cand_idle),
                            ],
                            ToolPick::CandIdle,
                            colors,
                            &weak,
                        ),
                    )),
            ))
            .child(section(
                "画布",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(row(
                        "缩放",
                        seg("zoom", zoom_opts, ToolPick::Zoom, colors, &weak),
                    ))
                    .child(row(
                        "取景",
                        seg("fit", fit_opts, ToolPick::Fit, colors, &weak),
                    ))
                    .child(row(
                        "玻璃背景",
                        seg("backdrop", backdrop_opts, ToolPick::Backdrop, colors, &weak),
                    ))
                    .child(div().pt(rems(0.5)).child(div().w_full().child(reset))),
            ));
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(div().flex_1().overflow_y_scrollbar().child(body))
    }

    /// 舞台工具条选择落点。
    /// 舞台头明暗快速切换：浅色/深色两态分段（「跟随系统」留在预览工具的明暗段）。
    fn stage_dark_seg(&self, colors: &ThemeColor, weak: &gpui_kit::WeakEntity<Workspace>) -> Div {
        let seg = |label: &'static str, icon: Lucide, on: bool, pick: DarkMode| {
            let w = weak.clone();
            div()
                .id(gpui_kit::ElementId::from(format!("stage-dark-{pick:?}")))
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(4.))
                .px(rems(0.375))
                .py(px(2.))
                .rounded_sm()
                .bg(if on {
                    colors.background
                } else {
                    colors.background.opacity(0.)
                })
                .text_xs()
                .text_color(if on {
                    colors.foreground
                } else {
                    colors.muted_foreground
                })
                .child(lucide(
                    icon,
                    12.,
                    if on {
                        colors.foreground
                    } else {
                        colors.muted_foreground
                    },
                ))
                .child(label)
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if let Some(t) = w.upgrade() {
                        t.update(cx, |t, cx| {
                            t.stage_dark = pick;
                            t.sync_preview(cx);
                        });
                    }
                })
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(2.))
            .rounded_md()
            .bg(colors.muted)
            .p(px(2.))
            .child(seg(
                "浅色",
                Lucide::Sun,
                self.stage_dark == DarkMode::Light,
                DarkMode::Light,
            ))
            .child(seg(
                "深色",
                Lucide::Moon,
                self.stage_dark == DarkMode::Dark,
                DarkMode::Dark,
            ))
    }

    pub(super) fn apply_tool_pick(&mut self, pick: ToolPick, cx: &mut Context<Self>) {
        match pick {
            ToolPick::Device(i) => {
                self.stage_device = match i {
                    1 => DeviceProfile::PhoneLandscape,
                    2 => DeviceProfile::Tablet,
                    _ => DeviceProfile::PhonePortrait,
                };
                self.status = format!(
                    "设备:{0}（保存随 project.toml）",
                    device_label(self.stage_device)
                )
                .into();
                self.sync_preview(cx);
            }
            ToolPick::Dark(i) => {
                self.stage_dark = match i {
                    1 => DarkMode::Light,
                    2 => DarkMode::Dark,
                    _ => DarkMode::FollowSystem,
                };
                self.status = "明暗切换".into();
                self.sync_preview(cx);
            }
            ToolPick::Zoom(i) => {
                self.stage_zoom = match i {
                    1 => PreviewZoom::Actual,
                    _ => PreviewZoom::Fit,
                };
                self.status = "缩放切换".into();
                self.sync_preview(cx);
            }
            ToolPick::Scheme(i) => {
                self.stage_scheme = if i == 0 {
                    None
                } else {
                    self.scheme_options.get(i - 1).cloned()
                };
                self.status = match &self.stage_scheme {
                    Some(s) => format!("配色方案:{s}"),
                    None => "配色方案:默认".into(),
                }
                .into();
                self.sync_preview(cx);
            }
            ToolPick::Backdrop(i) => {
                self.stage_backdrop = match i {
                    1 => PreviewBackdrop::Warm,
                    2 => PreviewBackdrop::Cool,
                    3 => PreviewBackdrop::Night,
                    _ => PreviewBackdrop::None,
                };
                self.status = format!(
                    "玻璃 backdrop:{}",
                    match self.stage_backdrop {
                        PreviewBackdrop::None => "无",
                        PreviewBackdrop::Warm => "暖色",
                        PreviewBackdrop::Cool => "冷色",
                        PreviewBackdrop::Night => "夜色",
                    }
                )
                .into();
                self.sync_preview(cx);
            }
            ToolPick::Fit(i) => {
                self.fit = if i == 1 {
                    PreviewFit::Device
                } else {
                    PreviewFit::Keyboard
                };
                self.status = if self.fit == PreviewFit::Device {
                    "取景:设备框".into()
                } else {
                    "取景:键盘裁切".into()
                };
                self.sync_preview(cx);
            }
            ToolPick::CandIdle(i) => {
                self.stage_cand_idle = i == 1;
                self.status = if self.stage_cand_idle {
                    "候选栏:空闲态".into()
                } else {
                    "候选栏:示例".into()
                };
                self.sync_preview(cx);
            }
            ToolPick::OutputToggle => {
                self.output_visible = !self.output_visible;
                self.status = if self.output_visible {
                    "输出区:显示".into()
                } else {
                    "输出区:隐藏".into()
                };
            }
        }
        cx.notify();
    }
}
