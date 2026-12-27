//! 文档级合并引擎（`docs/config-merge-rules.md`）。
//!
//! 输入：基座（目标版本 `xime.yaml`）+ 用户覆盖层 `xime.custom.yaml` → 合并文档。
//! 规则：标量/映射逐字段覆盖；列表整段替换（非空才生效）；`schemas` 并集追加；
//! `style` 只合并 color_scheme/dark_mode；`color_schemes` 字段级深合并（dynamic OR、
//! 三个 Background 对象整体覆盖）；`keyboard.key` 按键盘覆盖（`_tablet` 整体替换）；
//! `keyboard.fonts` 空串显式清空有效；`keys.<id>` style-only 保留手势（见 [`crate::gesture`]）。
//!
//! 注意：这是**文档层**合并（产出可导出的完整 YAML 树）；强类型 Resolved 在
//! [`crate::resolved`] 再做语义解析（段类型/布局/手势/版本门控）。

use serde_json::{Map, Value};

use crate::gesture::merge_key_bindings_json;

/// 合并文档：`base`（基座）+ `custom`（覆盖层）→ 完整配置树。
pub fn merge_document(base: &Value, custom: &Value) -> Value {
    let (Some(base_map), Some(custom_map)) = (base.as_object(), custom.as_object()) else {
        return custom.clone();
    };
    let mut out = base_map.clone();
    for (key, cv) in custom_map {
        let bv = out.get(key);
        let merged = match key.as_str() {
            "metadata" => merge_object(bv, cv),
            "xime_index" => merge_xime_index(bv, cv),
            "style" => merge_style(bv, cv),
            "color_schemes" => merge_color_schemes(bv, cv),
            "correction" | "fuzzy_pinyin" => merge_schemas_section(bv, cv),
            "candidate_bar_icons" => merge_candidate_bar_icons(bv, cv),
            "keyboard" => merge_keyboard(bv, cv),
            // 未列入 XimeConfig 的顶层字段：文档层保留，custom 覆盖
            _ => cv.clone(),
        };
        out.insert(key.clone(), merged);
    }
    Value::Object(out)
}

/// 通用对象逐字段合并（对象递归、列表/标量替换）。
fn merge_object(base: Option<&Value>, custom: &Value) -> Value {
    let (Some(b), Some(c)) = (base.and_then(|v| v.as_object()), custom.as_object()) else {
        return custom.clone();
    };
    let mut out = b.clone();
    for (k, cv) in c {
        let merged = match (out.get(k), cv) {
            (Some(bv), Value::Object(_)) => merge_object(Some(bv), cv),
            _ => cv.clone(),
        };
        out.insert(k.clone(), merged);
    }
    Value::Object(out)
}

/// `xime_index`：base_urls 非空列表整段替换，其余字段级。
fn merge_xime_index(base: Option<&Value>, custom: &Value) -> Value {
    let (Some(b), Some(c)) = (base.and_then(|v| v.as_object()), custom.as_object()) else {
        return custom.clone();
    };
    let mut out = b.clone();
    for (k, cv) in c {
        if k == "base_urls" {
            if is_nonempty_list(cv) {
                out.insert(k.clone(), cv.clone());
            }
            // 空列表/缺省 → 回退基座
        } else {
            out.insert(k.clone(), cv.clone());
        }
    }
    Value::Object(out)
}

/// `candidate_bar_icons`：字段级合并；`toolbar_icons(_dark)` 按 id 合并（Q-34）。
fn merge_candidate_bar_icons(base: Option<&Value>, custom: &Value) -> Value {
    let (Some(b), Some(c)) = (base.and_then(|v| v.as_object()), custom.as_object()) else {
        return custom.clone();
    };
    let mut out = b.clone();
    for (k, cv) in c {
        if k == "toolbar_icons" || k == "toolbar_icons_dark" {
            let merged = match (out.get(k), cv.as_object()) {
                (Some(Value::Object(bm)), Some(cm)) => {
                    let mut m = bm.clone();
                    for (ik, iv) in cm {
                        m.insert(ik.clone(), iv.clone());
                    }
                    Value::Object(m)
                }
                _ => cv.clone(),
            };
            out.insert(k.clone(), merged);
        } else {
            out.insert(k.clone(), cv.clone());
        }
    }
    Value::Object(out)
}

