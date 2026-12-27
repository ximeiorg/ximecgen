//! 行布局键盘（`docs/layout-geometry.md` §2/§4）：
//! - QWERTY 全键盘（qwerty/qwerty_en/合并键段/自定义全键盘段）；
//! - 常用符号面板（`common_symbols` rows 模式）。
//!
//! 共用行/键几何；差异在内衬名、字号档与功能键呈现。

use crate::ir::{KeyboardScene, Node, Rect, TextAlign};
use xime_config_core::resolved::{ButtonLayout, ResolvedSection, SectionLayout};
use xime_config_core::rows::{ResolvedRow, RowAlign, RowKey};

use super::apply_alpha;
use super::geometry::{self, text_len};
use super::{
    attach_gestures, button_layout, default_qwerty_rows, distribute, emit_key, estimate_text_width,
    main_icon, main_label, text_node, truncate, FontRoles, KeyCell, LayoutCtx,
};

/// 行面板模式（常用符号）判定：段名为 common_symbols（含平板变体）。
fn is_symbol_panel(section: &ResolvedSection) -> bool {
    let id = section.id.strip_suffix("_tablet").unwrap_or(&section.id);
    id == "common_symbols"
}

/// 行规范化（`normalizeQwertyRows`）：最多 5 行；缺行按默认同索引补；
/// 全空回落默认 4 行。
fn normalize_rows(rows: &[ResolvedRow]) -> Vec<ResolvedRow> {
    let defaults: Vec<ResolvedRow> = default_qwerty_rows()
        .into_iter()
        .map(|keys| ResolvedRow {
            keys: keys
                .into_iter()
                .map(|id| RowKey {
                    id: id.to_string(),
                    merged: false,
                    parts: Vec::new(),
                })
                .collect(),
            ..Default::default()
        })
        .collect();
    let mut out: Vec<ResolvedRow> = rows.to_vec();
    if out.iter().all(|r| r.keys.is_empty()) {
        return defaults;
    }
    out.truncate(5);
    while out.len() < defaults.len() && out.len() < 5 {
        out.push(defaults[out.len()].clone());
    }
    out.retain(|r| !r.keys.is_empty());
    out
}

pub(crate) fn build(lctx: &LayoutCtx, section: &ResolvedSection, scene: &mut KeyboardScene) {
    let panel = is_symbol_panel(section);
    let (sx, sy) = if panel {
        lctx.spacing_for("symbol")
    } else {
        lctx.spacing_for("qwerty")
    };
    // 外围留白：面板 panelOuterPadding / 全键盘 outer_padding（两侧 + 底部）
    let (ox, bottom_pad) = if panel {
        let (l, _r, b) = geometry::panel_outer_padding(lctx.is_tablet, lctx.is_landscape);
        (l, b)
    } else {
        let (l, b) = geometry::outer_padding(lctx.is_tablet, lctx.is_landscape);
        (l, b)
    };

    let (rows, columns, row_align) = match &section.layout {
        SectionLayout::Rows {
            rows,
            columns,
            row_align,
        } => (rows.clone(), *columns, *row_align),
        _ => (Vec::new(), None, RowAlign::Uniform),
    };
    let rows = if panel { rows } else { normalize_rows(&rows) };
    if rows.is_empty() {
        return;
    }

    let stage = lctx.stage;
    let left = stage.x + ox;
    let content_w = (stage.w - 2.0 * ox).max(0.0);
    let content_h = (stage.h - bottom_pad).max(0.0);
    let row_h = content_h / rows.len() as f32;

    let first_row_keys = rows[0].keys.len().max(1);
    let fonts = FontRoles::from_config(lctx.cfg, lctx.ctx);
    let compact = !panel && button_layout(section) == ButtonLayout::Compact;
    let mut merged_position = 0usize;

    for (ri, row) in rows.iter().enumerate() {
        let row_y = stage.y + ri as f32 * row_h;

        // 行宽占比与水平居中（面板行恒满宽）
        let fraction = if panel {
            1.0
        } else {
            geometry::row_width_fraction(
                row,
                row_align,
                Some(columns.unwrap_or(first_row_keys as u32)),
                first_row_keys,
            )
        };
        let row_w = content_w * fraction;
        let row_x = left + (content_w - row_w) / 2.0;

        // 键宽权重
        let weights: Vec<f32> = row
            .keys
            .iter()
            .map(|k| {
                if panel {
                    // panelKeyWeight：width > 0 否则 1
                    section
                        .keys
                        .get(&k.id)
                        .and_then(|b| b.width)
                        .filter(|w| *w > 0.0)
                        .map(|w| w as f32)
                        .unwrap_or(1.0)
                } else if k.merged {
                    // 合并键作为普通键：无 width 配置 → 1
                    section
                        .keys
                        .get(&k.id)
                        .and_then(|b| b.width)
                        .filter(|w| *w > 0.0)
                        .map(|w| w as f32)
                        .unwrap_or(1.0)
                } else {
                    geometry::key_width(
                        &k.id,
                        section.keys.get(&k.id).and_then(|b| b.width),
                        super::is_function_key(&k.id),
                    )
                }
            })
            .collect();
        let spans = distribute(row_w, &weights);

        for (ki, key) in row.keys.iter().enumerate() {
            let (x, w) = spans[ki];
            let cell_rect = Rect {
                x: row_x + x,
                y: row_y,
                w,
                h: row_h,
            };
            let mut merged_pos = 0;
            if key.merged {
                merged_pos = merged_position;
                merged_position += 1;
            }
            build_key(
                lctx, section, &fonts, key, cell_rect, sx, sy, panel, compact, merged_pos, scene,
            );
        }
    }

    attach_gestures(scene, section);
}

