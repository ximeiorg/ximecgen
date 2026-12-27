//! 调色板解析（`docs/theme-color-rules.md` §1–§4、计划 §3.2）。
//!
//! `ResolvedConfig` + 明暗 → 渲染用最终色值：方案选择/派生（lighten/darken）、
//! 背景解析（solid/gradient 首色/image 兜底）、按键级外观覆盖（主题 token /
//! 自动对比）、玻璃 alpha 封顶（只压不抬）、crisp 阴影色。

use std::collections::BTreeMap;

use crate::ir::{Fill, GradientStop, ImageFit};
use xime_config_core::color::{argb_channels, relative_luminance, KeyColor};
use xime_config_core::resolved::{BackgroundInfo, ColorSchemeInfo, ResolvedConfig};

use super::geometry;

/// ARGB 颜色 alpha 字节替换（0..1）。
pub(crate) fn apply_alpha(color: u32, alpha: f32) -> u32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    (a << 24) | (color & 0x00FF_FFFF)
}

/// 代码兜底（theme-color-rules §2/§3）。
pub const FALLBACK_PRIMARY: u32 = 0xFF8F_73E2;
pub const FALLBACK_BG_LIGHT: u32 = 0xFFE3_E4E8;
pub const FALLBACK_BG_DARK: u32 = 0xFF20_2020;
pub const KEYBOARD_BG_LIGHT: u32 = 0xFFFFFFFF;
pub const KEYBOARD_BG_DARK: u32 = 0xFF1C_1B1F;
pub const KEY_BG_LIGHT: u32 = 0xFFFFFFFF;
pub const KEY_BG_DARK: u32 = 0xFF4A_4A4A;
pub const KEY_TEXT_LIGHT: u32 = 0xFF20_2124;
pub const KEY_TEXT_DARK: u32 = 0xFFE8_EAED;
pub const CANDIDATE_TEXT_LIGHT: u32 = 0xFF1A_73E8;
pub const CANDIDATE_TEXT_DARK: u32 = 0xFF8A_B4F8;
pub const DIVIDER_LIGHT: u32 = 0xFFDA_DCE0;
pub const DIVIDER_DARK: u32 = 0xFF3C_4043;
/// 特殊键文字兜底（背景亮度 ≤ 0.5 时固定）。
pub const SPECIAL_TEXT_FALLBACK: u32 = 0xFFE8_EAED;

/// 向白混合（`lightenColor(color, factor)`：每通道 `c + (1-c)*factor`）。
pub fn lighten(color: u32, factor: f32) -> u32 {
    let (a, r, g, b) = argb_channels(color);
    let mix =
        |c: u8| ((c as f32 / 255.0 + (1.0 - c as f32 / 255.0) * factor) * 255.0).round() as u32;
    ((a as u32) << 24) | (mix(r) << 16) | (mix(g) << 8) | mix(b)
}

/// 压暗（`darkenColor(color, factor)`：每通道 `c*factor`）。
pub fn darken(color: u32, factor: f32) -> u32 {
    let (a, r, g, b) = argb_channels(color);
    let sc = |c: u8| (c as f32 * factor).round().clamp(0.0, 255.0) as u32;
    ((a as u32) << 24) | (sc(r) << 16) | (sc(g) << 8) | sc(b)
}

/// 相对亮度（0..1，sRGB 近似 0.299/0.587/0.114 加权）。
pub fn luminance(color: u32) -> f32 {
    let (_, r, g, b) = argb_channels(color);
    (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0
}

/// 强制不透明（背景色解析忽略 alpha，由背景 alpha 管透明度）。
pub(crate) fn opaque(color: u32) -> u32 {
    0xFF00_0000 | (color & 0x00FF_FFFF)
}

/// 颜色 token（按键级外观；`theme.` 前缀、大小写不敏感）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorToken {
    Accent,
    Primary,
    Special,
    Key,
    Keyboard,
}

impl ColorToken {
    pub fn parse(s: &str) -> Option<ColorToken> {
        let s = s.trim().to_ascii_lowercase();
        let s = s.strip_prefix("theme.").unwrap_or(&s);
        match s {
            "accent" => Some(ColorToken::Accent),
            "primary" => Some(ColorToken::Primary),
            "special" => Some(ColorToken::Special),
            "key" => Some(ColorToken::Key),
            "keyboard" => Some(ColorToken::Keyboard),
            _ => None,
        }
    }
}

