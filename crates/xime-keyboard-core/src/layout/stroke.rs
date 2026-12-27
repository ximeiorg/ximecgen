//! 笔画键盘（`docs/layout-geometry.md` §6 StrokeKeyboardLayout）。
//!
//! 三列 0.8 / 3.2 / 0.9（列间 4dp，横屏手机 2dp）；左列 = 符号面板（weight 3，
//! side_symbols 默认 `。？！~`，支持 `keys.side_symbols` 整块外观）+ 符号按钮
//! （weight 1，special）；主区 4 行：`一 丨 丿` / `丶 乛 *` / `分词 ， 英` /
//! `123 空格(1.8) .`；右列 0.9：delete(1) / clear(1) / enter(2, 确定)。

use crate::ir::{KeyboardScene, Rect, TextAlign};
use xime_config_core::resolved::ResolvedSection;

use super::geometry;
use super::t9::emit_t9_key;
use super::{attach_gestures, distribute, emit_key, text_node, FontRoles, KeyCell, LayoutCtx};

/// 主区固定 4 行（键 id = 键面标签；配置可覆盖手势/外观/配色）。
fn stroke_rows() -> Vec<Vec<(&'static str, f32)>> {
    vec![
        vec![("一", 1.0), ("丨", 1.0), ("丿", 1.0)],
        vec![("丶", 1.0), ("乛", 1.0), ("*", 1.0)],
        vec![("分词", 1.0), ("，", 1.0), ("英", 1.0)],
        vec![("number", 1.0), ("space", 1.8), (".", 1.0)],
    ]
}

pub(crate) fn build(lctx: &LayoutCtx, section: &ResolvedSection, scene: &mut KeyboardScene) {
    let (sx, sy) = lctx.spacing_for("stroke");
    let (ox, _r, bottom) = geometry::panel_outer_padding(lctx.is_tablet, lctx.is_landscape);

    let stage = lctx.stage;
    let fonts = FontRoles::from_config(lctx.cfg, lctx.ctx);
    let compact = lctx.is_landscape && !lctx.is_tablet;
    let gap = if compact { 2.0 } else { 4.0 };
    let usable = (stage.w - 2.0 * ox - 2.0 * gap).max(0.0);
    let cols = distribute(usable, &[0.8, 3.2, 0.9]);
    let left_x = stage.x + ox;
    let mid_x = left_x + cols[0].1 + gap;
    let right_x = mid_x + cols[1].1 + gap;
    let top = stage.y;
    let content_h = (stage.h - bottom).max(0.0);
    let radius = lctx.corner_radius_for("stroke");
    let main_size = if compact { 13.0 } else { 16.0 };

    // ── 左列：符号面板（3）+ 符号按钮（1）──
    let vgap = gap;
    let total = content_h - vgap;
    let panel_h = total * 3.0 / 4.0;
    let btn_h = total * 1.0 / 4.0;

    let panel_rect = Rect {
        x: left_x,
        y: top,
        w: cols[0].1,
        h: panel_h,
    };
    let cap = KeyCell::inset(panel_rect, sx, sy);
    let style = lctx.key_style_binding(section.keys.get("side_symbols"));
    // Xime StrokeKeyboardLayout：sidePanelBackground = keyBackgroundColor 普通底
    let bg = lctx.keycap_bg(&style, false);
    let text_color = lctx.keycap_text(&style, false);
    let symbols = if section.side_symbols.is_empty() {
        vec![
            "。".to_string(),
            "？".to_string(),
            "！".to_string(),
            "~".to_string(),
        ]
    } else {
        section.side_symbols.clone()
    };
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
                13.0,
                text_color,
                fonts.label,
                false,
                TextAlign::Center,
            ));
        }
    } else {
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
                13.0,
                text_color,
                fonts.label,
                false,
                TextAlign::Center,
            ));
            y += 32.0;
        }
    }
    emit_key(
        lctx,
        &section.id,
        &mut scene.layers.keys,
        &mut scene.keys,
        KeyCell {
            id: "side_symbols".into(),
            rect: panel_rect,
            cap,
            radii: [radius; 4],
            bg,
            text_color,
            special: false,
            shadow: lctx.shadow(radius),
            rim: if lctx.palette.glass && lctx.palette.rim > 0.0 {
                Some(lctx.palette.rim)
            } else {
                None
            },
        },
        content,
    );

    emit_t9_key(
        lctx,
        section,
        &fonts,
        "symbol",
        Rect {
            x: left_x,
            y: top + panel_h + vgap,
            w: cols[0].1,
            h: btn_h,
        },
        radius,
        13.0,
        scene,
    );

    // ── 主区 4 行 ──
    let rows = stroke_rows();
    let row_h = content_h / rows.len() as f32;
    for (ri, row) in rows.iter().enumerate() {
        let weights: Vec<f32> = row.iter().map(|(_, w)| *w).collect();
        let spans = distribute(cols[1].1, &weights);
        for (ki, (id, _)) in row.iter().enumerate() {
            let (x, w) = spans[ki];
            emit_t9_key(
                lctx,
                section,
                &fonts,
                id,
                Rect {
                    x: mid_x + x,
                    y: stage.y + ri as f32 * row_h,
                    w,
                    h: row_h,
                },
                radius,
                main_size,
                scene,
            );
        }
    }

    // ── 右列：delete(1) / clear(1) / enter(2) ──
    let right_weights = [1.0f32, 1.0, 2.0];
    let total_r = content_h - vgap * 2.0;
    let spans = distribute(total_r.max(0.0), &right_weights);
    for (i, id) in ["delete", "clear", "enter"].iter().enumerate() {
        let (y, h) = spans[i];
        emit_t9_key(
            lctx,
            section,
            &fonts,
            id,
            Rect {
                x: right_x,
                y: top + y,
                w: cols[2].1,
                h,
            },
            radius,
            main_size,
            scene,
        );
    }

    attach_gestures(scene, section);
}

#[cfg(test)]
mod tests {
    #[test]
    fn rows_shape() {
        assert_eq!(super::stroke_rows().len(), 4);
        assert_eq!(super::stroke_rows()[3][1].1, 1.8); // 空格权重
    }
}