/// `style`：只合并 color_scheme（light/dark 字段级）与 dark_mode；其余字段文档层保留。
fn merge_style(base: Option<&Value>, custom: &Value) -> Value {
    let (Some(b), Some(c)) = (base.and_then(|v| v.as_object()), custom.as_object()) else {
        return custom.clone();
    };
    let mut out = b.clone();
    for (k, cv) in c {
        match k.as_str() {
            "color_scheme" => {
                out.insert(k.clone(), merge_color_scheme(b.get("color_scheme"), cv));
            }
            "dark_mode" => {
                out.insert(k.clone(), cv.clone());
            }
            _ => {
                out.insert(k.clone(), cv.clone());
            }
        }
    }
    Value::Object(out)
}

/// `style.color_scheme`：字符串 → light=值（dark 保留基座）；对象 → light/dark 字段级。
fn merge_color_scheme(base: Option<&Value>, custom: &Value) -> Value {
    match custom {
        Value::String(s) => {
            let mut out = Map::new();
            if let Some(bv) = base.and_then(|v| v.as_object()) {
                if let Some(dark) = bv.get("dark") {
                    out.insert("dark".into(), dark.clone());
                }
            }
            out.insert("light".into(), Value::String(s.clone()));
            Value::Object(out)
        }
        Value::Object(_) => merge_object(base, custom),
        _ => custom.clone(),
    }
}

/// `color_schemes`：同名主题字段级深合并；`name` 空回退；`dynamic_color` OR；
/// 三个 Background 对象整体覆盖；新主题追加。
fn merge_color_schemes(base: Option<&Value>, custom: &Value) -> Value {
    let (Some(b), Some(c)) = (base.and_then(|v| v.as_object()), custom.as_object()) else {
        return custom.clone();
    };
    let mut out = b.clone();
    const BACKGROUND_FIELDS: &[&str] = &[
        "keyboard_background",
        "key_background",
        "candidate_bar_background",
    ];
    for (id, cv) in c {
        let merged = match out.get(id) {
            Some(bv) if bv.is_object() && cv.is_object() => {
                let mut scheme = bv.as_object().cloned().unwrap();
                let cm = cv.as_object().unwrap();
                for (k, v) in cm {
                    let final_v = if BACKGROUND_FIELDS.contains(&k.as_str()) {
                        // Background 对象整体覆盖
                        v.clone()
                    } else if k == "dynamic_color" {
                        // OR：custom=false 不能关闭内置动态主题
                        let b_dyn = scheme.get("dynamic_color").and_then(|x| x.as_bool());
                        let c_dyn = v.as_bool();
                        Value::Bool(b_dyn.unwrap_or(false) || c_dyn.unwrap_or(false))
                    } else if k == "name" {
                        // 空串回退基座名
                        if v.as_str().is_some_and(str::is_empty) {
                            scheme.get("name").cloned().unwrap_or(v.clone())
                        } else {
                            v.clone()
                        }
                    } else {
                        v.clone()
                    };
                    scheme.insert(k.clone(), final_v);
                }
                Value::Object(scheme)
            }
            _ => cv.clone(),
        };
        out.insert(id.clone(), merged);
    }
    Value::Object(out)
}

/// `correction` / `fuzzy_pinyin`：schemas 并集追加（基座序 + custom 新增），其余字段级。
fn merge_schemas_section(base: Option<&Value>, custom: &Value) -> Value {
    let (Some(b), Some(c)) = (base.and_then(|v| v.as_object()), custom.as_object()) else {
        return custom.clone();
    };
    let mut out = b.clone();
    for (k, cv) in c {
        if k == "schemas" {
            out.insert(k.clone(), union_lists(b.get("schemas"), cv));
        } else {
            out.insert(k.clone(), merge_object(out.get(k), cv));
        }
    }
    Value::Object(out)
}

/// 列表并集（去重，基座序在前）。
fn union_lists(base: Option<&Value>, custom: &Value) -> Value {
    let mut out: Vec<Value> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for src in [base, Some(custom)] {
        if let Some(items) = src.and_then(|v| v.as_array()) {
            for item in items {
                let key = item.to_string();
                if seen.insert(key) {
                    out.push(item.clone());
                }
            }
        }
    }
    Value::Array(out)
}

