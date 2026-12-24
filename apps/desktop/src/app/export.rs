//! 导出：格式选择对话框（兼容报告/清理/app_version 建议）+ YAML/.xly 导出。

use super::*;

impl Workspace {
    /// 导出初始目录：工程目录 > 家目录。
    pub(super) fn export_base_dir(&self) -> PathBuf {
        self.project
            .dir
            .clone()
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."))
    }

    pub(super) fn export_yaml_dialog(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_new_path(&self.export_base_dir(), Some("xime.custom.yaml"));
        let weak = cx.entity().downgrade();
        gpui_kit::App::spawn(cx, async move |cx| {
            if let Ok(Ok(Some(path))) = rx.await {
                cx.update(|cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |this, cx| this.export_yaml_to(&path, cx));
                    }
                });
            }
        })
        .detach();
    }

    /// 导出对话框：格式选择 + 兼容报告 + 按目标清理 + app_version 建议。
    pub(super) fn render_export_dialog(
        &mut self,
        colors: &ThemeColor,
        cx: &mut Context<Self>,
    ) -> Div {
        let weak = cx.entity().downgrade();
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

        // 格式 choice
        let fmt_choice =
            |label: &'static str, on: bool, xly: bool, weak: &gpui_kit::WeakEntity<Workspace>| {
                let w = weak.clone();
                div()
                    .id(gpui_kit::ElementId::from(format!("exp-fmt-{label}")))
                    .cursor_pointer()
                    .text_xs()
                    .px(rems(0.75))
                    .py(rems(0.25))
                    .rounded_md()
                    .bg(if on {
                        colors.sidebar_accent.opacity(0.8)
                    } else {
                        colors.sidebar.opacity(0.4)
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        if let Some(this) = w.upgrade() {
                            this.update(cx, |t, cx| {
                                t.export_xly = xly;
                                cx.notify();
                            });
                        }
                    })
                    .child(label)
            };
        let fmts = div()
            .flex()
            .flex_row()
            .gap(rems(0.375))
            .child(fmt_choice(
                "xime.custom.yaml",
                !self.export_xly,
                false,
                &weak,
            ))
            .child(fmt_choice(".xly 布局包", self.export_xly, true, &weak));

        // 清理开关
        let prune_row = {
            let w = weak.clone();
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(rems(0.375))
                .py(rems(0.25))
                .child({
                    let w2 = w.clone();
                    div()
                        .id("exp-prune")
                        .cursor_pointer()
                        .text_xs()
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            if let Some(this) = w2.upgrade() {
                                this.update(cx, |t, cx| {
                                    t.export_prune = !t.export_prune;
                                    cx.notify();
                                });
                            }
                        })
                        .child(if self.export_prune { "☑" } else { "☐" })
                })
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .child(format!("导出前按目标版本（Xime {target}）清理不支持字段")),
                )
        };

        // 报告体
        let mut body = div().flex().flex_col().gap(rems(0.25)).py(rems(0.5));
        if let Some(from) = &report.approximated_from {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(format!(
                        "目录近似自 {from}（schema {}）",
                        report.schema_generation
                    )),
            );
        }
        body = body.child(
            div()
                .text_xs()
                .text_color(colors.muted_foreground)
                .child(format!("不支持字段（{}）", report.unsupported.len())),
        );
        if report.unsupported.is_empty() {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child("全部字段受目标版本支持"),
            );
        }
        for u in report.unsupported.iter().take(12) {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(format!(
                        "· {} · {} · 需 ≥ {}",
                        u.path, u.feature_id, u.introduced_in
                    )),
            );
        }
        if report.unsupported.len() > 12 {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(format!("… 共 {} 项", report.unsupported.len())),
            );
        }
        if !report.resources.is_empty() {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(format!(
                        "资源要求（{}，{}）",
                        report.resources.len(),
                        if report.needs_xly {
                            "建议 .xly 打包"
                        } else {
                            "可随 YAML 路径引用"
                        }
                    )),
            );
        }
        if !report.app_version.satisfied {
            body = body.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.375))
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child(format!(
                                "app_version：{} → 建议 {}",
                                report.app_version.current.as_deref().unwrap_or("（未写）"),
                                report.app_version.suggested,
                            )),
                    )
                    .child({
                        let w = weak.clone();
                        let sug = report.app_version.suggested.clone();
                        div()
                            .id("exp-appver")
                            .cursor_pointer()
                            .text_xs()
                            .px(rems(0.5))
                            .rounded_sm()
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
                            .child("应用")
                    }),
            );
        }

        // 导出按钮
        let confirm = {
            let w = weak.clone();
            Button::new("exp-confirm")
                .label(if self.export_xly {
                    "导出 .xly…"
                } else {
                    "导出 YAML…"
                })
                .small()
                .on_click(move |_, _, cx| {
                    if let Some(this) = w.upgrade() {
                        this.update(cx, |t, cx| {
                            t.close_overlay(OverlayKind::Export);
                            // 清理（可先于路径选择——导出以当前文本为准）
                            if t.export_prune {
                                let root = t.cfg_value();
                                let (pruned, removed) =
                                    compat::prune_for_target(&root, &Catalog::builtin(), &t.target);
                                if !removed.is_empty() {
                                    if let Ok(y) = parser::value_to_yaml(&pruned) {
                                        let n = removed.len();
                                        t.mutate_custom(y, cx);
                                        t.status = format!("导出前清理 {n} 个不支持字段").into();
                                    }
                                }
                            }
                            let xly = t.export_xly;
                            let name = if xly {
                                format!("{}.xly", t.project.name())
                            } else {
                                "xime.custom.yaml".into()
                            };
                            let dir = t.export_base_dir();
                            let rx = cx.prompt_for_new_path(&dir, Some(&name));
                            let weak2 = cx.entity().downgrade();
                            gpui_kit::App::spawn(cx, async move |cx| {
                                if let Ok(Ok(Some(path))) = rx.await {
                                    cx.update(|cx| {
                                        if let Some(this) = weak2.upgrade() {
                                            this.update(cx, |t, cx| {
                                                if xly {
                                                    t.export_xly_to(&path, cx);
                                                } else {
                                                    t.export_yaml_to(&path, cx);
                                                }
                                            });
                                        }
                                    });
                                }
                            })
                            .detach();
                        });
                    }
                })
        };

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui_kit::black().opacity(0.4))
            .on_mouse_down(MouseButton::Left, {
                let w = weak.clone();
                move |_, _, cx| {
                    if let Some(this) = w.upgrade() {
                        this.update(cx, |t, cx| {
                            t.close_overlay(OverlayKind::Export);
                            cx.notify();
                        });
                    }
                }
            })
            .child(
                div()
                    .w(px(560.))
                    .flex()
                    .flex_col()
                    .gap(rems(0.5))
                    .rounded_xl()
                    .bg(colors.background)
                    .border_1()
                    .border_color(colors.border)
                    .p(rems(1.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(div().font_semibold().text_sm().child("导出"))
                    .child(fmts)
                    .child(prune_row)
                    .child(div().border_t_1().border_color(colors.border).child(body))
                    .child(div().flex().justify_end().child(confirm)),
            )
    }

    /// 规范化 custom 文本（不保留注释）；失败报错。
    pub(super) fn normalized_yaml(&self) -> Result<String, String> {
        let text = if self.project.custom_text.trim().is_empty() {
            DEFAULT_CUSTOM_YAML
        } else {
            &self.project.custom_text
        };
        let value = parser::yaml_to_value(text).map_err(|e| format!("解析：{e}"))?;
        parser::value_to_yaml(&value).map_err(|e| format!("规范化：{e}"))
    }

    pub(super) fn export_yaml_to(&mut self, out: &std::path::Path, cx: &mut Context<Self>) {
        let yaml = match self.normalized_yaml() {
            Ok(y) => y,
            Err(e) => {
                self.status = format!("导出失败：{e}").into();
                cx.notify();
                return;
            }
        };
        match std::fs::write(out, yaml) {
            Ok(()) => {
                let assets = self
                    .project
                    .dir
                    .as_deref()
                    .map(project_assets)
                    .unwrap_or_default();
                self.status = format!(
                    "已导出 {}{}",
                    out.display(),
                    if assets.is_empty() {
                        String::new()
                    } else {
                        format!("（{} 个资源未含，用 .xly）", assets.len())
                    }
                )
                .into();
            }
            Err(e) => self.status = format!("导出失败：{e}").into(),
        }
        cx.notify();
    }

    pub(super) fn export_xly_dialog(&mut self, cx: &mut Context<Self>) {
        let name = format!("{}.xly", self.project.name());
        let rx = cx.prompt_for_new_path(&self.export_base_dir(), Some(&name));
        let weak = cx.entity().downgrade();
        gpui_kit::App::spawn(cx, async move |cx| {
            if let Ok(Ok(Some(path))) = rx.await {
                cx.update(|cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |this, cx| this.export_xly_to(&path, cx));
                    }
                });
            }
        })
        .detach();
    }

    pub(super) fn export_xly_to(&mut self, out: &std::path::Path, cx: &mut Context<Self>) {
        let yaml = match self.normalized_yaml() {
            Ok(y) => y,
            Err(e) => {
                self.status = format!("导出失败：{e}").into();
                cx.notify();
                return;
            }
        };
        let assets = self
            .project
            .dir
            .as_deref()
            .map(project_assets)
            .unwrap_or_default();
        let pairs: Vec<(&str, &[u8])> = assets
            .iter()
            .map(|(r, d)| (r.as_str(), d.as_slice()))
            .collect();
        match xime_layouts::export_xly(yaml.as_bytes(), &pairs) {
            Ok(bytes) => match std::fs::write(out, bytes) {
                Ok(()) => {
                    self.status =
                        format!("已导出 {}（xly，资源 {}）", out.display(), assets.len()).into();
                }
                Err(e) => self.status = format!("导出失败：{e}").into(),
            },
            Err(e) => self.status = format!("导出失败：{e}").into(),
        }
        cx.notify();
    }
}
