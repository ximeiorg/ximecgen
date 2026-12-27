//! 旧 schema 对照测试（`validator` legacy 通道；Q-18/Q-22）：旧 `'` 逗号键、
//! 数组绑定、3 行 rows → hints；干净配置（含基座快照）静默；hints 不影响 valid。

use serde_json::json;
use xime_config_core::{bases, parser, validator};

#[test]
fn legacy_comma_key_and_array_binding() {
    let cfg = json!({
        "keyboard": {
            "qwerty": {
                "layout": {
                    "rows": [
                        ["q", "w", "'", "m"],
                        [["z", "x"], "c", "v"]
                    ]
                },
                "keys": {
                    "'": { "tap": { "action": "commit" } },
                    "q": { "long_press": ["one", "two"] },
                    "a": { "tap": "commit", "long_press": { "values": ["x"] } }
                }
            }
        }
    });
    let r = validator::validate(&cfg);
    assert!(r.valid);
    let hints: Vec<(&str, &str)> = r
        .hints
        .iter()
        .map(|h| (h.path.as_str(), h.message.as_str()))
        .collect();
    // rows 内旧逗号键（含合并键组行的递归扫描）
    assert!(hints
        .iter()
        .any(|(p, m)| *p == "/keyboard/qwerty/layout/rows/0" && m.contains("comma")));
    // keys 映射旧键名
    assert!(hints.iter().any(|(p, _)| *p == "/keyboard/qwerty/keys/'"));
    // 数组绑定
    assert!(hints
        .iter()
        .any(|(p, m)| *p == "/keyboard/qwerty/keys/q/long_press" && m.contains("数组")));
    // 对象形态 long_press 不误报
    assert!(!hints.iter().any(|(p, _)| p.ends_with("/keys/a/long_press")));
    // severity 通道
    assert!(r.hints.iter().all(|h| h.severity == "hint"));
}

#[test]
fn legacy_three_row_qwerty() {
    let cfg = json!({
        "keyboard": {
            "qwerty": { "layout": { "rows": [["q", "w"], ["e", "r"], ["a", "s"]] } }
        }
    });
    let r = validator::validate(&cfg);
    assert_eq!(r.hints.len(), 1);
    assert_eq!(r.hints[0].path, "/keyboard/qwerty/layout/rows");
    assert!(r.hints[0].message.contains("Q-22"));
}

#[test]
fn legacy_hints_clean_on_base() {
    // 基座快照（v3.7.2 工作区）应零提示
    let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).expect("基座解析");
    let r = validator::validate(&base);
    assert!(
        r.hints.is_empty(),
        "基座不应有旧 schema 提示：{:?}",
        r.hints
    );
}