/// `keyboard` 段合并。
fn merge_keyboard(base: Option<&Value>, custom: &Value) -> Value {
    let (Some(b), Some(c)) = (base.and_then(|v| v.as_object()), custom.as_object()) else {
        return custom.clone();
    };
    let mut out = b.clone();
    for (k, cv) in c {
        let merged = match k.as_str() {
            "actions" => merge_object(bv_or_none(&out, "actions"), cv),
            "colors" | "background" | "shadow" | "fonts" => merge_object(bv_or_none(&out, k), cv),
            "key" => merge_key_section(bv_or_none(&out, "key"), cv),
            _ => merge_section(bv_or_none(&out, k), cv),
        };
        out.insert(k.clone(), merged);
    }
    Value::Object(out)
}

fn bv_or_none<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    map.get(key)
}

/// `keyboard.key`：全局字段级；按键盘覆盖按名逐字段；`<名>_tablet` 整体替换。
fn merge_key_section(base: Option<&Value>, custom: &Value) -> Value {
    let (Some(b), Some(c)) = (base.and_then(|v| v.as_object()), custom.as_object()) else {
        return custom.clone();
    };
    let mut out = b.clone();
    for (k, cv) in c {
        let merged = if k.ends_with("_tablet") {
            // 平板覆盖整体替换（Q-23）
            cv.clone()
        } else {
            match out.get(k) {
                Some(bv) if bv.is_object() && cv.is_object() => merge_object(Some(bv), cv),
                _ => cv.clone(),
            }
        };
        out.insert(k.clone(), merged);
    }
    Value::Object(out)
}

/// 单个 section 合并（qwerty/t9/number/.../自定义段）。
fn merge_section(base: Option<&Value>, custom: &Value) -> Value {
    let (Some(b), Some(c)) = (base.and_then(|v| v.as_object()), custom.as_object()) else {
        return custom.clone();
    };
    let mut out = b.clone();
    for (k, cv) in c {
        let merged = match k.as_str() {
            "schemas" => union_lists(b.get("schemas"), cv),
            "side_symbols" => {
                if is_nonempty_list(cv) {
                    cv.clone()
                } else {
                    out.get("side_symbols")
                        .cloned()
                        .unwrap_or_else(|| cv.clone())
                }
            }
            "layout" => merge_layout(b.get("layout"), cv),
            "keys" => merge_key_bindings_json(b.get("keys"), cv),
            _ => cv.clone(), // type/button_layout/其余：custom 覆盖
        };
        out.insert(k.clone(), merged);
    }
    Value::Object(out)
}

/// `layout` 合并：rows 整段替换（custom 有即替换）；columns/row_align 独立回退；
/// 面板/T9 的 left/rows/right 非空才替换。
fn merge_layout(base: Option<&Value>, custom: &Value) -> Value {
    let (Some(b), Some(c)) = (base.and_then(|v| v.as_object()), custom.as_object()) else {
        return custom.clone();
    };
    let mut out = b.clone();
    for (k, cv) in c {
        let merged = match k.as_str() {
            "rows" => {
                if is_nonempty_list(cv) {
                    cv.clone()
                } else {
                    out.get("rows").cloned().unwrap_or_else(|| cv.clone())
                }
            }
            "left" | "right" => {
                if is_nonempty_list(cv) {
                    cv.clone()
                } else {
                    out.get(k).cloned().unwrap_or_else(|| cv.clone())
                }
            }
            _ => cv.clone(), // columns/row_align 独立
        };
        out.insert(k.clone(), merged);
    }
    Value::Object(out)
}

