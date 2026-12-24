//! 预览舞台：渲染/工具条/输出区 + 工具条选择落点 + 预览模式切换。

use super::*;

impl Workspace {
    /// 舞台标题：当前目标版本 + 基座（降级近似提示）。
    pub(super) fn stage_title(&self) -> String {
        let target = if self.target == "latest" {
            "最新".to_string()
        } else {
            self.target.clone()
        };
        let base = self.preview_base.as_deref();
        match base {
            // 目标 = 基座：无降级；目标固定且基座不同：近似提示
            Some(b) if *b == self.target || self.target == "latest" => {
                format!("预览舞台 · Xime {target}（基座 {b}）")
            }
            Some(b) => format!("预览舞台 · Xime {target}（基座 {b} · 降级近似）"),
            None => "预览舞台（KeyboardPreview）".into(),
        }
    }

    /// 舞台：顶部工具条（模式 Segmented）+ 预览区。
    /// 舞台：视图 tabs（键盘 section 页 + YAML）+ 内容区。
    /// 模式/取景 Segmented 已撤（固定键盘裁切；模式随视图菜单）。
    pub(super) fn render_stage(&mut self, colors: &ThemeColor, cx: &mut Context<Self>) -> Div {
        let weak = cx.entity().downgrade();
        // 视图列表：键盘页（无 section 时单页 qwerty）+ YAML
        let mut views: Vec<(String, bool)> = if self.sections.is_empty() {
            vec![("qwerty".to_string(), !self.stage_yaml)]
        } else {
            self.sections
                .iter()
                .map(|s| (s.clone(), !self.stage_yaml && self.stage_section == *s))
                .collect()
        };
        views.push(("YAML".to_string(), self.stage_yaml));
        let selected = views.iter().position(|(_, a)| *a).unwrap_or(0);
        let seg = TabBar::new("stage-views")
            .segmented()
            .selected_index(selected)
            .children(views.into_iter().enumerate().map(|(i, (label, _))| {
                let weak = weak.clone();
                let is_yaml = label == "YAML";
                let tab_label = label.clone();
                Tab::new().label(label).on_click(move |_, _, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| {
                            if is_yaml {
                                t.stage_yaml = true;
                            } else {
                                t.stage_yaml = false;
                                if t.stage_section != tab_label {
                                    t.stage_section = tab_label.clone();
                                    t.sync_preview(cx);
                                }
                            }
                            cx.notify();
                        });
                    }
                    let _ = i;
                })
            }));
        let content: Div = if self.stage_yaml {
            div().size_full().flex().overflow_hidden().child(
                div().size_full().overflow_y_scrollbar().p(rems(1.)).child(
                    div()
                        .font_family("Menlo")
                        .text_sm()
                        .text_color(colors.foreground)
                        .child(self.project.custom_text.clone()),
                ),
            )
        } else {
            // 输出区（模拟态上屏缓冲）+ 舞台
            let strip: Div = if self.mode == PreviewMode::Interactive && self.output_visible {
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
                    let btn = div()
                        .id(gpui_kit::ElementId::from("stage-output-clear"))
                        .cursor_pointer()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .px(rems(0.375))
                        .rounded_md()
                        .hover(|s| s.text_color(colors.foreground))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            if let Some(this) = weak.upgrade() {
                                this.update(cx, |t, cx| {
                                    t.preview.update(cx, |pv, cx| pv.clear_output(cx));
                                });
                            }
                        })
                        .child("✕ 清空");
                    div().child(btn) // Stateful<Div> 包回 Div
                };
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.5))
                    .px(rems(0.75))
                    .py(rems(0.375))
                    .border_b_1()
                    .border_color(colors.border)
                    .child(div().flex_1().overflow_hidden().child(text))
                    .child(clear)
            } else {
                div()
            };
            div()
                .flex_1()
                .w_full()
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(strip)
                .child(
                    div()
                        .flex_1()
                        .w_full()
                        .flex()
                        .overflow_hidden()
                        .child(self.preview.clone()),
                )
        };
        let toolbar = if self.stage_yaml {
            None
        } else {
            Some(self.stage_toolbar(colors, cx))
        };
        let mut root = div()
            .size_full()
            .flex()
            .flex_1()
            .flex_col()
            .bg(colors.background)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(rems(0.75))
                    .py(rems(0.5))
                    .child(div().text_xs().text_color(colors.muted_foreground).child(
                        if self.stage_yaml {
                            "YAML（xime.custom.yaml）".to_string()
                        } else {
                            self.stage_title()
                        },
                    ))
                    .child(seg),
            );
        if let Some(tb) = toolbar {
            root = root.child(tb);
        }
        root.child(
            div()
                .flex_1()
                .w_full()
                .flex()
                .overflow_hidden()
                .child(content),
        )
    }

    /// 舞台工具条：设备 / 明暗 / 方案试看 / 缩放 / 输出区开关。
    pub(super) fn stage_toolbar(&mut self, colors: &ThemeColor, cx: &mut Context<Self>) -> Div {
        let weak = cx.entity().downgrade();
        // 单选按钮组工厂（label + active；点击 → apply_tool_pick）
        let group = {
            move |id: &'static str,
                  options: Vec<(String, bool)>,
                  pick: fn(usize) -> ToolPick,
                  colors: &ThemeColor,
                  weak: &gpui_kit::WeakEntity<Workspace>| {
                let mut row = div().flex().flex_row().items_center().gap(rems(0.125));
                for (i, (label, active)) in options.into_iter().enumerate() {
                    let w = weak.clone();
                    let pk = pick(i);
                    let mut cell = div()
                        .id(gpui_kit::ElementId::from(format!("tool-{id}-{i}")))
                        .cursor_pointer()
                        .text_xs()
                        .px(rems(0.375))
                        .py(rems(0.125))
                        .rounded_md()
                        .hover(|s| s.text_color(colors.foreground))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            if let Some(this) = w.upgrade() {
                                this.update(cx, |t, cx| t.apply_tool_pick(pk.clone(), cx));
                            }
                        })
                        .child(label);
                    cell = if active {
                        cell.bg(colors.accent.opacity(0.18))
                            .text_color(colors.foreground)
                    } else {
                        cell.text_color(colors.muted_foreground)
                    };
                    row = row.child(cell);
                }
                row
            }
        };
        let weak_ref = &weak;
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
        let mut scheme_opts = vec![("默认".to_string(), self.stage_scheme.is_none())];
        for name in &self.scheme_options {
            scheme_opts.push((name.clone(), self.stage_scheme.as_deref() == Some(name)));
        }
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
                "无背景".to_string(),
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
        let mode_label = match self.mode {
            PreviewMode::Static => "静态",
            PreviewMode::Select => "选择",
            PreviewMode::Interactive => "模拟",
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(rems(0.75))
            .px(rems(0.75))
            .py(rems(0.25))
            .border_b_1()
            .border_color(colors.border)
            .child(group("dev", dev_opts, ToolPick::Device, colors, weak_ref))
            .child(group("dark", dark_opts, ToolPick::Dark, colors, weak_ref))
            .child(group(
                "scheme",
                scheme_opts,
                ToolPick::Scheme,
                colors,
                weak_ref,
            ))
            .child(group("zoom", zoom_opts, ToolPick::Zoom, colors, weak_ref))
            .child(group(
                "backdrop",
                backdrop_opts,
                ToolPick::Backdrop,
                colors,
                weak_ref,
            ))
            .child(group("fit", fit_opts, ToolPick::Fit, colors, weak_ref))
            .child(group(
                "output",
                vec![("输出区".to_string(), self.output_visible)],
                |_| ToolPick::OutputToggle,
                colors,
                weak_ref,
            ))
            .child({
                // ⟲ 重置视图（缩放/平移回 fit 基准）
                let weak = weak.clone();
                let btn = div()
                    .id(gpui_kit::ElementId::from("tool-reset-view"))
                    .cursor_pointer()
                    .text_xs()
                    .px(rems(0.375))
                    .py(rems(0.125))
                    .rounded_md()
                    .text_color(colors.muted_foreground)
                    .hover(|s| s.text_color(colors.foreground))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(this) = weak.upgrade() {
                            this.update(cx, |t, cx| {
                                t.preview.update(cx, |p, cx| p.reset_view(cx));
                                t.status = "视图已重置".into();
                                cx.notify();
                            });
                        }
                    })
                    .child("⟲ 重置");
                div().child(btn)
            })
            .child(div().flex_1())
            .child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(format!(
                        "模式 {mode_label} · {0}",
                        device_label(self.stage_device)
                    )),
            )
    }
    /// 舞台工具条选择落点。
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

    /// 预览模式切换（视图菜单；舞台不再放模式 Segmented）。
    pub(super) fn set_mode(&mut self, mode: PreviewMode, cx: &mut Context<Self>) {
        self.mode = mode;
        let label = match mode {
            PreviewMode::Static => "静态",
            PreviewMode::Select => "选择",
            PreviewMode::Interactive => "模拟",
        };
        self.status = format!("预览模式:{label}").into();
        let pv = self.preview.clone();
        let props = pv.update(cx, |p, cx| {
            let mut props = p.props().clone();
            props.mode = mode;
            p.set_props(props.clone(), cx);
            props
        });
        if let Some(w) = self.preview_win.as_ref().and_then(|w| w.upgrade()) {
            w.update(cx, |root, cx| {
                let pv = root.preview.clone();
                pv.update(cx, |p, cx| p.set_props(props, cx));
            });
        }
        cx.notify();
    }
}
