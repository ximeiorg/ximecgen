//! 行布局解析（`docs/config-merge-rules.md` §6、`docs/config-quirks.md` Q-19/Q-22）。
//!
//! 行节点三态：数组行 / 标量行（逗号分隔 + `[...]` 合并组）/ 对象行（keys/align/width）。
//! 合并键 `[[q,w]] → "qw"`；空键行丢弃；行级 width clamp 0..1。

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::gesture::{KeyAction, KeyBinding};
use crate::warning::{code, ParseWarning};

/// 行对齐策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RowAlign {
    /// 键宽按列对齐、行居中（缺省）。
    #[default]
    Uniform,
    /// 行内均分铺满。
    Stretch,
}

impl RowAlign {
    pub fn from_value(s: &str) -> Option<RowAlign> {
        match s {
            "uniform" => Some(RowAlign::Uniform),
            "stretch" => Some(RowAlign::Stretch),
            _ => None,
        }
    }
}

/// 一行内的单个键。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct RowKey {
    /// 键 id（合并键为组内拼接，如 `qw`）。
    pub id: String,
    /// 是否为合并键组。
    pub merged: bool,
    /// 合并键组原始元素（面板键柱等场景保留结构；普通键为空）。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<String>,
}

/// 解析后的一行。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ResolvedRow {
    pub keys: Vec<RowKey>,
    /// 行级对齐覆盖（null = 继承键盘级 row_align）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<RowAlign>,
    /// 行宽占比（0..1，null = 按列计算）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
}

/// 解析 `layout.rows`（数组行/标量行/对象行统一为 [`ResolvedRow`]）。
pub fn parse_rows(rows: Option<&Value>) -> (Vec<ResolvedRow>, Vec<ParseWarning>) {
    let mut warnings = Vec::new();
    let mut out = Vec::new();
    let Some(Value::Array(items)) = rows else {
        return (out, warnings);
    };
    for (i, item) in items.iter().enumerate() {
        let path = format!("/keyboard/*/layout/rows/{i}");
        match item {
            Value::Array(entries) => {
                let mut keys = Vec::new();
                for (j, entry) in entries.iter().enumerate() {
                    match entry {
                        Value::String(s) => {
                            if !s.is_empty() {
                                keys.push(RowKey {
                                    id: s.clone(),
                                    merged: false,
                                    parts: Vec::new(),
                                });
                            }
                        }
                        Value::Array(group) => {
                            // 合并键组：组内标量拼接（数字键面转字符串）
                            let parts: Vec<String> = group
                                .iter()
                                .map(|g| match g {
                                    Value::String(s) => s.clone(),
                                    Value::Number(n) => n.to_string(),
                                    _ => String::new(),
                                })
                                .filter(|s| !s.is_empty())
                                .collect();
                            let id: String = parts.concat();
                            if id.is_empty() {
                                warnings.push(ParseWarning::new(
                                    code::MERGED_GROUP_EMPTY,
                                    &format!("{path}/{j}"),
                                    "合并键组为空，已忽略",
                                ));
                            } else {
                                keys.push(RowKey {
                                    id,
                                    merged: true,
                                    parts,
                                });
                            }
                        }
                        Value::Number(n) => {
                            // 数字标量键（面板 `[1, 2, 3]`）：转字符串 id
                            let s = n.to_string();
                            if !s.is_empty() {
                                keys.push(RowKey {
                                    id: s,
                                    merged: false,
                                    parts: Vec::new(),
                                });
                            }
                        }
                        _ => {
                            warnings.push(ParseWarning::new(
                                code::UNKNOWN_GESTURE_FIELD,
                                &format!("{path}/{j}"),
                                "行内未知条目类型，已忽略",
                            ));
                        }
                    }
                }
                if !keys.is_empty() {
                    out.push(ResolvedRow {
                        keys,
                        ..Default::default()
                    });
                }
            }
            Value::String(s) => {
                // 标量行：逗号分隔 + [..] 合并组
                let row = parse_scalar_row(s, &path, &mut warnings);
                if !row.is_empty() {
                    out.push(ResolvedRow {
                        keys: row,
                        ..Default::default()
                    });
                }
            }
            Value::Object(map) => {
                // 对象行：keys/align/width
                let keys = match map.get("keys") {
                    Some(Value::Array(items)) => items
                        .iter()
                        .filter_map(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(|id| RowKey {
                            id: id.to_string(),
                            merged: false,
                            parts: Vec::new(),
                        })
                        .collect(),
                    Some(Value::String(s)) => vec![RowKey {
                        id: s.clone(),
                        merged: false,
                        parts: Vec::new(),
                    }],
                    _ => Vec::new(),
                };
                if keys.is_empty() {
                    continue; // 空键行丢弃
                }
                let align = map
                    .get("align")
                    .and_then(|v| v.as_str())
                    .and_then(RowAlign::from_value);
                if let Some(a) = map.get("align") {
                    if a.as_str()
                        .is_some_and(|s| RowAlign::from_value(s).is_none())
                    {
                        warnings.push(ParseWarning::new(
                            code::ROW_ALIGN_UNKNOWN,
                            &format!("{path}/align"),
                            "未知 row align，已忽略（继承键盘级）",
                        ));
                    }
                }
                let mut width = map.get("width").and_then(|v| v.as_f64());
                if let Some(w) = width {
                    if !(0.0..=1.0).contains(&w) {
                        warnings.push(ParseWarning::new(
                            code::ROW_WIDTH_INVALID,
                            &format!("{path}/width"),
                            format!("行宽 {w} 超出 0..1，已忽略"),
                        ));
                        width = None;
                    }
                }
                out.push(ResolvedRow { keys, align, width });
            }
            _ => {
                warnings.push(ParseWarning::new(
                    code::UNKNOWN_GESTURE_FIELD,
                    &path,
                    "行节点类型未知，已忽略",
                ));
            }
        }
    }
    (out, warnings)
}

/// 顶层逗号分割（`[..]` 括号内不分割）。
fn split_top_level(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    for ch in s.chars() {
        match ch {
            '[' => {
                depth += 1;
                cur.push(ch);
            }
            ']' => {
                depth -= 1;
                cur.push(ch);
            }
            ',' if depth == 0 => {
                parts.push(std::mem::take(&mut cur));
            }
            _ => cur.push(ch),
        }
    }
    parts.push(cur);
    parts
}

/// 标量行解析：`q,w,e` 或 `[q,w],[s,d]`。
fn parse_scalar_row(s: &str, path: &str, warnings: &mut Vec<ParseWarning>) -> Vec<RowKey> {
    let mut keys = Vec::new();
    for part in split_top_level(s) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some(inner) = part.strip_prefix('[').and_then(|p| p.strip_suffix(']')) {
            let id: String = inner
                .split(',')
                .map(|x| x.trim())
                .filter(|x| !x.is_empty())
                .collect();
            if id.is_empty() {
                warnings.push(ParseWarning::new(
                    code::MERGED_GROUP_EMPTY,
                    path,
                    "标量行合并组为空，已忽略",
                ));
            } else {
                keys.push(RowKey {
                    id,
                    merged: true,
                    parts: inner
                        .split(',')
                        .map(|x| x.trim())
                        .filter(|x| !x.is_empty())
                        .map(str::to_string)
                        .collect(),
                });
            }
        } else {
            keys.push(RowKey {
                id: part.to_string(),
                merged: false,
                parts: Vec::new(),
            });
        }
    }
    keys
}

