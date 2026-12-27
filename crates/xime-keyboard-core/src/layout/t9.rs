//! 九键 T9（`docs/layout-geometry.md` §5 T9KeyboardLayout）。
//!
//! 三列 0.8 / 3.4 / 0.8（列间 2dp）；左列 candidates 面板（weight 3，
//! side_symbols ≤4 等分、>4 固定 32dp 顶部堆叠）+ symbol 按钮（weight 1）；
//! 主区 rows 键权重 `t9_key_weight`；右列每项等权（enter weight 2）。
//! 数字键：主字母 16sp + 数字角标右上 9sp；不支持按键级圆角。

use crate::ir::{IconId, IconNode, KeyboardScene, Node, Rect, TextAlign};
use xime_config_core::resolved::{ResolvedSection, SectionLayout};

use super::apply_alpha;
use super::geometry;
use super::rows::fn_text_default;
use super::{
    attach_gestures, distribute, emit_key, estimate_text_width, main_label, text_node, truncate,
    FontRoles, KeyCell, LayoutCtx, T9_FUNCTION_KEY_IDS,
};

pub(crate) fn build(lctx: &LayoutCtx, section: &ResolvedSection, scene: &mut KeyboardScene) {
    let (ox, _r, bottom) = geometry::panel_outer_padding(lctx.is_tablet, lctx.is_landscape);

    let (left, rows, right) = match &section.layout {
        SectionLayout::T9 { left, rows, right } => (left.clone(), rows.clone(), right.clone()),
        _ => (Vec::new(), Vec::new(), Vec::new()),
    };
    if rows.is_empty() {
        return;
    }

    let stage = lctx.stage;
    let fonts = FontRoles::from_config(lctx.cfg, lctx.ctx);
    let gap = 2.0;
    let usable = (stage.w - 2.0 * ox - 2.0 * gap).max(0.0);
    let cols = distribute(usable, &[0.8, 3.4, 0.8]);
    let left_x = stage.x + ox;
    let mid_x = left_x + cols[0].1 + gap;
    let right_x = mid_x + cols[1].1 + gap;
    let top = stage.y;
    let content_h = (stage.h - bottom).max(0.0);
    let radius = lctx.corner_radius_for("t9"); // T9 忽略按键级圆角

    // ── 左列 ──
    if !left.is_empty() {
        let vgap = if lctx.is_landscape && !lctx.is_tablet {
            2.0
        } else {
            4.0
        };
        let weights: Vec<f32> = left
            .iter()
            .map(|r| {
                let id = r.keys.first().map(|k| k.id.as_str()).unwrap_or("");
                geometry::t9_key_weight(id, None)
            })
            .collect();
        let total = content_h - vgap * (left.len() - 1) as f32;
        let spans = distribute(total.max(0.0), &weights);
        for (i, r) in left.iter().enumerate() {
            let (y, h) = spans[i];
            let id = r.keys.first().map(|k| k.id.clone()).unwrap_or_default();
            let rect = Rect {
                x: left_x,
                y: top + y,
                w: cols[0].1,
                h,
            };
            if id == "candidates" {
                build_candidates_panel(lctx, section, &fonts, rect, radius, scene);
            } else {
                let compact = lctx.is_landscape && !lctx.is_tablet;
                emit_t9_key(
                    lctx,
                    section,
                    &fonts,
                    &id,
                    rect,
                    radius,
                    if compact { 13.0 } else { 16.0 },
                    scene,
                );
            }
        }
    }

    // ── 主区 rows ──
    let row_h = content_h / rows.len() as f32;
    for (ri, row) in rows.iter().enumerate() {
        let weights: Vec<f32> = row
            .keys
            .iter()
            .map(|k| geometry::t9_key_weight(&k.id, section.keys.get(&k.id).and_then(|b| b.width)))
            .collect();
        let spans = distribute(cols[1].1, &weights);
        for (ki, k) in row.keys.iter().enumerate() {
            let (x, w) = spans[ki];
            let compact = lctx.is_landscape && !lctx.is_tablet;
            emit_t9_key(
                lctx,
                section,
                &fonts,
                &k.id,
                Rect {
                    x: mid_x + x,
                    y: stage.y + ri as f32 * row_h,
                    w,
                    h: row_h,
                },
                radius,
                if compact { 13.0 } else { 16.0 },
                scene,
            );
        }
    }

    // ── 右列 ──
    if !right.is_empty() {
        let vgap = if lctx.is_landscape && !lctx.is_tablet {
            2.0
        } else {
            4.0
        };
        let weights: Vec<f32> = right
            .iter()
            .map(|r| {
                let id = r.keys.first().map(|k| k.id.as_str()).unwrap_or("");
                geometry::t9_key_weight(id, None)
            })
            .collect();
        let total = content_h - vgap * (right.len() - 1) as f32;
        let spans = distribute(total.max(0.0), &weights);
        for (i, r) in right.iter().enumerate() {
            let (y, h) = spans[i];
            if let Some(id) = r.keys.first().map(|k| k.id.clone()) {
                let compact = lctx.is_landscape && !lctx.is_tablet;
                emit_t9_key(
                    lctx,
                    section,
                    &fonts,
                    &id,
                    Rect {
                        x: right_x,
                        y: top + y,
                        w: cols[2].1,
                        h,
                    },
                    radius,
                    if compact { 13.0 } else { 16.0 },
                    scene,
                );
            }
        }
    }

    attach_gestures(scene, section);
}

