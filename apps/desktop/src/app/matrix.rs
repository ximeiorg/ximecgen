//! 版本矩阵查看器：版本列表 + 特性搜索/分类/两版本对比 + 跳编辑器字段。

use super::*;

/// 特性分类中文名（矩阵视图）。
fn cat_label(c: &FeatureCategory) -> &'static str {
    match c {
        FeatureCategory::Theme => "主题",
        FeatureCategory::Background => "背景",
        FeatureCategory::KeyStyle => "键面",
        FeatureCategory::Layout => "布局",
        FeatureCategory::Gesture => "手势",
        FeatureCategory::Action => "动作",
        FeatureCategory::Panel => "面板",
        FeatureCategory::T9 => "T9",
        FeatureCategory::Stroke => "笔画",
        FeatureCategory::Handwriting => "手写",
        FeatureCategory::Tablet => "平板",
        FeatureCategory::Glass => "玻璃",
        FeatureCategory::Font => "字体",
        FeatureCategory::Sound => "声音",
        FeatureCategory::Package => "打包",
        _ => "其它",
    }
}

/// 版本矩阵查看器：目录版本表（降序）+ 选中版本详情（特性引入/变更/移除、基座快照）
/// + 顶部当前目标能力摘要。
impl Workspace {
    pub(super) fn render_matrix(
        &mut self,
        colors: &ThemeColor,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let weak = cx.entity().downgrade();
        let catalog = Catalog::builtin();
        let mut versions: Vec<&XimeVersion> = catalog.versions_sorted();
        versions.reverse(); // 降序：最新在前
        let sel = self.matrix_sel.min(versions.len().saturating_sub(1));
        // 当前目标能力摘要
        let caps = catalog.capabilities(&self.target);
        let tail = if caps.beyond_catalog {
            " · 超出目录（按最新工作）".to_string()
        } else if let Some(from) = &caps.approximated_from {
            format!(" · 近似自 {from}")
        } else {
            String::new()
        };
        let head = format!(
            "目标 {} · 支持特性 {} · 未覆盖路径 {}{tail}",
            caps.version,
            caps.supported_features.len(),
            caps.unsupported_paths.len(),
        );
        // 左列版本列表
        let weak_l = weak.clone();
        let list: Div =
            div()
                .flex()
                .flex_col()
                .gap(rems(0.125))
                .children(versions.iter().enumerate().map(|(i, v)| {
                    let weak_r = weak_l.clone();
                    let active = i == sel;
                    div()
                        .id(gpui_kit::ElementId::from(format!("mtx-{i}")))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rems(0.375))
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
                            if let Some(this) = weak_r.upgrade() {
                                this.update(cx, |t, cx| {
                                    t.matrix_sel = i;
                                    cx.notify();
                                });
                            }
                        })
                        .child(div().text_sm().child(v.version.clone()))
                        .when(v.latest, |d| {
                            d.child(div().text_xs().text_color(colors.primary).child("最新"))
                        })
                        .when(v.eol, |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .child("EOL"),
                            )
                        })
                }));
        // 搜索过滤（名称/id/描述）
        let q = self.matrix_query.read(cx).value().to_lowercase();
        let matches = |f: &Feature| {
            q.is_empty()
                || f.name.to_lowercase().contains(&q)
                || f.id.to_lowercase().contains(&q)
                || f.description.to_lowercase().contains(&q)
        };

        // 特性行（点击 → 跳编辑器字段并关矩阵）
        let feat_row = |f: &Feature,
                        mark: &str,
                        colors: &ThemeColor,
                        weak: &gpui_kit::WeakEntity<Workspace>| {
            let weak = weak.clone();
            let cat = cat_label(&f.category).to_string();
            let path = f
                .path_patterns
                .first()
                .map(|p| p.trim_end_matches("/*").trim_end_matches('*').to_string())
                .unwrap_or_default();
            div()
                .id(gpui_kit::ElementId::from(format!("mtx-feat-{}", f.id)))
                .flex()
                .flex_row()
                .items_start()
                .gap(rems(0.375))
                .px(rems(0.25))
                .py(rems(0.25))
                .rounded_sm()
                .cursor_pointer()
                .hover(|s| s.bg(colors.accent.opacity(0.25)))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    cx.stop_propagation();
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |t, cx| {
                            t.close_overlay(OverlayKind::Matrix);
                            if !path.is_empty() {
                                t.jump_to_path(&path, cx);
                            }
                        });
                    }
                })
                .child(
                    div()
                        .text_xs()
                        .text_color(colors.muted_foreground)
                        .w(rems(3.))
                        .child(mark.to_string()),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .child(div().text_xs().child(f.name.clone()))
                        .when(!f.description.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .child(f.description.clone()),
                            )
                        }),
                )
                .child(div().text_xs().text_color(colors.primary).child(cat))
        };

        // 对比模式：选中版本 vs 下一低版本支持表
        let support_mark = |f: &Feature, ver: &str| -> (String, &'static str) {
            let introduced = compare_versions(&f.introduced_in, ver).is_le();
            let removed = f
                .removed_in
                .as_deref()
                .is_some_and(|r| compare_versions(r, ver).is_le());
            if removed {
                (
                    format!("✕ 移除（{}）", f.removed_in.as_deref().unwrap_or("?")),
                    "✕",
                )
            } else if introduced {
                ("✓ 支持".into(), "✓")
            } else {
                (format!("— 未引入（{}）", f.introduced_in), "—")
            }
        };

        let detail: Div = match versions.get(sel) {
            Some(v) => {
                let intro: Vec<_> = catalog
                    .features
                    .iter()
                    .filter(|f| f.introduced_in == v.version && matches(f))
                    .collect();
                let removed: Vec<_> = catalog
                    .features
                    .iter()
                    .filter(|f| f.removed_in.as_deref() == Some(v.version.as_str()) && matches(f))
                    .collect();
                let changed: Vec<_> = catalog
                    .features
                    .iter()
                    .filter(|f| f.changed_in.iter().any(|c| c.version == v.version) && matches(f))
                    .collect();
                let feats: Div = div().flex().flex_col().gap(rems(0.25));
                let mut feats = feats;
                for f in &intro {
                    feats = feats.child(feat_row(f, "引入", colors, &weak));
                }
                for f in &changed {
                    feats = feats.child(feat_row(f, "变更", colors, &weak));
                }
                for f in &removed {
                    feats = feats.child(feat_row(f, "移除", colors, &weak));
                }

                // 对比表（全部特性 × 两版本）
                let compare_ver = versions.get(sel + 1).map(|v| v.version.as_str());
                let compare_table: Div = if self.matrix_compare {
                    let mut table = div().flex().flex_col().gap(rems(0.125));
                    let rows: Vec<&Feature> =
                        catalog.features.iter().filter(|f| matches(f)).collect();
                    table = table.child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(rems(0.5))
                            .px(rems(0.25))
                            .child(
                                div()
                                    .flex_1()
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .child("特性"),
                            )
                            .child(
                                div()
                                    .w(px(140.))
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .child(v.version.clone()),
                            )
                            .child(
                                div()
                                    .w(px(140.))
                                    .text_xs()
                                    .text_color(colors.muted_foreground)
                                    .child(compare_ver.unwrap_or("—").to_string()),
                            ),
                    );
                    for f in rows {
                        let a = support_mark(f, &v.version);
                        let b = compare_ver.map(|cv| support_mark(f, cv));
                        table = table.child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(rems(0.5))
                                .px(rems(0.25))
                                .child(div().flex_1().text_xs().child(f.name.clone()))
                                .child(div().w(px(140.)).text_xs().child(a.0.clone()))
                                .child(
                                    div()
                                        .w(px(140.))
                                        .text_xs()
                                        .child(b.map(|x| x.0).unwrap_or("—".into())),
                                ),
                        );
                    }
                    table
                } else {
                    feats
                };

                div()
                    .flex()
                    .flex_col()
                    .gap(rems(0.5))
                    .flex_1()
                    .overflow_hidden()
                    .child(
                        div()
                            .size_full()
                            .overflow_y_scrollbar()
                            .px(rems(1.))
                            .py(rems(0.75))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(rems(0.125))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(rems(0.5))
                                            .child(div().font_semibold().child(v.version.clone()))
                                            .when(v.latest, |d| {
                                                d.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(colors.primary)
                                                        .child("最新"),
                                                )
                                            })
                                            .when(v.eol, |d| {
                                                d.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(colors.muted_foreground)
                                                        .child("EOL"),
                                                )
                                            }),
                                    )
                                    .child(
                                        div().text_xs().text_color(colors.muted_foreground).child(
                                            format!(
                                                "schema {:?} · {:?} · config {}{}",
                                                v.schema_generation,
                                                v.channel,
                                                v.config_version.as_deref().unwrap_or("—"),
                                                v.tag_date
                                                    .as_deref()
                                                    .map(|d| format!(" · {d}"))
                                                    .unwrap_or_default(),
                                            ),
                                        ),
                                    )
                                    .when_some(v.base_snapshot.as_ref(), |d, snap| {
                                        d.child(
                                            div()
                                                .text_xs()
                                                .text_color(colors.muted_foreground)
                                                .overflow_hidden()
                                                .text_ellipsis()
                                                .child(format!(
                                                    "基座快照 {} · {}",
                                                    snap.path,
                                                    &snap.sha256[..snap.sha256.len().min(12)]
                                                )),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .border_t_1()
                                    .border_color(colors.border)
                                    .pt(rems(0.5))
                                    .child(
                                        div().text_xs().text_color(colors.muted_foreground).child(
                                            format!(
                                                "特性变更（{} 引入 / {} 变更 / {} 移除）· 点击跳编辑器字段",
                                                intro.len(),
                                                changed.len(),
                                                removed.len()
                                            ),
                                        ),
                                    ),
                            )
                            .child(compare_table),
                    )
            }
            None => div(),
        };
        let close = {
            let weak_c = weak.clone();
            Button::new("mtx-close")
                .label("完成")
                .small()
                .on_click(move |_, _, cx| {
                    if let Some(this) = weak_c.upgrade() {
                        this.update(cx, |t, cx| {
                            t.close_overlay(OverlayKind::Matrix);
                            cx.notify();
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
            .bg(gpui_kit::black().opacity(scrim_opacity()))
            .on_mouse_down(MouseButton::Left, {
                let weak_bg = weak.clone();
                move |_, _, cx| {
                    if let Some(this) = weak_bg.upgrade() {
                        this.update(cx, |t, cx| {
                            t.close_overlay(OverlayKind::Matrix);
                            cx.notify();
                        });
                    }
                }
            })
            .child(
                div()
                    .w(px(760.))
                    .h(px(520.))
                    .flex()
                    .flex_col()
                    .rounded_xl()
                    .shadow_lg()
                    .bg(colors.background)
                    .border_1()
                    .border_color(colors.border)
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .px(rems(1.))
                            .py(rems(0.625))
                            .border_b_1()
                            .border_color(colors.border)
                            .child(dialog_header(
                                colors,
                                "版本矩阵",
                                "特性引入 / 变更 / 移除 · 点击跳编辑器字段",
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(rems(0.5))
                                    .child(
                                        div()
                                            .w(px(200.))
                                            .child(Input::new(&self.matrix_query).cleanable(true)),
                                    )
                                    .child({
                                        let w = weak.clone();
                                        let on = self.matrix_compare;
                                        div()
                                            .id("mtx-compare")
                                            .cursor_pointer()
                                            .text_xs()
                                            .px(rems(0.5))
                                            .py(rems(0.125))
                                            .rounded_md()
                                            .bg(if on {
                                                colors.sidebar_accent.opacity(0.8)
                                            } else {
                                                colors.sidebar.opacity(0.4)
                                            })
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                if let Some(this) = w.upgrade() {
                                                    this.update(cx, |t, cx| {
                                                        t.matrix_compare = !t.matrix_compare;
                                                        cx.notify();
                                                    });
                                                }
                                            })
                                            .child("两版本对比")
                                    })
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(colors.muted_foreground)
                                            .child(head),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .overflow_hidden()
                            .child(
                                div()
                                    .w(px(220.))
                                    .border_r_1()
                                    .border_color(colors.border)
                                    .overflow_y_scrollbar()
                                    .p(rems(0.5))
                                    .child(list),
                            )
                            .child(div().flex_1().flex().overflow_hidden().child(detail)),
                    )
                    .child(
                        div()
                            .px(rems(1.))
                            .pb(rems(0.75))
                            .flex()
                            .justify_end()
                            .child(close),
                    ),
            )
    }
}