/// 单键构建 + 发射。
#[allow(clippy::too_many_arguments)]
fn build_key(
    lctx: &LayoutCtx,
    section: &ResolvedSection,
    fonts: &FontRoles,
    key: &RowKey,
    cell_rect: Rect,
    sx: f32,
    sy: f32,
    panel: bool,
    compact: bool,
    merged_pos: usize,
    scene: &mut KeyboardScene,
) {
    let cap = KeyCell::inset(cell_rect, sx, sy);
    let id = key.id.clone();

    // 绑定回退：合并键默认手势
    let owned_binding;
    let binding = if !section.keys.contains_key(&id) && key.merged {
        owned_binding = xime_config_core::rows::merged_key_defaults(&id, merged_pos);
        Some(&owned_binding)
    } else {
        section.keys.get(&id)
    };
    let style = lctx.key_style(section, &id);
    let tap = binding.and_then(|b| b.tap.as_ref());

    let is_fn = super::is_function_key(&id);
    let special = if panel {
        panel_special(&id)
    } else {
        matches!(
            id.as_str(),
            "shift" | "delete" | "enter" | "mode_change" | "shift_left" | "shift_right" | "caps"
        )
    };
    let radius = lctx.key_corner("qwerty", &style, false);
    let radii = [radius; 4];
    let bg = lctx.keycap_bg(&style, special);
    let text_color = lctx.keycap_text(&style, special);
    let shadow = lctx.shadow(radius);
    let rim = if lctx.palette.glass && lctx.palette.rim > 0.0 {
        Some(lctx.palette.rim)
    } else {
        None
    };

    // 自适应缩放
    let cs = geometry::content_scale(cap.h);
    let hint_extra = if lctx.is_tablet {
        geometry::TABLET_HINT_EXTRA_SCALE
    } else {
        1.0
    };
    let hint_size = 9.0 * geometry::hint_scale(cs) * hint_extra;
    let hint_offset = geometry::hint_offset(cs);
    // 横屏/矮键（h≈40dp）时 54dp 键的偏移会把提示行顶出键帽——钳进帽内
    let up_y = (cap.y + cap.h / 2.0 - hint_offset - hint_size).max(cap.y + 1.0);
    let down_y = (cap.y + cap.h / 2.0 + hint_offset).min(cap.y + cap.h - hint_size * 1.4 - 1.0);

    let mut content: Vec<Node> = Vec::new();

    if !panel && id == "space" {
        // 空格插画（app SpaceKey customArt FillBounds 无 tint）：自定义 icon
        // 整键面替文案
        if let Some(src) = custom_icon(binding) {
            content.push(Node::Image(crate::ir::ImageNode {
                src,
                rect: cell_rect,
                fit: crate::ir::ImageFit::Fill,
                overlay_alpha: None,
            }));
        } else {
            // 空格键：主文案（英文态 "English"；中文态 = 引擎方案名 schemaName，
            // Xime SpaceKey 14sp——静态预览无引擎，兜底内置默认方案「明月拼音」
            // luna_pinyin；左下另有「空格」10sp α0.3，勿重复）
            let label = if lctx.ctx.is_ascii {
                "English".to_string()
            } else {
                "明月拼音".to_string()
            };
            content.push(text_node(
                &label,
                cap,
                14.0 * cs,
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
    } else if let Some(icon) = main_icon(tap).or_else(|| builtin_icon(lctx, &id)) {
        // 图标键
        // Xime iconSize 固定 20dp（不随 contentScale 放大）
        let size = if compact { 16.0 } else { 20.0 };
        let src = custom_icon(binding);
        content.push(Node::Icon(crate::ir::IconNode {
            icon,
            rect: Rect {
                x: cap.x + (cap.w - size) / 2.0,
                y: cap.y + (cap.h - size) / 2.0,
                w: size,
                h: size,
            },
            color: text_color,
            src,
        }));
    } else if let Some(src) = custom_icon(binding) {
        // 文本键图标覆盖（app customKeyIcon）：keys.<id>.icon 替键面文字，20dp 单色
        let size = if compact { 16.0 } else { 20.0 };
        content.push(Node::Icon(crate::ir::IconNode {
            icon: crate::ir::IconId::Space,
            rect: Rect {
                x: cap.x + (cap.w - size) / 2.0,
                y: cap.y + (cap.h - size) / 2.0,
                w: size,
                h: size,
            },
            color: text_color,
            src: Some(src),
        }));
    } else {
        // 文本键
        let tap_label = main_label(tap);
        // 面板功能键文案（Xime）：值键 PanelTextCell 硬编码内置文本
        //（123/符号/空格，配置 label 不上键面）；其余 FunctionKeyCell/EnterCell
        // = tap label 优先、内置文案兜底（enter → 确定）
        let label = if is_fn && panel {
            if matches!(
                id.as_str(),
                "number" | "open_symbols" | "symbol" | "space_bar" | "space_key"
            ) {
                fn_text_default(&id).unwrap_or(id.as_str()).to_string()
            } else {
                tap_label
                    .clone()
                    .or_else(|| fn_text_default(&id).map(str::to_string))
                    .unwrap_or_else(|| id.clone())
            }
        } else {
            tap_label
                .clone()
                .or_else(|| {
                    if key.merged || !is_fn || panel {
                        // 自定义/合并/面板键：键面 = id
                        Some(id.clone())
                    } else {
                        fn_text_default(&id).map(str::to_string)
                    }
                })
                .unwrap_or_default()
        };
        // 键面大小写（Xime）：
        // 中文态 getKeyDisplayLabel——无 label 回退 id 大写、含字母 label 一律全大写；
        // ascii 态 asciiKeyFaceText——提交值跟随 shift（按下转大写），
        // 显式 label ≠ 提交值时保留原样。
        let shifted = lctx.ctx.shift != crate::ShiftState::Off;
        let label = if !lctx.ctx.is_ascii {
            if label.chars().any(|c| c.is_ascii_alphabetic()) {
                label.to_uppercase()
            } else {
                label
            }
        } else if shifted
            && tap_label
                .as_deref()
                .is_none_or(|t| t.eq_ignore_ascii_case(&label))
        {
            label.to_uppercase()
        } else {
            label
        };
        if !label.is_empty() {
            let size_base = if panel {
                if is_fn {
                    14.0
                } else {
                    20.0
                }
            } else if text_len(&label) > 2 {
                14.0
            } else {
                18.0
            };
            let bold = text_len(&label) > 2;
            let size = if panel { size_base } else { size_base * cs };
            let (rect, align) = if compact {
                (
                    Rect {
                        x: cap.x + 4.0,
                        y: cap.y + 2.0,
                        w: cap.w - 8.0,
                        h: cap.h / 2.0,
                    },
                    TextAlign::Left,
                )
            } else {
                (cap, TextAlign::Center)
            };
            content.push(text_node(
                &label, rect, size, text_color, fonts.key, bold, align,
            ));
        }
    }

    // 滑动手势提示（面板值键无滑动；参数对齐 Xime KeyButton.kt 提示三件套）
    if !panel {
        let has_icon = main_icon(tap).or_else(|| builtin_icon(lctx, &id)).is_some();
        if has_icon {
            // 图标键（delete 等）：单提示槽 swipeText（Xime SwipeableIconKeyButton
            // 只画这一个；上/下 label 只进气泡不上键帽）。默认文案「清空」（s_qingkong）。
            let swipe_text = binding
                .and_then(|b| b.swipe_right.as_ref())
                .filter(|a| a.display != xime_config_core::gesture::DisplayMode::Bubble)
                .and_then(|a| {
                    let t = a.hint_text();
                    (!t.is_empty()).then(|| t.to_string())
                });
            let label = truncate(swipe_text.as_deref().unwrap_or("清空"), 4);
            if !label.is_empty() && (swipe_text.is_some() || id == "delete") {
                let w = (estimate_text_width(&label, hint_size) + 4.0).min(cap.w);
                content.push(text_node(
                    &label,
                    Rect {
                        x: cap.x + (cap.w - w) / 2.0,
                        y: up_y,
                        w,
                        h: hint_size * 1.4,
                    },
                    hint_size,
                    apply_alpha(text_color, if lctx.is_tablet { 0.72 } else { 0.5 }),
                    fonts.label,
                    false,
                    TextAlign::Center,
                ));
            }
        } else {
            // 上滑：≤4 字符，中心上方，Medium（Xime swipeUpKeyLabel）
            if let Some(a) = binding.and_then(|b| b.swipe_up.as_ref()) {
                if a.display != xime_config_core::gesture::DisplayMode::Bubble {
                    let label = truncate(a.hint_text(), 4);
                    if !label.is_empty() {
                        let w = (estimate_text_width(&label, hint_size) + 4.0).min(cap.w);
                        content.push(text_node(
                            &label,
                            Rect {
                                x: cap.x + (cap.w - w) / 2.0,
                                y: up_y,
                                w,
                                h: hint_size * 1.4,
                            },
                            hint_size,
                            apply_alpha(text_color, if lctx.is_tablet { 0.72 } else { 0.6 }),
                            fonts.label,
                            true,
                            TextAlign::Center,
                        ));
                    }
                }
            }
            // 下滑：≤4 字符，中心下方，Normal（Xime swipeDownKeyLabel）
            if let Some(a) = binding.and_then(|b| b.swipe_down.as_ref()) {
                if a.display != xime_config_core::gesture::DisplayMode::Bubble {
                    let label = truncate(a.hint_text(), 4);
                    if !label.is_empty() {
                        let w = estimate_text_width(&label, hint_size).min(cap.w - 4.0);
                        content.push(text_node(
                            &label,
                            Rect {
                                x: cap.x + (cap.w - w) / 2.0,
                                y: down_y,
                                w,
                                h: hint_size * 1.4,
                            },
                            hint_size,
                            apply_alpha(text_color, 0.5),
                            fonts.label,
                            false,
                            TextAlign::Center,
                        ));
                    }
                }
            }
        }
        // 左右滑：键边缘空档（Xime SwipeSideHint ≤3 字）
        for (action, align) in [
            (binding.and_then(|b| b.swipe_left.as_ref()), TextAlign::Left),
            (
                binding.and_then(|b| b.swipe_right.as_ref()),
                TextAlign::Right,
            ),
        ] {
            if let Some(a) = action {
                if a.display != xime_config_core::gesture::DisplayMode::Bubble {
                    let label = truncate(a.hint_text(), 3);
                    if !label.is_empty() {
                        let w = (estimate_text_width(&label, hint_size) + 4.0).min(cap.w / 2.0);
                        let x = if align == TextAlign::Left {
                            cap.x + 2.0
                        } else {
                            cap.x + cap.w - w - 2.0
                        };
                        content.push(text_node(
                            &label,
                            Rect {
                                x,
                                y: cap.y,
                                w,
                                h: cap.h,
                            },
                            hint_size,
                            apply_alpha(text_color, 0.5),
                            fonts.label,
                            false,
                            align,
                        ));
                    }
                }
            }
        }
    }

    let cell = KeyCell {
        id: id.clone(),
        rect: cell_rect,
        cap,
        radii,
        bg,
        text_color,
        special,
        shadow,
        rim,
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

/// 功能键内置图标（无配置 label/icon 时；对齐 Xime KeyboardLayout.kt 的
/// PanelActionCell/图标映射——漏一项就是一颗空白键帽）。
pub(super) fn builtin_icon(lctx: &LayoutCtx, id: &str) -> Option<crate::ir::IconId> {
    use crate::ir::IconId;
    Some(match id {
        "shift" | "shift_left" | "shift_right" => {
            if lctx.ctx.shift == crate::ShiftState::Caps {
                IconId::ShiftCaps
            } else {
                IconId::Shift
            }
        }
        "caps" => IconId::ShiftCaps,
        "tab" => IconId::Tab,
        "delete" => IconId::Delete,
        "earth" => IconId::Earth,
        "symbol" => IconId::Symbol,
        "emoji" => IconId::Emoji,
        "voice" => IconId::Voice,
        "cursor_left" => IconId::CursorLeft,
        "cursor_right" => IconId::CursorRight,
        "back" | "back_right" => IconId::Back,
        _ => return None,
    })
}

pub(super) use builtin_icon as builtin_icon_pub;

/// 按键级自定义图标（Q-35 `keys.<id>.icon`，单色 20dp tint）；
/// 空格键宽幅插画另走 `Node::Image` Fill（app SpaceKey customArt）。
pub(crate) fn custom_icon(
    binding: Option<&xime_config_core::gesture::KeyBinding>,
) -> Option<String> {
    binding.and_then(|b| b.icon.as_deref()).map(str::to_string)
}

/// 面板功能键特殊底色（layout-geometry §4）。
fn panel_special(id: &str) -> bool {
    matches!(
        id,
        "back" | "back_right" | "number" | "open_symbols" | "delete"
    )
}

/// 文本功能键默认文案。
pub(super) fn fn_text_default(id: &str) -> Option<&'static str> {
    match id {
        "mode_change" => Some("?123"),
        // Xime 面板 number 格 text="123"（无 ?）
        "number" => Some("123"),
        "space" | "space_bar" | "space_key" => Some("空格"),
        "enter" => Some("确定"),
        "clear" => Some("重输"),
        "symbol" | "open_symbols" => Some("符号"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_pads_defaults() {
        let rows = vec![ResolvedRow {
            keys: vec![RowKey {
                id: "q".into(),
                merged: false,
                parts: Vec::new(),
            }],
            ..Default::default()
        }];
        let out = normalize_rows(&rows);
        assert_eq!(out.len(), 4);
        assert_eq!(out[3].keys.len(), 5); // 控制行
    }

    #[test]
    fn normalize_empty_falls_back() {
        let out = normalize_rows(&[]);
        assert_eq!(out.len(), 4);
    }

    #[test]
    fn normalize_truncates_five() {
        let mk = |id: &str| ResolvedRow {
            keys: vec![RowKey {
                id: id.into(),
                merged: false,
                parts: Vec::new(),
            }],
            ..Default::default()
        };
        let out = normalize_rows(&(0..7).map(|i| mk(&i.to_string())).collect::<Vec<_>>());
        assert_eq!(out.len(), 5);
    }
}
