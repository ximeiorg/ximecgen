//! 数字面板 columns 三列（`docs/layout-geometry.md` §4 ColumnsPanelContent）。
//!
//! 列宽比 0.8 / 3.4 / 0.8（列间 2dp）；左列 = 键柱区（weight 3，整块内衬、
//! 柱内无间隙、首键上圆角末键下圆角、18sp）+ 底部单键（weight 1）；
//! 中列 rows 每行等权、行内 panelKeyWeight 均分；右列每项等权单键。

use crate::ir::{IconId, IconNode, KeyboardScene, Node, Rect, TextAlign};
use xime_config_core::resolved::ResolvedSection;
use xime_config_core::rows::ResolvedRow;

use super::geometry;
use super::rows::fn_text_default;
use super::{
    attach_gestures, distribute, emit_key, main_label, text_node, FontRoles, KeyCell, LayoutCtx,
};

/// 列内键值 → 内容节点。
#[allow(clippy::too_many_arguments)]
fn key_content(
    lctx: &LayoutCtx,
    section: &ResolvedSection,
    fonts: &FontRoles,
    id: &str,
    cap: Rect,
    text_color: u32,
    size: f32,
    pillar: bool,
) -> Vec<Node> {
    let tap = section.keys.get(id).and_then(|b| b.tap.as_ref());
    // 功能键图标优先
    let icon = match id {
        "back" | "back_right" => Some(IconId::Back),
        "delete" => Some(IconId::Delete),
        "emoji" => Some(IconId::Emoji),
        _ => super::rows::builtin_icon_pub(lctx, id),
    };
    if let Some(icon) = icon {
        let s = if pillar { 18.0 } else { 20.0 };
        let src = super::rows::custom_icon(section.keys.get(id));
        return vec![Node::Icon(IconNode {
            icon,
            rect: Rect {
                x: cap.x + (cap.w - s) / 2.0,
                y: cap.y + (cap.h - s) / 2.0,
                w: s,
                h: s,
            },
            color: text_color,
            src,
        })];
    }
    let label = if matches!(
        id,
        "number" | "open_symbols" | "symbol" | "space_bar" | "space_key"
    ) {
        // Xime PanelTextCell：值功能键文本内置，配置 label 不上键面
        fn_text_default(id).unwrap_or(id).to_string()
    } else {
        main_label(tap)
            .or_else(|| fn_text_default(id).map(str::to_string))
            .unwrap_or_else(|| id.to_string())
    };
    vec![text_node(
        &label,
        cap,
        size,
        text_color,
        fonts.key,
        false,
        TextAlign::Center,
    )]
}

