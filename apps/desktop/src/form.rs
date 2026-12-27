//! 通用表单引擎（4.3）：`FieldDescriptor` 渲染 + JSON Pointer 读写 + 版本徽标。
//!
//! 读：解析 custom → Value → `ops::get_by_pointer` 取值 → 按字段类型转显示文本。
//! 写：输入框 Enter/失焦 → 文本按类型转 Value → 写回 pointer → `value_to_yaml`
//! → `mutate_custom`（撤销栈/重校验/预览联动全走既有管道）。
//! 空输入 = 清除该字段（删 pointer，回退基座默认）。

use serde_json::Value;
use std::cmp::Ordering;

use xime_config_core::model::FieldType;
use xime_config_core::parser;
use xime_versions::{compare_versions, Catalog};

/// custom 文本 → Value（失败/空 = 空对象）。
pub fn parse_custom(text: &str) -> Value {
    if text.trim().is_empty() {
        return Value::Object(Default::default());
    }
    parser::yaml_to_value(text).unwrap_or_default()
}

/// 当前值 → 输入框显示文本（按字段类型）。
pub fn value_text(v: Option<&Value>, ft: &FieldType) -> String {
    let v = match v {
        None => return String::new(),
        Some(v) => v,
    };
    match ft {
        FieldType::Color => match v {
            // 数值 = 0xAARRGGBB；字符串原样（十六进制/令牌名）
            Value::Number(n) => format!("0x{:08X}", n.as_u64().unwrap_or(0)),
            Value::String(s) => s.clone(),
            other => other.to_string(),
        },
        FieldType::Boolean => match v {
            Value::Bool(b) => b.to_string(),
            Value::String(s) => s.clone(),
            other => other.to_string(),
        },
        FieldType::StringList => match v {
            Value::Array(items) => items
                .iter()
                .map(|i| match i {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                })
                .collect::<Vec<_>>()
                .join(", "),
            other => other.to_string(),
        },
        FieldType::Number | FieldType::Select | FieldType::Text => match v {
            Value::String(s) => s.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        },
    }
}

/// 输入框文本 → Value（按字段类型）。空串由调用方处理（删字段）。
pub fn text_value(s: &str, ft: &FieldType) -> Value {
    let s = s.trim();
    match ft {
        FieldType::Number => {
            if let Ok(n) = s.parse::<i64>() {
                Value::Number(n.into())
            } else if let Ok(f) = s.parse::<f64>() {
                serde_json::Number::from_f64(f)
                    .map(Value::Number)
                    .unwrap_or_else(|| Value::String(s.into()))
            } else {
                Value::String(s.into())
            }
        }
        FieldType::Boolean => match s.to_lowercase().as_str() {
            "true" | "1" | "yes" | "是" => Value::Bool(true),
            _ => Value::Bool(false),
        },
        FieldType::Color => {
            let hex = s
                .strip_prefix("0x")
                .or_else(|| s.strip_prefix("0X"))
                .unwrap_or(s);
            let hex = hex.strip_prefix('#').unwrap_or(hex);
            u32::from_str_radix(hex, 16)
                .ok()
                .map(|n| Value::Number(n.into()))
                .unwrap_or_else(|| Value::String(s.into()))
        }
        FieldType::StringList => Value::Array(
            s.split(',')
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty())
                .map(Value::String)
                .collect(),
        ),
        FieldType::Select | FieldType::Text => Value::String(s.into()),
    }
}

/// 下一段是否数组下标（决定自动创建的容器类型）。
fn seg_is_index(next: Option<&&str>) -> bool {
    next.map(|s| s.parse::<usize>().is_ok()).unwrap_or(false)
}

/// 按 pointer 写值（缺中间容器自动创建；数组段用数字下标）。
pub fn apply_set(root: &mut Value, pointer: &str, value: Value) {
    let segs: Vec<&str> = pointer.split('/').filter(|s| !s.is_empty()).collect();
    if segs.is_empty() {
        *root = value;
        return;
    }
    let mut cur = root;
    for (i, seg) in segs.iter().enumerate() {
        let last = i + 1 == segs.len();
        let next = segs.get(i + 1);
        cur = match cur {
            Value::Object(map) => {
                if last {
                    map.insert((*seg).to_string(), value.clone());
                    break;
                }
                map.entry((*seg).to_string()).or_insert_with(|| {
                    if seg_is_index(next) {
                        Value::Array(Vec::new())
                    } else {
                        Value::Object(Default::default())
                    }
                })
            }
            Value::Array(items) => {
                let idx: usize = seg.parse().unwrap_or(items.len());
                if idx >= items.len() {
                    items.resize_with(idx + 1, || Value::Null);
                }
                if last {
                    items[idx] = value.clone();
                    break;
                }
                &mut items[idx]
            }
            _ => break,
        };
    }
}