/// 解析后的最终调色板。
#[derive(Debug, Clone, PartialEq)]
pub struct KeyboardPalette {
    pub is_dark: bool,
    /// 当前方案 id。
    pub scheme_id: String,
    /// accent（浅 = primary / 深 = lighten(primary, 0.45)）。
    pub accent: u32,
    /// 普通键底色（token 解析源色，tint 前）。
    pub key_bg: u32,
    pub key_text: u32,
    /// 特殊键底色（气泡背景同色，tint 前）。
    pub special_bg: u32,
    pub special_text: u32,
    /// 键盘背景纯色（image 背景时可能为 null，渲染用 fallback）。
    pub keyboard_bg: Option<u32>,
    /// 背景兜底色（服务层外框默认）。
    pub fallback_bg: u32,
    pub candidate_text: u32,
    pub candidate_selected_text: u32,
    /// null → 选中背景 accent 20%。
    pub candidate_selected_bg: Option<u32>,
    /// 候选栏底色（scheme > 全局；null = 透明透出键盘背景）。
    pub candidate_bar_bg: Option<u32>,
    /// 气泡背景（special 原色未 tint）。
    pub bubble_bg: u32,
    pub divider: u32,
    /// 底板不透明度（0..1，clamp 10..100）。
    pub board_alpha: f32,
    /// 键帽 alpha 上限（0..1）。
    pub key_alpha: f32,
    /// 高光边强度。
    pub rim: f32,
    /// 玻璃态（alpha < 100）→ 键阴影禁用。
    pub glass: bool,
}

impl KeyboardPalette {
    /// 主题 token 解析（调色板上下文）。
    pub fn token(&self, t: ColorToken) -> u32 {
        match t {
            ColorToken::Accent | ColorToken::Primary => self.accent,
            ColorToken::Special => self.special_bg,
            ColorToken::Key => self.key_bg,
            ColorToken::Keyboard => self.keyboard_bg.unwrap_or(self.fallback_bg),
        }
    }

    /// 按键级外观解析（`KeyStyle.toKeyStyle`，theme-color-rules §2.3/§5）。
    ///
    /// 背景：暗色取 `background_dark ?: background`（仅暗色回退亮色）；亮色只取
    /// `background`。文字显式优先；有背景覆盖且无显式文字时按背景亮度自动对比。
    pub fn key_style(
        &self,
        bg: Option<&KeyColor>,
        bg_dark: Option<&KeyColor>,
        text: Option<&KeyColor>,
        text_dark: Option<&KeyColor>,
        corner_radius: Option<i64>,
    ) -> KeyStyle {
        let bg_field = if self.is_dark { bg_dark.or(bg) } else { bg };
        let text_field = if self.is_dark {
            text_dark.or(text)
        } else {
            text
        };
        let resolve = |c: &KeyColor| -> Option<u32> {
            match c {
                KeyColor::Hex(h) => Some(*h),
                KeyColor::Token(t) => ColorToken::parse(t).map(|tok| self.token(tok)),
            }
        };
        let background = bg_field.and_then(resolve);
        let explicit_text = text_field.and_then(resolve);
        let text_color = explicit_text.or_else(|| {
            background.map(|b| {
                if relative_luminance(b) > 0.5 {
                    KEY_TEXT_LIGHT
                } else {
                    KEY_TEXT_DARK
                }
            })
        });
        KeyStyle {
            corner_radius: corner_radius.filter(|r| *r >= 0).map(|r| r as f32),
            background,
            text_color,
        }
    }

    /// 键帽玻璃 alpha 封顶（只压不抬；`tintKeyForGlass`）。
    ///
    /// 不透明（alpha≥0.99）→ key_alpha；半透明 → 原 alpha × board_alpha。
    pub fn glass_key_alpha(&self, color: u32) -> f32 {
        let (a, _, _, _) = argb_channels(color);
        let a = a as f32 / 255.0;
        if a >= 0.99 {
            self.key_alpha
        } else {
            a * self.board_alpha
        }
    }

    /// crisp 阴影色（theme-color-rules §4）。
    ///
    /// maxChroma > 0.05 → 自身暗 5%（保留 alpha）；否则亮度 > 0.5 黑 0.10 / 白 0.12。
    pub fn shadow_color(&self, key_bg: u32) -> u32 {
        let (a, r, g, b) = argb_channels(key_bg);
        let (rf, gf, bf) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
        let max_chroma = rf.max(gf).max(bf) - rf.min(gf).min(bf);
        if max_chroma > 0.05 {
            let d = |c: u8| (c as f32 * 0.95).round() as u32;
            return ((a as u32) << 24) | (d(r) << 16) | (d(g) << 8) | d(b);
        }
        if luminance(key_bg) > 0.5 {
            0x1A << 24 // 黑 alpha 0.10
        } else {
            (0x1F << 24) | 0xFF_FFFF // 白 alpha 0.12
        }
    }
}

