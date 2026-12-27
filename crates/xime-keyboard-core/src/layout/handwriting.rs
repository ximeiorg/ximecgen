//! 手写键盘（`docs/layout-geometry.md` §7 HandwritingKeyboardLayout）。
//!
//! 画布占满剩余区域；右侧标点列宽 56dp（`，。？！删除`，SpaceEvenly，
//! 默认底色 0x12000000）+ 底栏高 48dp（symbol/number/space/ime_switch/enter，
//! 权重 1/0.7/1.8/0.7/1）；键内衬 1dp、间隙 4dp、字号 16sp；平板整体 ×1.35。

use crate::ir::{KeyboardScene, Node, Rect, TextAlign};
use xime_config_core::resolved::ResolvedSection;

use super::geometry;
use super::{attach_gestures, distribute, emit_key, text_node, FontRoles, KeyCell, LayoutCtx};

/// 默认标点列（delete 显示「删除」文案）。
const PUNCTUATION: [(&str, &str); 5] = [
    ("，", "，"),
    ("。", "。"),
    ("？", "？"),
    ("！", "！"),
    ("删除", "delete"),
];

/// 底栏项（id, 文案, 权重, special）。
const BOTTOM_BAR: [(&str, &str, f32, bool); 5] = [
    ("symbol", "符号", 1.0, true),
    ("number", "123", 0.7, false),
    ("space", "空格", 1.8, false),
    ("ime_switch", "ABC", 0.7, false),
    ("enter", "换行", 1.0, true),
];

pub(crate) fn build(lctx: &LayoutCtx, section: &ResolvedSection, scene: &mut KeyboardScene) {
    let fonts = FontRoles::from_config(lctx.cfg, lctx.ctx);
    let tablet_scale = if lctx.is_tablet {
        geometry::TABLET_HINT_EXTRA_SCALE
    } else {
        1.0
    };
    let sheet_w = 56.0 * tablet_scale; // 标点列宽
    let bar_h = 48.0 * tablet_scale; // 底栏高
    let gap = 4.0 * tablet_scale; // 键间距
    let pad = 1.0 * tablet_scale; // 键面内衬
    let side = if lctx.is_tablet { 16.0 } else { 4.0 }; // 侧边留白
    let size = 16.0 * tablet_scale;
    let radius = lctx.corner_radius_for("handwriting");
    let stage = lctx.stage;

    // ── 右侧标点列 ──
    // padding(end=gap, top=gap, bottom=bar+gap)；列内 SpaceEvenly
    let col_x = stage.x + stage.w - side - sheet_w;
    let col = Rect {
        x: col_x,
        y: stage.y + gap,
        w: sheet_w,
        h: (stage.h - gap - bar_h - gap).max(0.0),
    };
    let item_h = col.h / PUNCTUATION.len() as f32;
    for (i, (label, id)) in PUNCTUATION.iter().enumerate() {
        let cell_rect = Rect {
            x: col_x,
            y: col.y + i as f32 * item_h,
            w: sheet_w,
            h: item_h,
        };
        emit_chrome_key(
            lctx,
            section,
            &fonts,
            id,
            label,
            cell_rect,
            pad,
            radius,
            size,
            0x12_00_00_00,
            false,
            scene,
        );
    }

    // ── 底栏 ──
    // padding(start/end=side, bottom=gap)，spacedBy(gap)
    let bar = Rect {
        x: stage.x + side,
        y: stage.y + stage.h - bar_h - gap,
        w: stage.w - 2.0 * side,
        h: bar_h,
    };
    let weights: Vec<f32> = BOTTOM_BAR.iter().map(|(_, _, w, _)| *w).collect();
    let n = BOTTOM_BAR.len();
    let usable = bar.w - gap * (n - 1) as f32;
    let spans = distribute(usable, &weights);
    let mut x = bar.x;
    for (i, (id, label, _w, special)) in BOTTOM_BAR.iter().enumerate() {
        let cell_rect = Rect {
            x,
            y: bar.y,
            w: spans[i].1,
            h: bar.h,
        };
        // symbol/enter special 底色（默认 keyBg；special 项用 special 色）
        let default_bg = if *special {
            lctx.palette.special_bg
        } else {
            lctx.palette.key_bg
        };
        emit_chrome_key(
            lctx, section, &fonts, id, label, cell_rect, pad, radius, size, default_bg, *special,
            scene,
        );
        x += spans[i].1 + gap;
    }

    // 画布区：剩余区域（示意，无键面；笔迹 2.4+ 渲染）
    // （不产节点——背景层即画布底）

    attach_gestures(scene, section);
    let _ = Node::Group;
}

/// 手写 chrome 键发射（完整按键级外观支持）。
#[allow(clippy::too_many_arguments)]
fn emit_chrome_key(
    lctx: &LayoutCtx,
    section: &ResolvedSection,
    fonts: &FontRoles,
    id: &str,
    default_label: &str,
    cell_rect: Rect,
    pad: f32,
    radius: f32,
    size: f32,
    default_bg: u32,
    special: bool,
    scene: &mut KeyboardScene,
) {
    let cap = KeyCell::inset(cell_rect, pad, pad);
    let style = lctx.key_style(section, id);
    // 按键级背景覆盖优先，否则组件默认底色
    let bg = style
        .background
        .map(|b| super::apply_alpha(b, lctx.palette.glass_key_alpha(b)))
        .unwrap_or(default_bg);
    let text_color = lctx.keycap_text(&style, special);
    let label = section
        .keys
        .get(id)
        .and_then(|b| b.tap.as_ref())
        .map(|a| a.display_text().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default_label.to_string());
    let content = vec![text_node(
        &label,
        cap,
        size,
        text_color,
        fonts.key,
        false,
        TextAlign::Center,
    )];
    emit_key(
        lctx,
        &section.id,
        &mut scene.layers.keys,
        &mut scene.keys,
        KeyCell {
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
        },
        content,
    );
}