/// 按 pointer 删值（父对象删键 / 数组删项 / 顶层删段）。
pub fn remove_at(root: &mut Value, pointer: &str) {
    let segs: Vec<&str> = pointer.split('/').filter(|s| !s.is_empty()).collect();
    if segs.len() < 2 {
        if let (Some(key), Value::Object(map)) = (segs.first(), root) {
            map.remove(*key);
        }
        return;
    }
    let mut cur = root;
    for seg in &segs[..segs.len() - 1] {
        cur = match cur {
            Value::Object(map) => match map.get_mut(*seg) {
                Some(v) => v,
                None => return,
            },
            Value::Array(items) => {
                let idx: usize = seg.parse().unwrap_or(usize::MAX);
                match items.get_mut(idx) {
                    Some(v) => v,
                    None => return,
                }
            }
            _ => return,
        };
    }
    let last = segs[segs.len() - 1];
    match cur {
        Value::Object(map) => {
            map.remove(last);
        }
        Value::Array(items) => {
            let idx: usize = last.parse().unwrap_or(usize::MAX);
            if idx < items.len() {
                items.remove(idx);
            }
        }
        _ => {}
    }
}

/// 版本徽标：path 命中的特性中「引入版本晚于目标」者 → `需 ≥ v`。
/// 目标 latest = None（不过滤）。
pub fn feature_badge(catalog: &Catalog, path: &str, target: &str) -> Option<String> {
    if target == "latest" {
        return None;
    }
    let latest_introduced = catalog
        .features_for_path(path)
        .iter()
        .map(|f| f.introduced_in.as_str())
        .max();
    match latest_introduced {
        Some(v) if compare_versions(target, v) == Ordering::Less => Some(format!("需 ≥ {v}")),
        _ => None,
    }
}

/// 兼容报告口径的不支持路径（capabilities().unsupported_paths）。
pub fn unsupported_paths(catalog: &Catalog, target: &str) -> Vec<String> {
    if target == "latest" {
        return Vec::new();
    }
    catalog.capabilities(target).unsupported_paths
}

/// 当前值是否已配置（Null/缺失 = 未配置）。
pub fn is_set(v: Option<&Value>) -> bool {
    v.map(|v| !v.is_null()).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn set_creates_intermediate() {
        let mut root = json!({});
        apply_set(&mut root, "/keyboard/qwerty/layout/columns", json!(10));
        assert_eq!(root["keyboard"]["qwerty"]["layout"]["columns"], json!(10));
    }

    #[test]
    fn set_creates_array_for_index_seg() {
        let mut root = json!({});
        apply_set(&mut root, "/xime_index/base_urls/0", json!("a"));
        assert_eq!(root["xime_index"]["base_urls"], json!(["a"]));
    }

    #[test]
    fn remove_at_object_and_root() {
        let mut root = json!({"metadata": {"app_name": "X"}, "style": {"dark_mode": 0}});
        remove_at(&mut root, "/metadata/app_name");
        remove_at(&mut root, "/style");
        assert_eq!(root["metadata"], json!({}));
        assert!(root.get("style").is_none());
    }

    #[test]
    fn remove_array_item() {
        let mut root = json!({"xime_index": {"base_urls": ["a", "b", "c"]}});
        remove_at(&mut root, "/xime_index/base_urls/1");
        assert_eq!(root["xime_index"]["base_urls"], json!(["a", "c"]));
    }

    #[test]
    fn color_roundtrip() {
        let v = text_value("0xFF8F73E2", &FieldType::Color);
        assert_eq!(value_text(Some(&v), &FieldType::Color), "0xFF8F73E2");
        let n = text_value("ff8f73e2", &FieldType::Color);
        assert_eq!(n, json!(4287591394u32));
    }

    #[test]
    fn list_roundtrip() {
        let v = text_value("a, b ,c", &FieldType::StringList);
        assert_eq!(v, json!(["a", "b", "c"]));
        assert_eq!(value_text(Some(&v), &FieldType::StringList), "a, b, c");
    }

    #[test]
    fn badge_needs_newer() {
        let catalog = Catalog::builtin();
        // 任挑一个有路径模式的特性：目标 2.0.0 远早于引入 → 应有徽标
        let hit = catalog
            .features
            .iter()
            .find(|f| !f.path_patterns.is_empty());
        if let Some(f) = hit {
            let path = f.path_patterns[0].replace("/*", "/x");
            let newer = compare_versions("2.0.0", &f.introduced_in) == Ordering::Less;
            if newer {
                assert!(
                    feature_badge(&catalog, &path, "2.0.0").is_some(),
                    "{} 应有徽标",
                    path
                );
            }
            assert!(feature_badge(&catalog, &path, "latest").is_none());
        }
    }
}