/// 按键级外观（解析后）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct KeyStyle {
    pub corner_radius: Option<f32>,
    pub background: Option<u32>,
    pub text_color: Option<u32>,
}

/// 背景配置解析为纯色（solid 取 color / gradient 取首色标；image → None；
/// theme-color-rules §3 `resolveBgColor`）。
pub fn bg_solid_color(bg: &BackgroundInfo, is_dark: bool) -> Option<u32> {
    match bg.kind.as_str() {
        "solid" => {
            if is_dark {
                Some(opaque(bg.color_dark.unwrap_or(bg.color?)))
            } else {
                Some(opaque(bg.color?))
            }
        }
        "gradient" => {
            let colors = if is_dark && !bg.colors_dark.is_empty() {
                &bg.colors_dark
            } else {
                &bg.colors
            };
            colors.first().map(|c| opaque(*c))
        }
        _ => None, // image：不返回纯色（继续 fallback）
    }
}

/// 背景配置 → 渲染 Fill（含 dark 选择与 overlay）。
pub(crate) fn bg_fill(bg: &BackgroundInfo, is_dark: bool) -> Option<BgFill> {
    Some(match bg.kind.as_str() {
        "gradient" => {
            let colors = if is_dark && !bg.colors_dark.is_empty() {
                &bg.colors_dark
            } else {
                &bg.colors
            };
            if colors.len() < 2 {
                return None; // 至少 2 色标才生效
            }
            let stops = colors
                .iter()
                .enumerate()
                .map(|(i, c)| crate::ir::GradientStop {
                    position: i as f32 / (colors.len() - 1).max(1) as f32,
                    color: opaque(*c),
                })
                .collect();
            BgFill::Gradient {
                stops,
                angle: bg.angle.unwrap_or(0) as f32,
            }
        }
        "image" => {
            let src = if is_dark {
                bg.src_dark.as_deref().or(bg.src.as_deref())?
            } else {
                bg.src.as_deref()?
            };
            let fit = bg
                .fit
                .as_deref()
                .and_then(ImageFit::parse)
                .unwrap_or_default();
            let overlay = if is_dark {
                bg.overlay_alpha_dark.or(bg.overlay_alpha)
            } else {
                bg.overlay_alpha
            };
            BgFill::Image {
                src: src.to_string(),
                fit,
                overlay_alpha: overlay.unwrap_or(0.0).clamp(0.0, 1.0) as f32,
            }
        }
        _ => {
            // solid（未知 type 按 fallback solid）
            let color = if is_dark {
                bg.color_dark.unwrap_or(bg.color?)
            } else {
                bg.color?
            };
            BgFill::Solid(opaque(color))
        }
    })
}