/// candidates 面板：圆角面板（同键样式）+ side_symbols（≤4 等分 / >4 32dp 顶部堆叠）。
fn build_candidates_panel(
    lctx: &LayoutCtx,
    section: &ResolvedSection,
    fonts: &FontRoles,
    rect: Rect,
    radius: f32,
    scene: &mut KeyboardScene,
) {
    let (sx, sy) = lctx.spacing_for("t9");
    let cap = KeyCell::inset(rect, sx, sy);
    let style = lctx.key_style(section, "candidates");
    // Xime CandidatesPanel：panelBackground = keyBackgroundColor 普通底
    let bg = lctx.keycap_bg(&style, false);
    let text_color = lctx.keycap_text(&style, false);
    let shadow = lctx.shadow(radius);

    let symbols = if section.side_symbols.is_empty() {
        vec![
            "，".to_string(),
            "。".to_string(),
            "？".to_string(),
            "！".to_string(),
        ]
    } else {
        section.side_symbols.clone()
    };
    let size = 13.0;
    let mut content = Vec::new();
    if symbols.len() <= 4 {
        let h = cap.h / 4.0;
        for (i, s) in symbols.iter().enumerate() {
            content.push(text_node(
                s,
                Rect {
                    x: cap.x,
                    y: cap.y + i as f32 * h,
                    w: cap.w,
                    h,
                },
                size,
                text_color,
                fonts.label,
                false,
                TextAlign::Center,
            ));
        }
    } else {
        // >4：固定 32dp 每项，顶部堆叠（预览静态近似，滚动 2.4+）
        let mut y = cap.y;
        for s in &symbols {
            if y + 32.0 > cap.y + cap.h {
                break;
            }
            content.push(text_node(
                s,
                Rect {
                    x: cap.x,
                    y,
                    w: cap.w,
                    h: 32.0,
                },
                size,
                text_color,
                fonts.label,
                false,
                TextAlign::Center,
            ));
            y += 32.0;
        }
    }

    let cell = KeyCell {
        id: "candidates".into(),
        rect,
        cap,
        radii: [radius; 4],
        bg,
        text_color,
        special: false,
        shadow,
        rim: if lctx.palette.glass && lctx.palette.rim > 0.0 {
            Some(lctx.palette.rim)
        } else {
            None
        },
    };
    emit_key(
        lctx,
        &section.id,
        &mut scene.layers.keys,
        &mut scene.keys,
        cell,
        content,
    );
}

