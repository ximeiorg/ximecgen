//! 颜色解析与派生（`docs/gesture-model.md` §3、`docs/config-merge-rules.md` §7、
//! `docs/theme-color-rules.md`）。
//!
//! - `0xRRGGBB` / `0xAARRGGBB`（YAML 整数或 `0x` 前缀字符串）→ [`KeyColor::Hex`]（ARGB）；
//! - 主题色记号 `accent/primary/special/key/keyboard`（可带 `theme.` 前缀，小写）→ [`KeyColor::Token`]；
//! - 无显式文字色时按背景亮度自动对比（>0.5 → `#202124`，否则 `#E8EAED`）。

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 按键/方案可用的主题色记号（`docs/action-registry.md` KEY_COLOR_TOKENS）。
pub const COLOR_TOKENS: &[&str] = &["accent", "primary", "special", "key", "keyboard"];

/// 自动对比文字色（背景相对亮度 > 0.5 用深色，否则浅色）。
pub const CONTRAST_DARK_TEXT: u32 = 0xFF20_2124;
pub const CONTRAST_LIGHT_TEXT: u32 = 0xFFE8_EAED;

/// 按键颜色：固定 ARGB 或主题色记号。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum KeyColor {
    /// ARGB（`0xAARRGGBB`；6 位hex 补 `FF` alpha）。
    Hex(u32),
    /// 主题色记号（小写，已去 `theme.` 前缀）。
    Token(String),
}

impl KeyColor {
    /// 是否为主题记号。
    pub fn is_token(&self) -> bool {
        matches!(self, KeyColor::Token(_))
    }

    /// 固定色时的 ARGB。
    pub fn hex(&self) -> Option<u32> {
        match self {
            KeyColor::Hex(v) => Some(*v),
            KeyColor::Token(_) => None,
        }
    }
}

/// 解析按键颜色字段（int / `0x` 字符串 / 记号字符串）。
///
/// 返回 `Some(None)` 表示字段存在但值无法识别（调用方可告警）。
pub fn parse_key_color(value: &Value) -> Option<Option<KeyColor>> {
    match value {
        Value::Number(n) => {
            let raw = n.as_u64()?;
            Some(Some(KeyColor::Hex(normalize_hex(raw)?)))
        }
        Value::String(s) => {
            let t = s.trim();
            if let Some(hex) = parse_hex_string(t) {
                return Some(Some(KeyColor::Hex(hex)));
            }
            let lower = t.to_lowercase();
            let token = lower.strip_prefix("theme.").unwrap_or(&lower);
            if COLOR_TOKENS.contains(&token) {
                Some(Some(KeyColor::Token(token.to_string())))
            } else {
                Some(None)
            }
        }
        _ => Some(None),
    }
}

/// `0x` 前缀字符串 → ARGB。
pub fn parse_hex_string(s: &str) -> Option<u32> {
    let t = s.trim();
    let digits = t
        .strip_prefix("0x")
        .or_else(|| t.strip_prefix("0X"))
        .unwrap_or(t);
    if digits.is_empty() || digits.len() > 8 {
        return None;
    }
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok().map(|v| {
        if digits.len() <= 6 {
            // 6 位及以下补满 alpha（RRGGBB → AARRGGBB）
            v | (0xFF << 24)
        } else {
            v
        }
    })
}

/// YAML 整数颜色 → ARGB：≤ 0xFFFFFF 视为 RGB（alpha 补满），否则已是 AARRGGBB。
fn normalize_hex(raw: u64) -> Option<u32> {
    if raw > 0xFFFF_FFFF {
        return None;
    }
    Some(if raw <= 0xFF_FF_FF {
        raw as u32 | 0xFF00_0000
    } else {
        raw as u32
    })
}

/// ARGB 拆通道。
pub fn argb_channels(argb: u32) -> (u8, u8, u8, u8) {
    (
        ((argb >> 24) & 0xFF) as u8,
        ((argb >> 16) & 0xFF) as u8,
        ((argb >> 8) & 0xFF) as u8,
        (argb & 0xFF) as u8,
    )
}

/// 相对亮度（sRGB 简化加权，与 Xime `luminance > 0.5` 判定同口径）。
pub fn relative_luminance(argb: u32) -> f64 {
    let (_, r, g, b) = argb_channels(argb);
    let lin = |c: u8| {
        let c = c as f64 / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

/// 无显式文字色时的自动对比结果。
pub fn contrast_text_color(bg_argb: u32) -> u32 {
    if relative_luminance(bg_argb) > 0.5 {
        CONTRAST_DARK_TEXT
    } else {
        CONTRAST_LIGHT_TEXT
    }
}

/// 取颜色的高 24 位（RGB）。
pub fn rgb24(argb: u32) -> u32 {
    argb & 0xFF_FF_FF
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn hex_forms() {
        assert_eq!(parse_hex_string("0x8F73E2"), Some(0xFF8F_73E2));
        assert_eq!(parse_hex_string("0X8F73E2"), Some(0xFF8F_73E2));
        assert_eq!(parse_hex_string("8F73E2"), Some(0xFF8F_73E2));
        assert_eq!(parse_hex_string("0x60FFFFFF"), Some(0x60FF_FFFF));
        // Kotlin `hex.length in 6..8`：7 位也接受（高位含 alpha 信息）
        assert_eq!(parse_hex_string("0x1234567"), Some(0x0123_4567));
        assert_eq!(parse_hex_string("gg1234"), None);
    }

    #[test]
    fn yaml_int_color() {
        let v = json!(0x8F73E2);
        assert_eq!(parse_key_color(&v), Some(Some(KeyColor::Hex(0xFF8F_73E2))));
        let v = json!(0x60FFFFFF);
        assert_eq!(parse_key_color(&v), Some(Some(KeyColor::Hex(0x60FF_FFFF))));
    }

    #[test]
    fn tokens() {
        for t in ["accent", "primary", "special", "key", "keyboard"] {
            assert_eq!(
                parse_key_color(&json!(t)),
                Some(Some(KeyColor::Token(t.to_string())))
            );
        }
        assert_eq!(
            parse_key_color(&json!("theme.Accent")),
            Some(Some(KeyColor::Token("accent".into())))
        );
        assert_eq!(parse_key_color(&json!("banana")), Some(None));
    }

    #[test]
    fn contrast() {
        assert_eq!(contrast_text_color(0xFFFFFFFF), CONTRAST_DARK_TEXT);
        assert_eq!(contrast_text_color(0xFF20_2124), CONTRAST_LIGHT_TEXT);
    }
}