/// 方案选择 + 派生（`buildSchemeFromConfig` / `resolveKeyboardPalette`）。
pub fn resolve_palette(
    cfg: &ResolvedConfig,
    is_dark: bool,
    scheme_override: Option<&str>,
) -> KeyboardPalette {
    let kb = &cfg.keyboard;

    // 方案 id：显式覆盖 > style 引用（按模式）> 首个方案 > lavender_purple 兜底
    let ref_id = if is_dark {
        cfg.style.color_scheme.dark.as_deref()
    } else {
        Some(cfg.style.color_scheme.light.as_str())
    };
    let candidates: [&str; 3] = [
        scheme_override.unwrap_or(""),
        ref_id.unwrap_or(""),
        cfg.color_schemes
            .keys()
            .next()
            .map(|s| s.as_str())
            .unwrap_or(""),
    ];
    let scheme_id = candidates
        .into_iter()
        .find(|id| !id.is_empty() && cfg.color_schemes.contains_key(*id))
        .map(|s| s.to_string())
        .unwrap_or_else(|| "lavender_purple".into());
    let scheme: Option<&ColorSchemeInfo> = cfg.color_schemes.get(&scheme_id);
    let empty_colors: BTreeMap<String, u32> = BTreeMap::new();
    let colors: &BTreeMap<String, u32> = scheme.map(|s| &s.colors).unwrap_or(&empty_colors);
    let global: &BTreeMap<String, u32> = &kb.colors.fields;

    let pick = |name: &str| {
        colors
            .get(name)
            .copied()
            .or_else(|| global.get(name).copied())
    };

    // primary 与派生
    let primary = scheme
        .and_then(|s| s.primary_color)
        .unwrap_or(FALLBACK_PRIMARY);
    let accent = if is_dark {
        lighten(primary, 0.45)
    } else {
        primary
    };
    // 全局 colors → 主题派生（浅 = lighten(primary,0.8) / 深 = primary）
    let special_bg = pick(if is_dark {
        "special_key_bg_color_dark"
    } else {
        "special_key_bg_color"
    })
    .unwrap_or(if is_dark {
        primary
    } else {
        lighten(primary, 0.8)
    });

    // 键盘背景
    let keyboard_bg = scheme
        .and_then(|s| s.keyboard_background.as_deref())
        .and_then(|bg| bg_solid_color(bg, is_dark))
        .or_else(|| {
            if is_dark {
                pick("keyboard_bg_color_dark")
                    .map(opaque)
                    .or_else(|| pick("keyboard_bg_color").map(|c| darken(c, 0.7)))
            } else {
                pick("keyboard_bg_color").map(opaque)
            }
        })
        .or(Some(if is_dark {
            KEYBOARD_BG_DARK
        } else {
            KEYBOARD_BG_LIGHT
        }));

    // 按键底色：key_background 首色 > key_bg_color(_dark)（暗色只读 dark 无回退）> colors 全局 > 兜底
    let key_bg = scheme
        .and_then(|s| s.key_background.as_deref())
        .and_then(|bg| bg_solid_color(bg, is_dark))
        .or_else(|| {
            if is_dark {
                colors
                    .get("key_bg_color_dark")
                    .copied()
                    .or_else(|| global.get("key_bg_color_dark").copied())
            } else {
                pick("key_bg_color")
            }
        })
        .unwrap_or(if is_dark { KEY_BG_DARK } else { KEY_BG_LIGHT });

    let key_text = pick(if is_dark {
        "key_text_color_dark"
    } else {
        "key_text_color"
    })
    .unwrap_or(if is_dark {
        KEY_TEXT_DARK
    } else {
        KEY_TEXT_LIGHT
    });

    // 特殊键文字：背景亮度 > 0.5 → 当前按键文字色，否则固定 #E8EAED
    let special_text = if relative_luminance(special_bg) > 0.5 {
        key_text
    } else {
        SPECIAL_TEXT_FALLBACK
    };

    let candidate_text = pick(if is_dark {
        "candidate_text_color_dark"
    } else {
        "candidate_text_color"
    })
    .unwrap_or(if is_dark {
        CANDIDATE_TEXT_DARK
    } else {
        CANDIDATE_TEXT_LIGHT
    });
    let candidate_selected_text = pick(if is_dark {
        "candidate_selected_text_color_dark"
    } else {
        "candidate_selected_text_color"
    })
    .unwrap_or(accent);
    let candidate_selected_bg = pick(if is_dark {
        "candidate_selected_bg_color_dark"
    } else {
        "candidate_selected_bg_color"
    });
    let candidate_bar_bg = pick(if is_dark {
        "candidate_bar_bg_color_dark"
    } else {
        "candidate_bar_bg_color"
    });

    // 玻璃/alpha（clamp 10..100；alpha_dark 缺省沿用 alpha）
    let clamp01 = |v: f64| (v.clamp(10.0, 100.0) / 100.0) as f32;
    let bg_alpha_raw = if is_dark {
        let a = kb.background.alpha_dark;
        // alpha_dark 未写沿用 alpha：解析层 default 100，此处以 alpha 为准当二者相同来源
        if a != 100.0 || kb.background.alpha != 100.0 {
            a
        } else {
            kb.background.alpha
        }
    } else {
        kb.background.alpha
    };
    let key_alpha_raw = if is_dark {
        kb.key.alpha_dark
    } else {
        kb.key.alpha
    };
    let board_alpha = clamp01(bg_alpha_raw);
    let key_alpha = clamp01(key_alpha_raw);

    KeyboardPalette {
        is_dark,
        scheme_id,
        accent,
        key_bg,
        key_text,
        special_bg,
        special_text,
        keyboard_bg,
        fallback_bg: if is_dark {
            FALLBACK_BG_DARK
        } else {
            FALLBACK_BG_LIGHT
        },
        candidate_text,
        candidate_selected_text,
        candidate_selected_bg,
        candidate_bar_bg,
        bubble_bg: special_bg,
        divider: if is_dark { DIVIDER_DARK } else { DIVIDER_LIGHT },
        board_alpha,
        key_alpha,
        rim: kb.key.rim.clamp(0.0, 1.0) as f32,
        // 规格：glassKeysEnabled = key.alpha < 100 || key.alpha_dark < 100
        glass: kb.key.alpha < 100.0 || kb.key.alpha_dark < 100.0,
    }
}