fn is_nonempty_list(v: &Value) -> bool {
    v.as_array().is_some_and(|a| !a.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn base() -> Value {
        json!({
            "metadata": {"app_name": "Xime", "app_version": ">=2.5.0", "config_version": 1},
            "xime_index": {"base_urls": ["https://index.ximei.me/"]},
            "style": {"color_scheme": {"light": "lavender_purple", "dark": "slate_gray"}, "dark_mode": 2},
            "correction": {"schemas": ["wubi86", "pinyin_simp"]},
            "fuzzy_pinyin": {"schemas": ["pinyin_simp"]},
            "color_schemes": {
                "lavender_purple": {
                    "name": "薰衣草紫",
                    "primary_color": "0x8F73E2",
                    "dynamic_color": false,
                    "keyboard_background": {"type": "solid", "color": "0xE3E4E8"}
                },
                "slate_gray": {"name": "石板灰"}
            },
            "keyboard": {
                "colors": {"key_bg_color": "0xFFFFFF"},
                "key": {"corner_radius": 8, "spacing_x": 2, "t9": {"spacing_x": 2, "spacing_y": 2}, "t9_tablet": {"spacing_x": 4, "spacing_y": 6}},
                "shadow": {"enabled": true, "elevation": 0.5},
                "fonts": {"key_font": "", "candidate_font": ""},
                "qwerty": {
                    "button_layout": "standard",
                    "layout": {"rows": [["q", "w"], ["a", "s"]], "row_align": "uniform"},
                    "keys": {"q": {"tap": "q", "swipe_up": "1", "width": 1.0}, "shift": {"width": 1.4, "tap": {"action": "command", "value": "shift_single"}}}
                },
                "t9": {
                    "type": "t9",
                    "schemas": ["t9_pinyin"],
                    "layout": {"left": ["candidates"], "rows": [["1", "2", "3"]], "right": ["delete"]},
                    "side_symbols": ["，", "。"],
                    "keys": {"1": {"tap": {"label": "分词"}}}
                }
            }
        })
    }

    #[test]
    fn metadata_fieldwise() {
        let custom = json!({"metadata": {"app_name": "MyXime"}});
        let out = merge_document(&base(), &custom);
        assert_eq!(out["metadata"]["app_name"], "MyXime");
        assert_eq!(out["metadata"]["config_version"], 1);
    }

    #[test]
    fn base_urls_replace_and_empty_fallback() {
        let out = merge_document(
            &base(),
            &json!({"xime_index": {"base_urls": ["https://a/"]}}),
        );
        assert_eq!(out["xime_index"]["base_urls"], json!(["https://a/"]));
        let out = merge_document(&base(), &json!({"xime_index": {"base_urls": []}}));
        assert_eq!(
            out["xime_index"]["base_urls"],
            json!(["https://index.ximei.me/"])
        );
    }

    #[test]
    fn style_color_scheme_forms() {
        // 字符串形式：light 覆盖、dark 保留
        let out = merge_document(&base(), &json!({"style": {"color_scheme": "slate_gray"}}));
        assert_eq!(
            out["style"]["color_scheme"],
            json!({"light": "slate_gray", "dark": "slate_gray"})
        );
        // 对象形式字段级
        let out = merge_document(
            &base(),
            &json!({"style": {"color_scheme": {"dark": "ocean_blue"}}}),
        );
        assert_eq!(out["style"]["color_scheme"]["light"], "lavender_purple");
        assert_eq!(out["style"]["color_scheme"]["dark"], "ocean_blue");
    }

    #[test]
    fn schemas_union() {
        let out = merge_document(
            &base(),
            &json!({"correction": {"schemas": ["wanxiang", "wubi86"]}, "fuzzy_pinyin": {"schemas": ["wanxiang"]}}),
        );
        assert_eq!(
            out["correction"]["schemas"],
            json!(["wubi86", "pinyin_simp", "wanxiang"])
        );
        assert_eq!(
            out["fuzzy_pinyin"]["schemas"],
            json!(["pinyin_simp", "wanxiang"])
        );
    }

    #[test]
    fn color_schemes_deep_merge() {
        let custom = json!({
            "color_schemes": {
                "lavender_purple": {
                    "name": "",
                    "primary_color": "0x112233",
                    "dynamic_color": true,
                    "keyboard_background": {"type": "image", "src": "bg.jpg"}
                },
                "new_theme": {"name": "新主题"}
            }
        });
        let out = merge_document(&base(), &custom);
        let lp = &out["color_schemes"]["lavender_purple"];
        assert_eq!(lp["name"], "薰衣草紫"); // 空名回退
        assert_eq!(lp["primary_color"], "0x112233");
        assert_eq!(lp["dynamic_color"], true);
        assert_eq!(lp["keyboard_background"]["type"], "image"); // 整体覆盖
        assert!(out["color_schemes"]["new_theme"].is_object());
        assert!(out["color_schemes"]["slate_gray"].is_object()); // 保留
    }

    #[test]
    fn dynamic_color_or_cannot_disable() {
        let custom = json!({"color_schemes": {"lavender_purple": {"dynamic_color": false}}});
        // 基座 false + custom false → false
        let out = merge_document(&base(), &custom);
        assert_eq!(
            out["color_schemes"]["lavender_purple"]["dynamic_color"],
            false
        );
    }

    #[test]
    fn key_section_tablet_replace() {
        let custom =
            json!({"keyboard": {"key": {"corner_radius": 12, "t9_tablet": {"spacing_x": 9}}}});
        let out = merge_document(&base(), &custom);
        assert_eq!(out["keyboard"]["key"]["corner_radius"], 12);
        assert_eq!(out["keyboard"]["key"]["spacing_x"], 2); // 全局字段保留
                                                            // _tablet 整体替换（不是字段合并）
        assert_eq!(out["keyboard"]["key"]["t9_tablet"], json!({"spacing_x": 9}));
        // 按键盘覆盖按名逐字段
        let custom = json!({"keyboard": {"key": {"t9": {"spacing_y": 8}}}});
        let out = merge_document(&base(), &custom);
        assert_eq!(
            out["keyboard"]["key"]["t9"],
            json!({"spacing_x": 2, "spacing_y": 8})
        );
    }

    #[test]
    fn fonts_empty_string_wins() {
        let custom = json!({"keyboard": {"fonts": {"key_font": "my.ttf"}}});
        let out = merge_document(&base(), &custom);
        assert_eq!(out["keyboard"]["fonts"]["key_font"], "my.ttf");
        assert_eq!(out["keyboard"]["fonts"]["candidate_font"], "");
    }

    #[test]
    fn section_keys_style_only() {
        let custom = json!({
            "keyboard": {"qwerty": {"keys": {"q": {"background": "accent"}}}}
        });
        let out = merge_document(&base(), &custom);
        let q = &out["keyboard"]["qwerty"]["keys"]["q"];
        assert_eq!(q["tap"], "q"); // 保留 base 手势
        assert_eq!(q["swipe_up"], "1");
        assert_eq!(q["background"], "accent");
    }

    #[test]
    fn section_keys_full_replace() {
        let custom = json!({
            "keyboard": {"qwerty": {"keys": {"q": {"tap": "Q"}}}}
        });
        let out = merge_document(&base(), &custom);
        let q = &out["keyboard"]["qwerty"]["keys"]["q"];
        assert_eq!(q["tap"], "Q");
        assert!(q.get("swipe_up").is_none()); // 整键替换
    }

    #[test]
    fn section_schemas_and_side_symbols() {
        let custom = json!({
            "keyboard": {"t9": {"schemas": ["wanxiang_t9"], "side_symbols": ["，"]}}
        });
        let out = merge_document(&base(), &custom);
        assert_eq!(
            out["keyboard"]["t9"]["schemas"],
            json!(["t9_pinyin", "wanxiang_t9"])
        );
        assert_eq!(out["keyboard"]["t9"]["side_symbols"], json!(["，"]));
        // 空 side_symbols 回退
        let custom = json!({"keyboard": {"t9": {"side_symbols": []}}});
        let out = merge_document(&base(), &custom);
        assert_eq!(out["keyboard"]["t9"]["side_symbols"], json!(["，", "。"]));
    }

    #[test]
    fn layout_rows_replace_columns_independent() {
        let custom = json!({
            "keyboard": {"qwerty": {"layout": {"rows": [["z"]], "columns": 12}}}
        });
        let out = merge_document(&base(), &custom);
        assert_eq!(out["keyboard"]["qwerty"]["layout"]["rows"], json!([["z"]]));
        assert_eq!(out["keyboard"]["qwerty"]["layout"]["columns"], 12);
        assert_eq!(out["keyboard"]["qwerty"]["layout"]["row_align"], "uniform");
        // 独立保留
    }
}
