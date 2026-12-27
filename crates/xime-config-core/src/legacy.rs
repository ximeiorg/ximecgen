//! 旧版 schema 对照（TODO 阶段 2；quirks Q-18/Q-22）：custom 配置中 v2.x 旧书写
//! 的识别与迁移提示。
//!
//! 识别三类（真源：Xime 文档 v2/v1 `keyboard-config.html` +
//! `KeysConfigHelper.resolveMergedSection`/`parseSchemaBindingsYamlText` 演变）：
//!
//! 1. 旧逗号键 `'` → `comma`（v3.0 改名，Q-18）；
//! 2. 旧数组绑定（手势槽数组 → 对象 `{display, values}` 或字符串简写，Q-18）；
//! 3. 旧 3 行 rows（v3 只补齐缺失行索引、第 4 行默认控制行，已有第 3 行
//!    不会自动加 shift/delete——Q-22）。
//!
//! 输出走 `ValidationResult.hints`（severity `"hint"`）：仅迁移参考，不影响
//! valid / `--strict`（旧书写在旧文档里是合法的，提示用于定位与迁移引导）。
//! 已知不识别项：v2 按 schema 名关键字推断布局（新版只认 `schemas` 声明，
//! 缺失侧无法判定）。

use serde_json::Value;

use crate::gesture::GESTURE_SLOTS;
use crate::model::ValidationError;

fn hint(path: &str, message: impl Into<String>) -> ValidationError {
    ValidationError {
        path: path.to_string(),
        message: message.into(),
        severity: "hint".into(),
    }
}

/// 旧 schema 识别扫描（custom 配置 Value；keyboard 段级）。
pub fn legacy_hints(config: &Value) -> Vec<ValidationError> {
    let mut hints = Vec::new();
    let Some(kb) = config.get("keyboard").and_then(Value::as_object) else {
        return hints;
    };
    for (sec, sv) in kb {
        let base = format!("/keyboard/{sec}");
        if let Some(rows) = sv
            .get("layout")
            .and_then(|l| l.get("rows"))
            .and_then(Value::as_array)
        {
            for (i, row) in rows.iter().enumerate() {
                if row_key_ids(row).contains(&"'") {
                    hints.push(hint(
                        &format!("{base}/layout/rows/{i}"),
                        "旧逗号键 `'`（v2.x 书写）→ 迁移 `comma`（v3.0 改名，Q-18）",
                    ));
                }
            }
            if sec.starts_with("qwerty") && rows.len() == 3 {
                hints.push(hint(
                    &format!("{base}/layout/rows"),
                    "3 行 rows（v2.x 旧语义）——v3 只补齐缺失行索引（第 4 行默认控制行），\
                     已有第 3 行不会自动加 shift/delete（Q-22）",
                ));
            }
        }
        if let Some(keys) = sv.get("keys").and_then(Value::as_object) {
            for (kid, bv) in keys {
                if kid == "'" {
                    hints.push(hint(
                        &format!("{base}/keys/'"),
                        "旧逗号键 `'`（v2.x 书写）→ 迁移 `comma`（v3.0 改名，Q-18）",
                    ));
                }
                let Some(obj) = bv.as_object() else {
                    continue;
                };
                for slot in GESTURE_SLOTS {
                    if obj.get(*slot).is_some_and(Value::is_array) {
                        hints.push(hint(
                            &format!("{base}/keys/{kid}/{slot}"),
                            "旧数组绑定（v2.x）→ 迁移对象 `{display, values}` 或字符串简写（Q-18）",
                        ));
                    }
                }
            }
        }
    }
    hints
}

/// 行条目所含键 id（字符串 / 合并键组数组递归 / 对象行 `keys`）。
fn row_key_ids(row: &Value) -> Vec<&str> {
    match row {
        Value::String(s) => vec![s.as_str()],
        Value::Array(items) => items.iter().flat_map(row_key_ids).collect(),
        Value::Object(o) => o.get("keys").map(row_key_ids).unwrap_or_default(),
        _ => Vec::new(),
    }
}