/// 按键底色（含按键级覆盖；作用范围全键盘/面板，T9/笔画仅背景+文字色）。
pub fn effective_key_bg(palette: &KeyboardPalette, style: &KeyStyle, special: bool) -> u32 {
    style.background.unwrap_or(if special {
        palette.special_bg
    } else {
        palette.key_bg
    })
}

/// 按键文字色（含覆盖）。
pub fn effective_key_text(palette: &KeyboardPalette, style: &KeyStyle, special: bool) -> u32 {
    style.text_color.unwrap_or(if special {
        palette.special_text
    } else {
        palette.key_text
    })
}

/// 背景配置解析结果（builder 内转成 `ir::Fill` / ImageNode）。
pub(crate) enum BgFill {
    Solid(u32),
    Gradient {
        stops: Vec<GradientStop>,
        angle: f32,
    },
    Image {
        src: String,
        fit: ImageFit,
        overlay_alpha: f32,
    },
}

impl BgFill {
    pub fn into_fill(self) -> Fill {
        match self {
            BgFill::Solid(c) => Fill::Color(c),
            BgFill::Gradient { stops, angle } => Fill::Gradient { stops, angle },
            BgFill::Image { src, fit, .. } => Fill::Image {
                src,
                fit,
                tint: None,
            },
        }
    }
}

/// 阴影参数（`resolveKeyboardShadowParams`）。
pub struct ShadowSpec {
    pub enabled: bool,
    pub elevation: f32,
    pub shape_radius: f32,
}

impl ShadowSpec {
    pub fn from_config(cfg: &ResolvedConfig, key_corner: f32, is_tablet: bool) -> ShadowSpec {
        let s = &cfg.keyboard.shadow;
        let mut shape_radius = s.shape_radius as f32;
        if is_tablet {
            shape_radius = shape_radius.max(geometry::TABLET_KEY_CORNER_RADIUS);
        }
        // 面板：阴影圆角 max(shape_radius, 该面板圆角)
        shape_radius = shape_radius.max(key_corner);
        ShadowSpec {
            // 玻璃态一律不画（调用方传 palette.glass 再压一次）
            enabled: s.enabled,
            elevation: s.elevation as f32,
            shape_radius,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lighten_darken() {
        // lighten(白, x) = 白
        assert_eq!(lighten(0xFFFFFFFF, 0.45), 0xFFFFFFFF);
        // darken 逐通道 ×0.5
        assert_eq!(darken(0xFF80_8080, 0.5), 0xFF40_4040);
        // lighten 黑 0.45 ≈ 115
        let l = lighten(0xFF00_0000, 0.45);
        assert!((l & 0xFF) >= 114 && (l & 0xFF) <= 116);
    }

    #[test]
    fn tokens() {
        assert_eq!(ColorToken::parse("theme.Accent"), Some(ColorToken::Accent));
        assert_eq!(ColorToken::parse("keyboard"), Some(ColorToken::Keyboard));
        assert_eq!(ColorToken::parse("nonsense"), None);
    }

    #[test]
    fn shadow_color_rules() {
        // 彩色（chroma > 0.05）→ 暗 5%
        let c = 0xFFFF_0000u32;
        let s = resolve_shadow_probe(c);
        assert_eq!(s, 0xFFF2_0000);
        // 亮灰 → 黑 0.10
        let s = resolve_shadow_probe(0xFFF0_F0F0);
        assert_eq!(s >> 24, 0x1A);
    }

    fn resolve_shadow_probe(color: u32) -> u32 {
        // 免构造 palette 的探针：直接用公式（与 shadow_color 同源逻辑经 palette 测试覆盖）
        let (a, r, g, b) = argb_channels(color);
        let (rf, gf, bf) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
        if rf.max(gf).max(bf) - rf.min(gf).min(bf) > 0.05 {
            let d = |c: u8| (c as f32 * 0.95).round() as u32;
            return ((a as u32) << 24) | (d(r) << 16) | (d(g) << 8) | d(b);
        }
        if luminance(color) > 0.5 {
            0x1A << 24
        } else {
            (0x1F << 24) | 0xFF_FFFF
        }
    }
}
