//! `settings` 子命令：应用设置 get/set/reset（parity plan §4.6）。
//! 数据源 `$XIMECGEN_HOME/settings.json`，与桌面设置对话框共用
//! `xime-workspace::settings`（键名 kebab-case，校验共享）。
//!
//! ```text
//! xcg settings get [key]
//! xcg settings set --appearance dark --font-size 15 --default-device tablet
//! xcg settings reset [keys...]
//! ```

use clap::Subcommand;
use serde_json::json;

use crate::{CliError, Output};
use xime_workspace::settings;

#[derive(Subcommand)]
pub enum SettingsCommand {
    /// 读设置（缺 key = 全部）
    Get {
        /// 设置键（appearance / font-size / mono-font-size / ui-font / default-device / template-source）
        key: Option<String>,
    },
    /// 写设置（至少给一项；未给的键保持不变）
    Set {
        /// 外观：light / dark / system
        #[arg(long)]
        appearance: Option<String>,
        /// 基础字号（px）
        #[arg(long)]
        font_size: Option<String>,
        /// 等宽字号（px）
        #[arg(long)]
        mono_font_size: Option<String>,
        /// UI 字族（空 = 系统默认）
        #[arg(long)]
        ui_font: Option<String>,
        /// 默认设备档：phone-portrait / phone-landscape / tablet
        #[arg(long)]
        default_device: Option<String>,
        /// 模板源（远端索引 URL 或本地路径）
        #[arg(long)]
        template_source: Option<String>,
    },
    /// 重置（缺 keys = 全部；否则逐键回默认）
    Reset {
        /// 设置键（可多个）
        keys: Vec<String>,
    },
}

pub fn run(command: SettingsCommand) -> Result<Output, CliError> {
    match command {
        SettingsCommand::Get { key } => {
            let s = settings::load();
            match key {
                Some(key) => {
                    let value = settings::get(&s, &key).map_err(settings_err)?;
                    Ok(Output {
                        data: json!({ "key": key, "value": value }),
                        text: format!("{key} = {value}"),
                    })
                }
                None => Ok(Output {
                    data: json!({ "settings": settings_json(&s)? }),
                    text: settings_text(&s),
                }),
            }
        }
        SettingsCommand::Set {
            appearance,
            font_size,
            mono_font_size,
            ui_font,
            default_device,
            template_source,
        } => {
            let mut s = settings::load();
            // (键, 值) 对：逐项经共享校验写入
            let mut applied: Vec<(String, String)> = Vec::new();
            for (key, value) in [
                ("appearance", appearance),
                ("font-size", font_size),
                ("mono-font-size", mono_font_size),
                ("ui-font", ui_font),
                ("default-device", default_device),
                ("template-source", template_source),
            ] {
                if let Some(value) = value {
                    settings::set(&mut s, key, &value).map_err(settings_err)?;
                    applied.push((key.to_string(), value));
                }
            }
            if applied.is_empty() {
                return Err(CliError::new(
                    "usage",
                    "settings set 至少给一项（--appearance / --font-size / --mono-font-size / --ui-font / --default-device / --template-source）",
                ));
            }
            settings::save(&s);
            Ok(Output {
                data: json!({
                    "applied": applied,
                    "settings": settings_json(&s)?,
                }),
                text: applied
                    .iter()
                    .map(|(k, v)| format!("{k} = {v}"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            })
        }
        SettingsCommand::Reset { keys } => {
            let mut s = settings::load();
            let reset = settings::reset(&mut s, &keys).map_err(settings_err)?;
            settings::save(&s);
            Ok(Output {
                data: json!({ "reset": reset, "settings": settings_json(&s)? }),
                text: format!("已重置：{}", reset.join(" / ")),
            })
        }
    }
}

fn settings_json(s: &settings::AppSettings) -> Result<serde_json::Value, CliError> {
    serde_json::to_value(s).map_err(|e| CliError::new("io", format!("settings 序列化: {e}")))
}

fn settings_text(s: &settings::AppSettings) -> String {
    settings::KEYS
        .iter()
        .filter_map(|k| settings::get(s, k).ok().map(|v| format!("{k} = {v}")))
        .collect::<Vec<_>>()
        .join("\n")
}

fn settings_err(e: String) -> CliError {
    CliError::new("settings", e)
}
