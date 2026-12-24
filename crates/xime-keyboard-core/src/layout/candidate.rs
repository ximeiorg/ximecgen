//! 候选栏（`docs/layout-geometry.md` §9、theme-color-rules §6）。
//!
//! 高度 44dp、水平内边距 8dp；背景透明（由键盘背景提供）；候选 19sp、
//! 选中背景 = `candidate_selected_bg` ?: accent 20%、圆角 5dp。
//! 条目宽度用 core 估算（渲染器精确 shaping，仅影响盒子/选中背景）。

use crate::ir::{Node, Rect, RoundedRectNode, TextAlign, TextNode, TextVAlign};
use crate::PreviewContext;
use xime_config_core::resolved::ResolvedConfig;

use super::geometry::{CANDIDATE_BAR_HEIGHT, CANDIDATE_BAR_PADDING_X};
use super::palette::{apply_alpha, KeyboardPalette};
use super::{estimate_text_width, FontRoles};

/// 构建候选栏；返回占用高度（无候选 = 0）。
pub(crate) fn build(
    layer: &mut Vec<Node>,
    cfg: &ResolvedConfig,
    ctx: &PreviewContext,
    palette: &KeyboardPalette,
    width_dp: f32,
) -> f32 {
    let Some(bar) = ctx.candidate_bar.as_ref() else {
        return 0.0;
    };
    let items: Vec<String> = bar.items.iter().take(20).cloned().collect();
    if items.is_empty() {
        return CANDIDATE_BAR_HEIGHT;
    }
    let h = CANDIDATE_BAR_HEIGHT;
    let fonts = FontRoles::from_config(cfg, ctx);
    let size = super::geometry::CANDIDATE_TEXT_SIZE;

    let mut x = CANDIDATE_BAR_PADDING_X;
    for (i, item) in items.iter().enumerate() {
        let selected = bar.selected == Some(i);
        let text_w = estimate_text_width(item, size);
        let item_w = text_w + 8.0; // horizontal 4dp × 2
        if x + item_w > width_dp - CANDIDATE_BAR_PADDING_X {
            break; // 越界截断（近似）
        }
        if selected {
            let bg = palette
                .candidate_selected_bg
                .unwrap_or(apply_alpha(palette.accent, 0.2));
            layer.push(Node::RoundedRect(RoundedRectNode {
                rect: Rect {
                    x,
                    y: (h - 28.0) / 2.0,
                    w: item_w,
                    h: 28.0,
                },
                radii: [5.0; 4],
                fill: crate::ir::Fill::Color(bg),
                opacity: 1.0,
                shadow: None,
                rim: None,
                blur_radius: None,
            }));
        }
        let color = if selected {
            palette.candidate_selected_text
        } else {
            palette.candidate_text
        };
        layer.push(Node::Text(TextNode {
            text: item.clone(),
            rect: Rect {
                x,
                y: 0.0,
                w: item_w,
                h,
            },
            font_family: fonts.candidate.map(str::to_string),
            font_size: size,
            bold: selected,
            color,
            align: TextAlign::Center,
            vertical: TextVAlign::Center,
            max_lines: 1,
            ellipsize: true,
        }));
        x += item_w + 2.0; // 条目间距（近似）
    }
    h
}