pub(crate) fn build(lctx: &LayoutCtx, section: &ResolvedSection, scene: &mut KeyboardScene) {
    let (sx, sy) = lctx.spacing_for("number");
    let (ox, _r, bottom) = geometry::panel_outer_padding(lctx.is_tablet, lctx.is_landscape);

    let (left, rows, right) = match &section.layout {
        xime_config_core::resolved::SectionLayout::Panel { left, rows, right } => {
            (left.clone(), rows.clone(), right.clone())
        }
        _ => (Vec::new(), Vec::new(), Vec::new()),
    };
    if rows.is_empty() {
        return;
    }

    let stage = lctx.stage;
    let fonts = FontRoles::from_config(lctx.cfg, lctx.ctx);
    let gap = 2.0; // 列间距
    let usable = (stage.w - 2.0 * ox - 2.0 * gap).max(0.0);
    let cols = distribute(usable, &[0.8, 3.4, 0.8]);
    let left_x = stage.x + ox;
    let mid_x = left_x + cols[0].1 + gap;
    let right_x = mid_x + cols[1].1 + gap;
    let top = stage.y;
    let content_h = (stage.h - bottom).max(0.0);

    // ── 左列：键柱区（3）+ 底部单键（1），垂直间距 4dp ──
    if !left.is_empty() {
        let vgap = 4.0;
        let total = content_h - vgap;
        let pillar_h = total * 3.0 / 4.0;
        let bottom_h = total * 1.0 / 4.0;

        // 键柱（除末项外均为纵向键柱）
        let pillars: Vec<&ResolvedRow> = if left.len() > 1 {
            left.iter().take(left.len() - 1).collect()
        } else {
            Vec::new()
        };
        let n = pillars.len().max(1);
        let pillar_spans = distribute(pillar_h, &vec![1.0; n]);
        for (pi, pillar) in pillars.iter().enumerate() {
            let (py, ph) = pillar_spans[pi.min(pillar_spans.len() - 1)];
            // 整块键柱区内缩内衬
            let block = Rect {
                x: left_x + sx,
                y: top + py + sy,
                w: (cols[0].1 - 2.0 * sx).max(0.0),
                h: (ph - 2.0 * sy).max(0.0),
            };
            let keys = pillar_keys(pillar);
            let m = keys.len().max(1);
            let kh = block.h / m as f32;
            let radius = lctx.corner_radius_for("number");
            for (ki, kid) in keys.iter().enumerate() {
                let first = ki == 0;
                let last = ki == m - 1;
                let radii = [
                    if first { radius } else { 0.0 },
                    if first { radius } else { 0.0 },
                    if last { radius } else { 0.0 },
                    if last { radius } else { 0.0 },
                ];
                emit_value_key(
                    lctx,
                    section,
                    &fonts,
                    kid,
                    Rect {
                        x: block.x,
                        y: block.y + ki as f32 * kh,
                        w: block.w,
                        h: kh,
                    },
                    radii,
                    true,
                    18.0,
                    scene,
                );
            }
        }

        // 底部单键（左列末项）
        if let Some(last) = left.last() {
            let keys = pillar_keys(last);
            if let Some(kid) = keys.first() {
                emit_value_key(
                    lctx,
                    section,
                    &fonts,
                    kid,
                    Rect {
                        x: left_x,
                        y: top + pillar_h + vgap,
                        w: cols[0].1,
                        h: bottom_h,
                    },
                    [lctx.corner_radius_for("number"); 4],
                    false,
                    16.0,
                    scene,
                );
            }
        }
    }

    // ── 中列 rows ──
    let row_h = content_h / rows.len() as f32;
    for (ri, row) in rows.iter().enumerate() {
        let weights: Vec<f32> = row
            .keys
            .iter()
            .map(|k| {
                section
                    .keys
                    .get(&k.id)
                    .and_then(|b| b.width)
                    .filter(|w| *w > 0.0)
                    .map(|w| w as f32)
                    .unwrap_or(1.0)
            })
            .collect();
        let spans = distribute(cols[1].1, &weights);
        for (ki, k) in row.keys.iter().enumerate() {
            let (x, w) = spans[ki];
            emit_value_key(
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
                [lctx.corner_radius_for("number"); 4],
                false,
                16.0,
                scene,
            );
        }
    }

    // ── 右列 ──
    if !right.is_empty() {
        let weights: Vec<f32> = right
            .iter()
            .map(|r| {
                let id = pillar_keys(r).first().cloned().unwrap_or_default();
                super::geometry::t9_key_weight(&id, section.keys.get(&id).and_then(|b| b.width))
            })
            .collect();
        let spans = distribute(content_h, &weights);
        for (i, r) in right.iter().enumerate() {
            let (y, h) = spans[i];
            if let Some(kid) = pillar_keys(r).first() {
                emit_value_key(
                    lctx,
                    section,
                    &fonts,
                    kid,
                    Rect {
                        x: right_x,
                        y: top + y,
                        w: cols[2].1,
                        h,
                    },
                    [lctx.corner_radius_for("number"); 4],
                    false,
                    16.0,
                    scene,
                );
            }
        }
    }

    attach_gestures(scene, section);
}

/// 行内键 id（面板列项通常单键；键柱合并组按 parts 展开）。
fn pillar_keys(row: &ResolvedRow) -> Vec<String> {
    row.keys
        .iter()
        .flat_map(|k| {
            if k.merged && !k.parts.is_empty() {
                k.parts.clone()
            } else {
                vec![k.id.clone()]
            }
        })
        .collect()
}

/// 值键/功能键发射（columns 面板）。
#[allow(clippy::too_many_arguments)]
fn emit_value_key(
    lctx: &LayoutCtx,
    section: &ResolvedSection,
    fonts: &FontRoles,
    id: &str,
    cell_rect: Rect,
    radii: [f32; 4],
    pillar: bool,
    size: f32,
    scene: &mut KeyboardScene,
) {
    let (sx, sy) = if pillar {
        // 键柱：整块已内衬，柱内键无间隙
        (0.0, 0.0)
    } else {
        lctx.spacing_for("number")
    };
    let cap = if pillar {
        cell_rect
    } else {
        KeyCell::inset(cell_rect, sx, sy)
    };
    let style = lctx.key_style(section, id);
    // 数字面板（Xime PanelKeyCell/PanelTextCell）：功能键 special 底
    // （back/delete/emoji/enter/open_symbols/space_bar），值键（数字/运算符）
    // 走 keyBackgroundColor 普通底
    let special = matches!(
        id,
        "back" | "back_right" | "delete" | "emoji" | "enter" | "open_symbols" | "space_bar"
    );
    let bg = lctx.keycap_bg(&style, special);
    let text_color = lctx.keycap_text(&style, special);
    let radius = if pillar {
        lctx.corner_radius_for("number")
    } else {
        lctx.key_corner("number", &style, false)
    };
    let content = key_content(lctx, section, fonts, id, cap, text_color, size, pillar);
    let cell = KeyCell {
        id: id.to_string(),
        rect: cell_rect,
        cap,
        radii,
        bg,
        text_color,
        special,
        shadow: if pillar { None } else { lctx.shadow(radius) },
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