/// T9 键发射（数字/功能/自定义）。`size` 为主文案字号（数字/自定义键）。
#[allow(clippy::too_many_arguments)]
pub(super) fn emit_t9_key(
    lctx: &LayoutCtx,
    section: &ResolvedSection,
    fonts: &FontRoles,
    id: &str,
    cell_rect: Rect,
    radius: f32,
    size: f32,
    scene: &mut KeyboardScene,
) {
    let (sx, sy) = lctx.spacing_for("t9");
    let cap = KeyCell::inset(cell_rect, sx, sy);
    let binding = section.keys.get(id);
    let style = lctx.key_style(section, id);
    let tap = binding.and_then(|b| b.tap.as_ref());

    let is_fn = T9_FUNCTION_KEY_IDS.contains(&id);
    // Xime KeyCell 分发：special 底 = delete/clear/enter/symbol 四个功能键；
    // 数字键（DigitKey）/123（number）/空格（T9SpaceKey）/🌐（IconKeyButton）
    // 与自定义键全走 keyBackgroundColor 普通底
    let special = matches!(id, "delete" | "clear" | "enter" | "symbol");
    let bg = lctx.keycap_bg(&style, special);
    let text_color = lctx.keycap_text(&style, special);

    let mut content = Vec::new();
    let is_digit = id.chars().all(|c| c.is_ascii_digit()) && !id.is_empty();

    let custom_src = super::rows::custom_icon(binding);
    if is_digit && custom_src.is_none() {
        // 数字键：主字母组 + 右上角数字角标
        let label = main_label(tap).unwrap_or_else(|| id.to_string());
        content.push(text_node(
            &label,
            cap,
            size,
            text_color,
            fonts.key,
            false,
            TextAlign::Center,
        ));
        let badge = truncate(id, 1);
        let bw = estimate_text_width(&badge, 9.0) + 2.0;
        content.push(text_node(
            &badge,
            Rect {
                x: cap.x + cap.w - bw - 4.0,
                y: cap.y + 2.0,
                w: bw,
                h: 12.0,
            },
            9.0,
            apply_alpha(text_color, 0.5),
            fonts.label,
            false,
            TextAlign::Right,
        ));
        // 上滑数字角标（display: key、bubble: false 内置默认）
        if let Some(a) = binding.and_then(|b| b.swipe_up.as_ref()) {
            if a.display != xime_config_core::gesture::DisplayMode::Bubble {
                let label = truncate(a.display_text(), 1);
                if !label.is_empty() && label != badge {
                    let w = estimate_text_width(&label, 9.0) + 2.0;
                    content.push(text_node(
                        &label,
                        Rect {
                            x: cap.x + cap.w - w - 4.0,
                            y: cap.y + cap.h - 14.0,
                            w,
                            h: 12.0,
                        },
                        9.0,
                        apply_alpha(text_color, 0.5),
                        fonts.label,
                        false,
                        TextAlign::Right,
                    ));
                }
            }
        }
    } else if is_fn {
        // 功能键（自定义图标覆盖键面；space 键另走 FillBounds 插画）
        let custom = if id != "space" {
            super::rows::custom_icon(binding)
        } else {
            None
        };
        if let Some(src) = custom {
            let s = 20.0;
            content.push(Node::Icon(IconNode {
                icon: IconId::Space,
                rect: Rect {
                    x: cap.x + (cap.w - s) / 2.0,
                    y: cap.y + (cap.h - s) / 2.0,
                    w: s,
                    h: s,
                },
                color: text_color,
                src: Some(src),
            }));
        } else {
            match id {
                "delete" | "enter" | "earth" => {
                    let icon = match id {
                        "delete" => IconId::Delete,
                        "enter" => IconId::Enter,
                        _ => IconId::Earth,
                    };
                    let s = 20.0;
                    let src = super::rows::custom_icon(binding);
                    content.push(Node::Icon(IconNode {
                        icon,
                        rect: Rect {
                            x: cap.x + (cap.w - s) / 2.0,
                            y: cap.y + (cap.h - s) / 2.0,
                            w: s,
                            h: s,
                        },
                        color: text_color,
                        src,
                    }));
                }
                "space" => {
                    // 空格插画（app T9SpaceKey customArt FillBounds 无 tint）
                    if let Some(src) = super::rows::custom_icon(binding) {
                        content.push(Node::Image(crate::ir::ImageNode {
                            src,
                            rect: cell_rect,
                            fit: crate::ir::ImageFit::Fill,
                            overlay_alpha: None,
                        }));
                    } else {
                        // Xime T9SpaceKey：方案名居中（静态预览兜底「明月拼音」）
                        // + 左下「空格」小标——同 qwerty 空格键帽
                        let label = if lctx.ctx.is_ascii {
                            "English".to_string()
                        } else {
                            "明月拼音".to_string()
                        };
                        content.push(text_node(
                            &label,
                            cap,
                            size,
                            text_color,
                            fonts.key,
                            false,
                            TextAlign::Center,
                        ));
                        content.push(text_node(
                            "空格",
                            Rect {
                                x: cap.x + 6.0,
                                y: cap.y + cap.h - 16.0,
                                w: 40.0,
                                h: 12.0,
                            },
                            10.0,
                            apply_alpha(text_color, 0.3),
                            fonts.label,
                            false,
                            TextAlign::Left,
                        ));
                    }
                }
                _ => {
                    // Xime T9 number 格 text="123"（qwerty 的 mode_change 才是 ?123）
                    let label = if id == "number" {
                        "123".to_string()
                    } else {
                        main_label(tap)
                            .or_else(|| fn_text_default(id).map(str::to_string))
                            .unwrap_or_else(|| id.to_string())
                    };
                    let ctrl = 13.0;
                    content.push(text_node(
                        &label,
                        cap,
                        ctrl,
                        text_color,
                        fonts.key,
                        false,
                        TextAlign::Center,
                    ));
                }
            }
        }
    } else if is_digit {
        // 数字键自定义图标（app NineKeyButton：iconSize 26dp、badgeText 有 icon 时消失）
        let s = 26.0;
        content.push(Node::Icon(IconNode {
            icon: IconId::Space,
            rect: Rect {
                x: cap.x + (cap.w - s) / 2.0,
                y: cap.y + (cap.h - s) / 2.0,
                w: s,
                h: s,
            },
            color: text_color,
            src: custom_src,
        }));
    } else if let Some(src) = custom_src {
        // 文本键图标覆盖（app CustomKey customKeyIcon）：替键面文字，20dp 单色
        let s = 20.0;
        content.push(Node::Icon(IconNode {
            icon: IconId::Space,
            rect: Rect {
                x: cap.x + (cap.w - s) / 2.0,
                y: cap.y + (cap.h - s) / 2.0,
                w: s,
                h: s,
            },
            color: text_color,
            src: Some(src),
        }));
    } else {
        // 自定义键：键面 = tap.label ?: id（小写转大写）
        let label =
            main_label(tap).unwrap_or_else(|| id.chars().collect::<String>().to_uppercase());
        content.push(text_node(
            &label,
            cap,
            size,
            text_color,
            fonts.key,
            false,
            TextAlign::Center,
        ));
    }

    let cell = KeyCell {
        id: id.to_string(),
        rect: cell_rect,
        cap,
        radii: [radius; 4],
        bg,
        text_color,
        special,
        shadow: lctx.shadow(radius),
        rim: if lctx.palette.glass && lctx.palette.rim > 0.0 {
            Some(lctx.palette.rim)
        } else {
            None
        },
    };
    emit_key(
        lctx,
        &section.id,
        &mut scene.layers.keys,
        &mut scene.keys,
        cell,
        content,
    );
}
