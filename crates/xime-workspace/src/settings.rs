//! 应用设置（parity plan §3.3/§4.6）：`$XIMECGEN_HOME/settings.json`。
//! 桌面设置对话框与 `xcg settings get|set|reset` 共用同一存储与键名
//! （kebab-case：`appearance` / `font-size` / `mono-font-size` / `ui-font` /
//! `default-device` / `template-source`）。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::paths::XimeHome;

/// 应用设置（字段与桌面设置对话框一一对应）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// 外观：`light` | `dark` | `system`（system = 跟随系统，打开时取一次窗口外观）。
    #[serde(default = "default_appearance")]
    pub appearance: String,
    /// 基础字号（px）。
    #[serde(default = "default_font_size")]
    pub font_size: u32,
    /// 等宽字号（px，YAML 视图）。
    #[serde(default = "default_mono_font_size")]
    pub mono_font_size: u32,
    /// UI 字族（空 = 系统默认）。
    #[serde(default)]
    pub ui_font: String,
    /// 默认设备档（phone-portrait / phone-landscape / tablet）。
    #[serde(default = "default_device")]
    pub default_device: String,
    /// 模板源（远端索引 URL 或本地路径）。
    #[serde(default = "default_template_source")]
    pub template_source: String,
}

fn default_template_source() -> String {
    xime_layouts::remote::DEFAULT_INDEX_URL.into()
}
fn default_device() -> String {
    "phone-portrait".into()
}
fn default_appearance() -> String {
    "light".into()
}
fn default_font_size() -> u32 {
    16
}
fn default_mono_font_size() -> u32 {
    13
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            appearance: default_appearance(),
            font_size: default_font_size(),
            mono_font_size: default_mono_font_size(),
            ui_font: String::new(),
            default_device: default_device(),
            template_source: default_template_source(),
        }
    }
}

/// 外观合法值。
pub const APPEARANCE_VALUES: [&str; 3] = ["light", "dark", "system"];
/// 默认设备档合法值。
pub const DEVICE_VALUES: [&str; 3] = ["phone-portrait", "phone-landscape", "tablet"];

/// 设置键（kebab-case；`set`/`get`/`reset` 亦接受下划线形态）。
pub const KEYS: [&str; 6] = [
    "appearance",
    "font-size",
    "mono-font-size",
    "ui-font",
    "default-device",
    "template-source",
];

fn settings_path() -> Option<PathBuf> {
    XimeHome::detect().map(|h| h.settings())
}

/// 读设置（损坏/缺失 → 默认）。
pub fn load() -> AppSettings {
    settings_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<AppSettings>(&t).ok())
        .unwrap_or_default()
}

/// 写设置（失败静默——非关键路径）。
pub fn save(s: &AppSettings) {
    let Some(path) = settings_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(s) {
        let _ = std::fs::write(path, text);
    }
}

/// 键名归一（下划线 → kebab）。
fn normalize_key(key: &str) -> Option<&'static str> {
    let k = key.replace('_', "-");
    KEYS.iter().copied().find(|x| *x == k)
}

/// 读单个键（字符串形态；未知键 → Err）。
pub fn get(s: &AppSettings, key: &str) -> Result<String, String> {
    match normalize_key(key) {
        Some("appearance") => Ok(s.appearance.clone()),
        Some("font-size") => Ok(s.font_size.to_string()),
        Some("mono-font-size") => Ok(s.mono_font_size.to_string()),
        Some("ui-font") => Ok(s.ui_font.clone()),
        Some("default-device") => Ok(s.default_device.clone()),
        Some("template-source") => Ok(s.template_source.clone()),
        _ => Err(format!("未知设置键 {key}（可用：{}）", KEYS.join(" / "))),
    }
}

