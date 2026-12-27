//! 覆盖层对话框：关于/快捷键/未保存恢复/设置/命令面板/未保存确认。

use super::*;

impl Workspace {
    /// 关于对话框：版本/目录规模/引用完整性/目标解析。
    pub(super) fn render_about(&mut self, colors: &ThemeColor, cx: &mut Context<Self>) -> Div {
        let weak = cx.entity().downgrade();
        let catalog = Catalog::builtin();
        let integrity = catalog.check_integrity();
        let resolve = catalog.resolve(&self.target);
        let row = |k: &'static str, v: String| {
            div()
                .flex()
                .flex_row()
                .justify_between()
                .gap(rems(1.))
                .child(div().text_xs().text_color(colors.muted_foreground).child(k))
                .child(div().text_xs().child(v))
        };
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui_kit::black().opacity(scrim_opacity()))
            .on_mouse_down(MouseButton::Left, {
                let weak_bg = weak.clone();
                move |_, _, cx| {
                    if let Some(this) = weak_bg.upgrade() {
                        this.update(cx, |t, cx| {
                            t.close_overlay(OverlayKind::About);
                            cx.notify();
                        });
                    }
                }
            })
            .child(
                div()
                    .w(px(420.))
                    .flex()
                    .flex_col()
                    .gap(rems(0.75))
                    .p(rems(1.25))
                    .rounded_xl()
                    .shadow_lg()
                    .bg(colors.background)
                    .border_1()
                    .border_color(colors.border)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(dialog_header(
                        colors,
                        "关于 Xime Config Generator",
                        "Xime 输入法配置可视化编辑器 · 纯 Rust 共享核心 + GPUI",
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(rems(0.25))
                            .child(row("应用版本", env!("CARGO_PKG_VERSION").to_string())),
                    )
                    .child(div().flex().flex_col().gap(rems(0.25)).child(row(
                        "版本目录",
                        format!(
                            "{} 版本 · {} 特性",
                            catalog.versions.len(),
                            catalog.features.len()
                        ),
                    )))
                    .child(div().flex().flex_col().gap(rems(0.25)).child(row(
                        "引用完整性",
                        if integrity.is_empty() {
                            "✓ 通过".into()
                        } else {
                            format!("{} 处问题", integrity.len())
                        },
                    )))
                    .child(div().flex().flex_col().gap(rems(0.25)).child(row(
                        "目标版本",
                        format!(
                                "{}{}",
                                resolve.requested,
                                resolve
                                    .approximated_from
                                    .map(|f| format!("（近似自 {f}）"))
                                    .unwrap_or_default(),
                            ),
                    )))
                    .child(div().pt(rems(0.25)).flex().justify_end().child({
                        let weak_c = weak.clone();
                        Button::new("about-close").label("完成").small().on_click(
                            move |_, _, cx| {
                                if let Some(this) = weak_c.upgrade() {
                                    this.update(cx, |t, cx| {
                                        t.close_overlay(OverlayKind::About);
                                        cx.notify();
                                    });
                                }
                            },
                        )
                    })),
            )
    }

    /// 快捷键帮助（⌘/）：静态表与 `menu.rs` 绑定同源。
    pub(super) fn render_shortcuts(&mut self, colors: &ThemeColor, cx: &mut Context<Self>) -> Div {
        let weak = cx.entity().downgrade();
        let table = [
            ("⌘N", "新建工程"),
            ("⌘O", "打开工程…"),
            ("⌘S", "保存"),
            ("⇧⌘S", "另存为…"),
            ("⌘I", "导入…"),
            ("⌘E", "导出 YAML…"),
            ("⇧⌘E", "导出 .xly…"),
            ("⌘⇧T", "模板库"),
            ("⌘Z", "撤销"),
            ("⇧⌘Z", "重做"),
            ("⌘P", "命令面板"),
            ("⌘⇧P", "独立预览窗口"),
            ("⌘1/2/3", "设备：竖屏/横屏/平板"),
            ("⇧⌘D", "舞台明暗循环"),
            ("⇧⌘M", "预览模式循环"),
            ("⌘,", "设置…"),
            ("⌘/", "键盘快捷键"),
            ("⌘Q", "退出"),
            ("↑ ↓", "面板/列表移动"),
            ("Enter", "执行选中"),
            ("Esc", "关闭覆盖层"),
            ("双指滚动", "舞台平移"),
            ("⌘ 滚动/捏合", "舞台缩放"),
        ];
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui_kit::black().opacity(scrim_opacity()))
            .on_mouse_down(MouseButton::Left, {
                let weak_bg = weak.clone();
                move |_, _, cx| {
                    if let Some(this) = weak_bg.upgrade() {
                        this.update(cx, |t, cx| {
                            t.close_overlay(OverlayKind::Shortcuts);
                            cx.notify();
                        });
                    }
                }
            })
            .child(
                div()
                    .w(px(440.))
                    .flex()
                    .flex_col()
                    .gap(rems(0.75))
                    .p(rems(1.25))
                    .rounded_xl()
                    .shadow_lg()
                    .bg(colors.background)
                    .border_1()
                    .border_color(colors.border)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(dialog_header(
                        colors,
                        "键盘快捷键",
                        "与原生菜单绑定同源（macOS）",
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(rems(0.25))
                            .children(table.into_iter().map(|(key, desc)| {
                                div()
                                    .flex()
                                    .flex_row()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(colors.muted_foreground)
                                            .child(desc),
                                    )
                                    .child(div().text_xs().child(key))
                            })),
                    )
                    .child(div().pt(rems(0.25)).flex().justify_end().child({
                        let weak_c = weak.clone();
                        Button::new("sc-close")
                            .label("完成")
                            .small()
                            .on_click(move |_, _, cx| {
                                if let Some(this) = weak_c.upgrade() {
                                    this.update(cx, |t, cx| {
                                        t.close_overlay(OverlayKind::Shortcuts);
                                        cx.notify();
                                    });
                                }
                            })
                    })),
            )
    }

    /// 恢复卡片：上次退出未保存的缓冲区（恢复回编辑器 / 丢弃）。
    pub(super) fn render_recovery(&self, colors: &ThemeColor, cx: &mut Context<Self>) -> Div {
        let weak = cx.entity().downgrade();
        let Some((dir, text)) = self.recovery.as_ref() else {
            return div();
        };
        let from = dir
            .as_deref()
            .and_then(|d| d.file_name())
            .map(|f| f.to_string_lossy().to_string())
            .unwrap_or_else(|| "未命名工程".into());
        let msg = format!(
            "发现上次未保存的修改（{from} · {}）。恢复到编辑器？",
            format_bytes(text.len() as u64)
        );
        let discard = {
            let weak = weak.clone();
            Button::new("rec-discard")
                .label("丢弃")
                .small()
                .ghost()
                .on_click(move |_, _, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| t.discard_recovery(cx));
                    }
                })
        };
        let restore = {
            let weak = weak.clone();
            Button::new("rec-restore")
                .label("恢复")
                .small()
                .on_click(move |_, _, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| t.restore_recovery(cx));
                    }
                })
        };
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui_kit::black().opacity(scrim_opacity()))
            .child(
                div()
                    .w(px(380.))
                    .flex()
                    .flex_col()
                    .gap(rems(0.5))
                    .p(rems(1.25))
                    .rounded_xl()
                    .shadow_lg()
                    .bg(colors.background)
                    .border_1()
                    .border_color(colors.border)
                    .child(dialog_header(colors, "缓冲区恢复", ""))
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(msg),
                    )
                    .child(
                        div()
                            .pt(rems(0.5))
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(rems(0.5))
                            .child(discard)
                            .child(restore),
                    ),
            )
    }

    /// 设置对话框（⌘,）：外观 / 基础字号 / 等宽字号 / UI 字。改动即生效即持久化。
    pub(super) fn render_settings(&mut self, colors: &ThemeColor, cx: &mut Context<Self>) -> Div {
        let weak = cx.entity().downgrade();
        let app_sel = match self.settings.appearance.as_str() {
            "dark" => 1,
            "system" => 2,
            _ => 0,
        };
        let opt_row = |title: &'static str, seg: Div| {
            div()
                .flex()
                .flex_col()
                .gap(rems(0.25))
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(title),
                )
                .child(div().self_stretch().child(seg))
        };
        let row_appearance = opt_row(
            "外观（系统 = 打开时跟随系统外观）",
            Self::settings_seg(
                &weak,
                "settings-appearance",
                &["浅色", "深色", "系统"],
                app_sel,
                pick_appearance,
            ),
        );
        let row_font = opt_row(
            "基础字号",
            Self::settings_seg(
                &weak,
                "settings-font",
                &["13", "14", "16", "18"],
                [13u32, 14, 16, 18]
                    .iter()
                    .position(|&v| v == self.settings.font_size)
                    .unwrap_or(1),
                pick_font_size,
            ),
        );
        let row_device = opt_row(
            "默认设备（新建/启动舞台）",
            Self::settings_seg(
                &weak,
                "settings-device",
                &["手机竖屏", "手机横屏", "平板"],
                ["phone-portrait", "phone-landscape", "tablet"]
                    .iter()
                    .position(|&v| v == self.settings.default_device)
                    .unwrap_or(0),
                pick_default_device,
            ),
        );
        let row_font_ui = {
            div()
                .flex()
                .flex_col()
                .gap(rems(0.25))
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child("界面字体"),
                )
                .child(
                    div().self_stretch().child(
                        Select::new(&self.settings_font)
                            .id("settings-ui-font")
                            .w(px(220.)),
                    ),
                )
        };
        let row_mono = opt_row(
            "等宽字号（YAML 视图）",
            Self::settings_seg(
                &weak,
                "settings-mono",
                &["11", "12", "13", "14"],
                [11u32, 12, 13, 14]
                    .iter()
                    .position(|&v| v == self.settings.mono_font_size)
                    .unwrap_or(2),
                pick_mono_font_size,
            ),
        );
        let row_template_source = {
            let weak_sync = weak.clone();
            div()
                .flex()
                .flex_col()
                .gap(rems(0.25))
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child("模板源（远端索引 URL 或本地路径）"),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rems(0.5))
                        .child(
                            div().flex_1().child(
                                Input::new(&self.template_source_input)
                                    .id("settings-template-source")
                                    .cleanable(true),
                            ),
                        )
                        .child(
                            Button::new("settings-template-sync")
                                .label(if self.template_sync_busy {
                                    "同步中…"
                                } else {
                                    "同步模板索引"
                                })
                                .small()
                                .on_click(move |_, _, cx| {
                                    if let Some(this) = weak_sync.upgrade() {
                                        this.update(cx, |t, cx| t.sync_template_index(cx));
                                    }
                                }),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(self.template_sync_status.clone()),
                )
        };
        let close = {
            let weak_c = weak.clone();
            Button::new("settings-close")
                .label("完成")
                .small()
                .on_click(move |_, _, cx| {
                    if let Some(this) = weak_c.upgrade() {
                        this.update(cx, |t, cx| {
                            t.close_overlay(OverlayKind::Settings);
                            cx.notify();
                        });
                    }
                })
        };
        div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .bg(gpui_kit::black().opacity(scrim_opacity()))
            .on_mouse_down(MouseButton::Left, {
                let weak_bg = weak.clone();
                move |_, _, cx| {
                    if let Some(this) = weak_bg.upgrade() {
                        this.update(cx, |t, cx| {
                            t.close_overlay(OverlayKind::Settings);
                            cx.notify();
                        });
                    }
                }
            })
            .child(
                div()
                    .w(px(520.))
                    .flex()
                    .flex_col()
                    .gap(rems(1.))
                    .p(rems(1.25))
                    .rounded_xl()
                    .shadow_lg()
                    .bg(colors.background)
                    .border_1()
                    .border_color(colors.border)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(dialog_header(colors, "设置", "外观与字号立即生效并持久化"))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(rems(0.75))
                            .child(settings_group_label(colors, "预览与设备"))
                            .child(row_device)
                            .child(row_appearance),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(rems(0.75))
                            .child(settings_group_label(colors, "界面文本"))
                            .child(row_font)
                            .child(row_mono)
                            .child(row_font_ui),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(rems(0.75))
                            .child(settings_group_label(colors, "模板源"))
                            .child(row_template_source),
                    )
                    .child(div().flex().justify_end().child(close)),
            )
    }

    /// 同步远端模板索引（后台拉取 → 本地缓存 → 刷新设置状态）。
    pub(super) fn sync_template_index(&mut self, cx: &mut Context<Self>) {
        if self.template_sync_busy {
            return;
        }
        let source = self
            .template_source_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if source.is_empty() {
            self.template_sync_status = "模板源不能为空".into();
            cx.notify();
            return;
        }
        self.settings.template_source = source.clone();
        settings_save(&self.settings);
        self.template_sync_busy = true;
        self.template_sync_status = format!("同步中：{source}").into();
        cx.notify();
        let weak = cx.entity().downgrade();
        let (tx, rx) = futures::channel::oneshot::channel();
        cx.background_spawn(async move {
            let res = xime_layouts::remote::load_index_text(&source).and_then(|text| {
                let idx = xime_layouts::remote::parse_remote_index_yaml(&text)?;
                Ok::<_, String>((text, idx))
            });
            let _ = tx.send(res);
        })
        .detach();
        gpui_kit::App::spawn(cx, async move |cx| {
            if let Ok(res) = rx.await {
                cx.update(|cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| {
                            t.template_sync_busy = false;
                            match res {
                                Ok((text, idx)) => {
                                    crate::state::template_index_cache_write(&text);
                                    let remote = idx.layouts.len();
                                    t.template_sync_status = format!(
                                        "已同步 {remote} 个远端模板{}",
                                        if idx.updated_at.is_empty() {
                                            String::new()
                                        } else {
                                            format!("（更新于 {}）", idx.updated_at)
                                        }
                                    )
                                    .into();
                                }
                                Err(e) => {
                                    t.template_sync_status = format!("同步失败：{e}").into();
                                }
                            }
                            cx.notify();
                        });
                    }
                });
            }
        })
        .detach();
    }

    /// 设置分段选择行（外观/字号共用）：点击 → `pick` 写设置 → 生效 + 持久化。
    pub(super) fn settings_seg(
        weak: &gpui_kit::WeakEntity<Workspace>,
        id: &'static str,
        labels: &[&'static str],
        sel: usize,
        pick: fn(usize, &mut AppSettings),
    ) -> Div {
        let mut seg = TabBar::new(id)
            .segmented()
            .selected_index(sel.min(labels.len().saturating_sub(1)));
        for (i, label) in labels.iter().enumerate() {
            let weak_t = weak.clone();
            seg = seg.child(Tab::new().label(*label).on_click(move |_, _, cx| {
                if let Some(this) = weak_t.upgrade() {
                    this.update(cx, |t, cx| {
                        pick(i, &mut t.settings);
                        t.change_settings(cx);
                    });
                }
            }));
        }
        div().child(seg)
    }

    /// 命令面板覆盖层（⌘P）：输入过滤 + 点击/Enter 执行、↑↓ 移动、Esc 关闭。
    pub(super) fn render_palette(&mut self, colors: &ThemeColor, cx: &mut Context<Self>) -> Div {
        let weak = cx.entity().downgrade();
        let list = self.palette_matches(cx);
        let sel = self.palette_selected.min(list.len().saturating_sub(1));
        let rows: Div =
            div()
                .flex()
                .flex_col()
                .gap(rems(0.125))
                .children(list.iter().enumerate().map(|(i, (sec, label, cmd))| {
                    let weak_row = weak.clone();
                    let cmd = *cmd; // Copy 进闭包（否则借 list 活不过函数）
                    let active = i == sel;
                    div()
                        .id(gpui_kit::ElementId::from(format!("pal-{i}")))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rems(0.5))
                        .px(rems(0.75))
                        .py(rems(0.375))
                        .rounded_md()
                        .cursor_pointer()
                        .bg(if active {
                            colors.sidebar_accent.opacity(0.6)
                        } else {
                            colors.sidebar.opacity(0.0)
                        })
                        .hover(|s| s.bg(colors.sidebar_accent.opacity(0.4)))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            if let Some(this) = weak_row.upgrade() {
                                this.update(cx, |t, cx| t.palette_exec(cmd, cx));
                            }
                        })
                        .child(
                            div()
                                .text_xs()
                                .text_color(colors.muted_foreground)
                                .w(rems(3.))
                                .child(*sec),
                        )
                        .child(div().text_sm().child(*label))
                }));
        let empty = list.is_empty();
        let count = list.len();
        let body: Div = if empty {
            div()
                .p(rems(1.))
                .text_sm()
                .text_color(colors.muted_foreground)
                .child("无匹配命令")
        } else {
            div().size_full().flex().overflow_hidden().child(
                div()
                    .size_full()
                    .overflow_y_scrollbar()
                    .p(rems(0.5))
                    .child(rows),
            )
        };
        // 高度随结果数收缩（少结果不撑 360 空壳）
        let body_h = (count as f32 * 32. + 16.).clamp(96., 360.);
        let weak_keys = weak.clone();
        div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .pt(rems(3.))
            .bg(gpui_kit::black().opacity(scrim_opacity()))
            .on_mouse_down(MouseButton::Left, {
                let weak_bg = weak.clone();
                move |_, _, cx| {
                    // 点背景关闭（卡片内 stop_propagation）
                    if let Some(this) = weak_bg.upgrade() {
                        this.update(cx, |t, cx| {
                            t.close_overlay(OverlayKind::Palette);
                            cx.notify();
                        });
                    }
                }
            })
            .child(
                div()
                    .id("palette-card")
                    .w(px(560.))
                    .rounded_xl()
                    .shadow_lg()
                    .bg(colors.background)
                    .border_1()
                    .border_color(colors.border)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_key_down(move |ev, _, cx| {
                        let dir: i32 = if ev.keystroke.key == "arrow-up" || ev.keystroke.key == "up"
                        {
                            -1
                        } else if ev.keystroke.key == "arrow-down" || ev.keystroke.key == "down" {
                            1
                        } else {
                            return;
                        };
                        if let Some(this) = weak_keys.upgrade() {
                            this.update(cx, |t, cx| {
                                let n = t.palette_matches(cx).len() as i32;
                                let cur = t.palette_selected as i32;
                                t.palette_selected = (cur + dir).clamp(0, n - 1) as usize;
                                cx.notify();
                            });
                        }
                    })
                    .child(
                        div()
                            .p(rems(0.75))
                            .border_b_1()
                            .border_color(colors.border)
                            .child(Input::new(&self.palette_input).cleanable(true)),
                    )
                    .child(div().h(px(body_h)).flex().overflow_hidden().child(body))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .px(rems(0.75))
                            .py(rems(0.375))
                            .border_t_1()
                            .border_color(colors.border)
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(rems(0.375))
                                    .child(kbd_chip(colors, "↑↓"))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(colors.muted_foreground)
                                            .child("选择"),
                                    )
                                    .child(kbd_chip(colors, "↵"))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(colors.muted_foreground)
                                            .child("执行"),
                                    )
                                    .child(kbd_chip(colors, "esc"))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(colors.muted_foreground)
                                            .child("关闭"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .child(format!("{count} 条命令")),
                            ),
                    ),
            )
    }

    /// 未保存确认卡片（切工程 / 新建 / 退出共用覆盖层）。
    pub(super) fn render_confirm(&self, colors: &ThemeColor, cx: &mut Context<Self>) -> Div {
        let weak = cx.entity().downgrade();
        let name = self.project.name();
        let (msg, save_label, discard_label) = match &self.pending {
            Some(PendingAction::OpenDir(dir)) => {
                let n = dir
                    .file_name()
                    .map(|f| f.to_string_lossy().to_string())
                    .unwrap_or_default();
                (
                    format!("「{name}」有未保存的修改。打开「{n}」？"),
                    "保存并打开",
                    "不保存打开",
                )
            }
            Some(PendingAction::NewDir(dir)) => {
                let n = dir
                    .file_name()
                    .map(|f| f.to_string_lossy().to_string())
                    .unwrap_or_default();
                (
                    format!("「{name}」有未保存的修改。在「{n}」新建工程？"),
                    "保存并新建",
                    "不保存新建",
                )
            }
            Some(PendingAction::DropImport(path)) => {
                let n = path
                    .file_name()
                    .map(|f| f.to_string_lossy().to_string())
                    .unwrap_or_default();
                (
                    format!("「{name}」有未保存的修改。导入「{n}」？"),
                    "保存并导入",
                    "不保存导入",
                )
            }
            Some(PendingAction::Template(id)) => (
                format!("「{name}」有未保存的修改。套用模板「{id}」？"),
                "保存并套用",
                "不保存套用",
            ),
            Some(PendingAction::TemplateReset) => {
                let tpl = self.project.meta.template.clone().unwrap_or_default();
                (
                    format!("「{name}」重置为模板「{tpl}」？编辑将被模板文件覆盖。"),
                    "重置",
                    "重置",
                )
            }
            Some(PendingAction::DeleteProject(dir)) => {
                let n = dir
                    .file_name()
                    .map(|f| f.to_string_lossy().to_string())
                    .unwrap_or_default();
                (format!("删除工程「{n}」及其全部文件？"), "删除", "删除")
            }
            Some(PendingAction::Quit) => (
                format!("「{name}」有未保存的修改。"),
                "保存并退出",
                "不保存退出",
            ),
            None => return div(),
        };
        let can_save = self.project.dir.is_some()
            && !matches!(
                self.pending,
                Some(PendingAction::DeleteProject(_) | PendingAction::TemplateReset)
            );

        let cancel = {
            let weak = weak.clone();
            Button::new("pend-cancel")
                .label("取消")
                .small()
                .ghost()
                .on_click(move |_, _, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| t.cancel_pending(cx));
                    }
                })
        };
        let save = can_save.then(|| {
            let weak = weak.clone();
            Button::new("pend-save")
                .label(save_label)
                .small()
                .on_click(move |_, _, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| t.confirm_save_and(cx));
                    }
                })
        });
        let discard = {
            let weak = weak.clone();
            Button::new("pend-discard")
                .label(discard_label)
                .small()
                .on_click(move |_, _, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| t.confirm_discard(cx));
                    }
                })
        };
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui_kit::black().opacity(scrim_opacity()))
            .child(
                div()
                    .w(px(380.))
                    .flex()
                    .flex_col()
                    .gap(rems(0.5))
                    .p(rems(1.25))
                    .rounded_xl()
                    .shadow_lg()
                    .bg(colors.background)
                    .border_1()
                    .border_color(colors.border)
                    .child(dialog_header(
                        colors,
                        if matches!(self.pending, Some(PendingAction::DeleteProject(_))) {
                            "删除工程"
                        } else if matches!(self.pending, Some(PendingAction::TemplateReset)) {
                            "重置为模板"
                        } else {
                            "未保存"
                        },
                        "",
                    ))
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(msg),
                    )
                    .child(
                        div()
                            .pt(rems(0.5))
                            .flex()
                            .flex_row()
                            .justify_end()
                            .gap(rems(0.5))
                            .child(cancel)
                            .children(save)
                            .child(discard),
                    ),
            )
    }

    /// 导入结果详情：格式/版本 + 校验计数 + 资源 + 不支持字段。
    pub(super) fn render_import_result(
        &mut self,
        colors: &ThemeColor,
        cx: &mut Context<Self>,
    ) -> Div {
        let weak = cx.entity().downgrade();
        let Some(rep) = self.import_report.clone() else {
            return div();
        };
        let close = {
            let w = weak.clone();
            Button::new("impres-close")
                .label("好")
                .small()
                .on_click(move |_, _, cx| {
                    if let Some(this) = w.upgrade() {
                        this.update(cx, |t, cx| {
                            t.router.close(OverlayKind::ImportResult);
                            t.import_report = None;
                            cx.notify();
                        });
                    }
                })
        };
        let row = |label: &'static str, value: String| {
            div()
                .flex()
                .flex_row()
                .justify_between()
                .text_sm()
                .child(div().text_color(colors.muted_foreground).child(label))
                .child(div().child(value))
        };
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui_kit::black().opacity(scrim_opacity()))
            .child(
                div()
                    .w(px(400.))
                    .flex()
                    .flex_col()
                    .gap(rems(0.5))
                    .p(rems(1.25))
                    .rounded_xl()
                    .shadow_lg()
                    .bg(colors.background)
                    .border_1()
                    .border_color(colors.border)
                    .child(dialog_header(colors, "导入结果", &rep.name))
                    .child(row(
                        "格式",
                        if rep.format == "xly" {
                            ".xly → 工程".to_string()
                        } else {
                            "YAML（整份替换）".into()
                        },
                    ))
                    .child(row("目标版本", rep.target.clone()))
                    .child(row(
                        "校验",
                        format!(
                            "{} 错误 · {} 警告 · {} 提示",
                            rep.errors, rep.warnings, rep.hints
                        ),
                    ))
                    .when(rep.format == "xly", |d| {
                        d.child(row(
                            "资源",
                            format!("写入 {} · 拒绝 {} 条目", rep.written, rep.skipped),
                        ))
                    })
                    .children(rep.unsupported.iter().map(|u| {
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(rems(0.375))
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(lucide(Lucide::TriangleAlert, 12., colors.warning))
                            .child(format!("目标版本不支持：{u}"))
                    }))
                    .child(
                        div()
                            .pt(rems(0.5))
                            .flex()
                            .flex_row()
                            .justify_end()
                            .child(close),
                    ),
            )
    }
}

/// 设置分组小标签（组顶部灰字）。
fn settings_group_label(colors: &ThemeColor, label: &str) -> Div {
    div()
        .pb(px(2.))
        .text_xs()
        .font_semibold()
        .text_color(colors.muted_foreground)
        .child(label.to_string())
}
