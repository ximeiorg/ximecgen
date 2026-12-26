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
        // 空闲态：品牌 logo（左）+ 工具栏图标占位（右）——
        // 候选栏开放配置后由用户内容替换，当前为静态占位
        build_idle(layer, palette, width_dp, CANDIDATE_BAR_HEIGHT);
        return CANDIDATE_BAR_HEIGHT;
    }
    let h = CANDIDATE_BAR_HEIGHT;
    let fonts = FontRoles::from_config(cfg, ctx);
    let size = super::geometry::CANDIDATE_TEXT_SIZE;

    // 栏底色（Xime getCandidateBarBackgroundColor：scheme > 全局 > 透明；
    // pick 已含两级回退，null = 不画、透出键盘背景）
    push_bar_bg(layer, palette, width_dp, h);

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

/// 候选栏底色节点（有配置才画；压层底）。
fn push_bar_bg(layer: &mut Vec<Node>, palette: &KeyboardPalette, width_dp: f32, h: f32) {
    let Some(bg) = palette.candidate_bar_bg else {
        return;
    };
    layer.push(Node::RoundedRect(RoundedRectNode {
        rect: Rect {
            x: 0.0,
            y: 0.0,
            w: width_dp,
            h,
        },
        radii: [0.0; 4],
        fill: crate::ir::Fill::Color(bg),
        opacity: 1.0,
        shadow: None,
        rim: None,
        blur_radius: None,
    }));
}

/// 空闲态候选栏：左侧品牌徽标方块 + X，右侧三个工具栏图标占位。
fn build_idle(layer: &mut Vec<Node>, palette: &KeyboardPalette, width_dp: f32, h: f32) {
    push_bar_bg(layer, palette, width_dp, h);
    // 品牌徽标（28dp 圆角方块，紫底白 X）
    let logo = 28.0;
    let ly = (h - logo) / 2.0;
    layer.push(Node::RoundedRect(RoundedRectNode {
        rect: Rect {
            x: CANDIDATE_BAR_PADDING_X,
            y: ly,
            w: logo,
            h: logo,
        },
        radii: [7.0; 4],
        fill: crate::ir::Fill::Color(0x78_28C8),
        opacity: 1.0,
        shadow: None,
        rim: None,
        blur_radius: None,
    }));
    layer.push(Node::Text(TextNode {
        text: "X".into(),
        rect: Rect {
            x: CANDIDATE_BAR_PADDING_X,
            y: ly,
            w: logo,
            h: logo,
        },
        font_family: None,
        font_size: 15.0,
        bold: true,
        color: 0xFF_FF_FF,
        align: TextAlign::Center,
        vertical: TextVAlign::Center,
        max_lines: 1,
        ellipsize: false,
    }));
    // 工具栏图标占位（右侧三个 24dp 圆角块 + 字形；开放配置后换成真图标）
    let iw = 24.0;
    let gap = 6.0;
    let glyphs = ["☺", "⚙", "⧉"];
    let iy = (h - iw) / 2.0;
    let bg = apply_alpha(palette.accent, 0.18);
    for (i, g) in glyphs.iter().enumerate() {
        let x = width_dp - CANDIDATE_BAR_PADDING_X - iw - (2 - i) as f32 * (iw + gap);
        layer.push(Node::RoundedRect(RoundedRectNode {
            rect: Rect {
                x,
                y: iy,
                w: iw,
                h: iw,
            },
            radii: [8.0; 4],
            fill: crate::ir::Fill::Color(bg),
            opacity: 1.0,
            shadow: None,
            rim: None,
            blur_radius: None,
        }));
        layer.push(Node::Text(TextNode {
            text: (*g).to_string(),
            rect: Rect {
                x,
                y: iy,
                w: iw,
                h: iw,
            },
            font_family: None,
            font_size: 12.0,
            bold: false,
            color: palette.candidate_text,
            align: TextAlign::Center,
            vertical: TextVAlign::Center,
            max_lines: 1,
            ellipsize: false,
        }));
    }
}