/// 写单个键（字符串 → 字段；数字键解析失败 / 枚举非法 → Err）。
pub fn set(s: &mut AppSettings, key: &str, value: &str) -> Result<(), String> {
    match normalize_key(key) {
        Some("appearance") => {
            if APPEARANCE_VALUES.contains(&value) {
                s.appearance = value.to_string();
                Ok(())
            } else {
                Err(format!(
                    "appearance 取值非法：{value}（{}/{}/{}）",
                    APPEARANCE_VALUES[0], APPEARANCE_VALUES[1], APPEARANCE_VALUES[2]
                ))
            }
        }
        Some("font-size") => {
            s.font_size = parse_u32(key, value)?;
            Ok(())
        }
        Some("mono-font-size") => {
            s.mono_font_size = parse_u32(key, value)?;
            Ok(())
        }
        Some("ui-font") => {
            s.ui_font = value.to_string();
            Ok(())
        }
        Some("default-device") => {
            if DEVICE_VALUES.contains(&value) {
                s.default_device = value.to_string();
                Ok(())
            } else {
                Err(format!(
                    "default-device 取值非法：{value}（{}/{}/{}）",
                    DEVICE_VALUES[0], DEVICE_VALUES[1], DEVICE_VALUES[2]
                ))
            }
        }
        Some("template-source") => {
            s.template_source = value.to_string();
            Ok(())
        }
        _ => Err(format!("未知设置键 {key}（可用：{}）", KEYS.join(" / "))),
    }
}

/// 重置：`keys` 为空 → 全部；否则逐键回默认（未知键 → Err）。
pub fn reset(s: &mut AppSettings, keys: &[String]) -> Result<Vec<String>, String> {
    let defaults = AppSettings::default();
    if keys.is_empty() {
        *s = defaults;
        return Ok(KEYS.iter().map(|k| k.to_string()).collect());
    }
    let mut done = Vec::new();
    for key in keys {
        match normalize_key(key) {
            Some("appearance") => s.appearance = defaults.appearance.clone(),
            Some("font-size") => s.font_size = defaults.font_size,
            Some("mono-font-size") => s.mono_font_size = defaults.mono_font_size,
            Some("ui-font") => s.ui_font = String::new(),
            Some("default-device") => s.default_device = defaults.default_device.clone(),
            Some("template-source") => s.template_source = defaults.template_source.clone(),
            _ => return Err(format!("未知设置键 {key}（可用：{}）", KEYS.join(" / "))),
        }
        done.push(key.clone());
    }
    Ok(done)
}

fn parse_u32(key: &str, value: &str) -> Result<u32, String> {
    value
        .parse::<u32>()
        .map_err(|e| format!("{key} 需要非负整数：{value}（{e}）"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil;

    #[test]
    fn defaults_and_roundtrip() {
        testutil::with_home("settings-roundtrip", |_home| {
            let s = load();
            assert_eq!(s.appearance, "light");
            assert_eq!(s.font_size, 16);
            assert_eq!(s.mono_font_size, 13);
            assert_eq!(s.default_device, "phone-portrait");
            assert!(!s.template_source.is_empty());
            // 写读往返
            let mut s2 = s.clone();
            s2.appearance = "dark".into();
            s2.font_size = 15;
            save(&s2);
            let back = load();
            assert_eq!(back.appearance, "dark");
            assert_eq!(back.font_size, 15);
            // 损坏文件 → 默认
            std::fs::write(settings_path().unwrap(), "{ not json").unwrap();
            assert_eq!(load().font_size, 16);
        });
    }

    #[test]
    fn get_set_reset_keys() {
        testutil::with_home("settings-keys", |_home| {
            let mut s = load();
            set(&mut s, "appearance", "dark").unwrap();
            set(&mut s, "font-size", "14").unwrap();
            set(&mut s, "mono_font_size", "12").unwrap(); // 下划线别名
            set(&mut s, "ui-font", "Sarasa").unwrap();
            set(&mut s, "default-device", "tablet").unwrap();
            set(&mut s, "template-source", "https://example.com/i.yaml").unwrap();
            assert_eq!(get(&s, "appearance").unwrap(), "dark");
            assert_eq!(get(&s, "font-size").unwrap(), "14");
            assert_eq!(get(&s, "mono-font-size").unwrap(), "12");
            assert_eq!(get(&s, "ui-font").unwrap(), "Sarasa");
            assert_eq!(get(&s, "default-device").unwrap(), "tablet");
            // 非法值
            assert!(set(&mut s, "appearance", "neon").is_err());
            assert!(set(&mut s, "font-size", "big").is_err());
            assert!(set(&mut s, "nope", "x").is_err());
            // 单键重置
            let done = reset(&mut s, &["font-size".to_string()]).unwrap();
            assert_eq!(done, vec!["font-size".to_string()]);
            assert_eq!(s.font_size, 16);
            assert_eq!(s.appearance, "dark");
            // 全量重置
            let done = reset(&mut s, &[]).unwrap();
            assert_eq!(done.len(), KEYS.len());
            assert_eq!(s.appearance, "light");
        });
    }
}