/// 合并键默认手势（Q-19：tap=组键值、swipe_up 前 10 位数字、long_press 组内字母）。
///
/// `position` 为合并键在键盘中的序号（0 起）；≥10 无上滑数字。
pub fn merged_key_defaults(id: &str, position: usize) -> KeyBinding {
    let first = id.chars().next().unwrap_or(' ');
    let mut long_press = None;
    if id.chars().count() > 1 {
        long_press = Some(crate::gesture::LongPressAction {
            display: crate::gesture::DisplayMode::Bubble,
            values: id
                .chars()
                .map(|c| KeyAction {
                    action: Some("commit".into()),
                    value: c.to_string(),
                    label: c.to_string(),
                    ..Default::default()
                })
                .collect(),
        });
    }
    KeyBinding {
        tap: Some(KeyAction {
            action: Some("send_rime".into()),
            value: id.to_string(),
            label: first.to_string(),
            ..Default::default()
        }),
        swipe_up: (position < 10).then(|| KeyAction {
            action: Some("commit".into()),
            value: if position == 9 {
                "0".into()
            } else {
                (position + 1).to_string()
            },
            label: String::new(),
            ..Default::default()
        }),
        long_press,
        width: Some(1.0), // 合并键作为普通键权重 1（不是组长度）
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn array_rows() {
        let (rows, w) = parse_rows(Some(&json!([
            ["q", "w", "e"],
            ["a", "s"],
            ["shift", "z", "delete"]
        ])));
        assert_eq!(rows.len(), 3);
        assert!(w.is_empty());
        assert_eq!(rows[0].keys[0].id, "q");
    }

    #[test]
    fn merged_group() {
        let (rows, w) = parse_rows(Some(&json!([[["q", "w"], "e"], [["", ""], "r"]])));
        assert_eq!(rows[0].keys.len(), 2);
        assert_eq!(rows[0].keys[0].id, "qw");
        assert!(rows[0].keys[0].merged);
        // 空组忽略，同行其余键保留
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].keys.len(), 1);
        assert_eq!(rows[1].keys[0].id, "r");
        assert!(!w.is_empty());
    }

    #[test]
    fn scalar_row() {
        let (rows, _) = parse_rows(Some(&json!(["q,w,e", "[q,w],[s,d]"])));
        assert_eq!(rows[0].keys.len(), 3);
        assert_eq!(rows[1].keys.len(), 2);
        assert!(rows[1].keys[0].merged);
    }

    #[test]
    fn object_row() {
        let (rows, w) = parse_rows(Some(&json!([
            {"keys": ["z", "x"], "align": "stretch", "width": 0.7},
            {"keys": [], "align": "stretch"},
            {"keys": ["a"], "align": "diagonal", "width": 2.0}
        ])));
        assert_eq!(rows.len(), 2); // 空键行丢弃
        assert_eq!(rows[0].align, Some(RowAlign::Stretch));
        assert_eq!(rows[0].width, Some(0.7));
        assert!(w.iter().any(|x| x.code == code::ROW_ALIGN_UNKNOWN));
        assert!(w.iter().any(|x| x.code == code::ROW_WIDTH_INVALID));
    }

    #[test]
    fn merged_defaults() {
        let b = merged_key_defaults("qw", 0);
        assert_eq!(b.tap.as_ref().unwrap().value, "qw");
        assert_eq!(b.swipe_up.as_ref().unwrap().value, "1");
        assert_eq!(b.long_press.as_ref().unwrap().values.len(), 2);
        let b = merged_key_defaults("q", 9);
        assert_eq!(b.swipe_up.as_ref().unwrap().value, "0");
        assert!(b.long_press.is_none());
        let b = merged_key_defaults("qr", 10);
        assert!(b.swipe_up.is_none());
    }
}
