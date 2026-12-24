//! 合并规则回归（TODO 1.4）：`docs/config-merge-rules.md` §1–§8 关键条目。

use serde_json::{json, Value};
use xime_config_core::merge::merge_document;

fn yaml(s: &str) -> Value {
    xime_config_core::parser::yaml_to_value(s).expect("YAML 解析")
}

/// 仅外观覆盖保留基座手势（Q-12 / isStyleOnlyOverride）。
#[test]
fn style_only_preserves_gestures() {
    let base = yaml(
        r#"
keyboard:
  qwerty:
    keys:
      q:
        tap: "q"
        double_tap: "Q"
        long_press:
          values:
            - action: commit
              value: "1"
"#,
    );
    let custom = yaml(
        r#"
keyboard:
  qwerty:
    keys:
      q:
        background: 0xFF8F73E2
        text_color_dark: 0xFF202124
"#,
    );
    let merged = merge_document(&base, &custom);
    let q = &merged["keyboard"]["qwerty"]["keys"]["q"];
    // 手势保留
    assert_eq!(q["tap"], "q");
    assert_eq!(q["double_tap"], "Q");
    assert!(q["long_press"]["values"].is_array());
    // 外观写入
    assert_eq!(q["background"], 0xFF8F73E2u64);
    assert_eq!(q["text_color_dark"], 0xFF202124u64);
}

/// 行为字段整键替换（非 style-only）。
#[test]
fn behavior_field_replaces_key() {
    let base = yaml(
        r#"
keyboard:
  qwerty:
    keys:
      q:
        tap: "q"
        long_press:
          values: [{action: commit, value: "1"}]
"#,
    );
    let custom = yaml(
        r#"
keyboard:
  qwerty:
    keys:
      q:
        tap: "QQ"
"#,
    );
    let merged = merge_document(&base, &custom);
    let q = &merged["keyboard"]["qwerty"]["keys"]["q"];
    assert_eq!(q["tap"], "QQ");
    // 行为字段 → 整键替换（Q-12）：long_press 不再保留
    assert!(q.get("long_press").is_none());
}

/// 列表整段替换：layout.rows custom 覆盖基座。
#[test]
fn list_replacement_rows() {
    let base = yaml(
        r#"
keyboard:
  qwerty:
    layout:
      rows:
        - [q, w, e]
        - [a, s, d]
      row_align: uniform
"#,
    );
    let custom = yaml(
        r#"
keyboard:
  qwerty:
    layout:
      rows:
        - ["1", "2", "3"]
"#,
    );
    let merged = merge_document(&base, &custom);
    let rows = merged["keyboard"]["qwerty"]["layout"]["rows"]
        .as_array()
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0][0], "1");
    // row_align 未写 → 基座保留
    assert_eq!(
        merged["keyboard"]["qwerty"]["layout"]["row_align"],
        "uniform"
    );
}

/// rows/columns/row_align 三者独立合并（custom 只写 columns 不丢基座 rows）。
#[test]
fn layout_fields_independent_merge() {
    let base = yaml(
        r#"
keyboard:
  qwerty:
    layout:
      rows: [[q, w]]
      columns: 10
      row_align: stretch
"#,
    );
    let custom = yaml(
        r#"
keyboard:
  qwerty:
    layout:
      columns: 12
"#,
    );
    let merged = merge_document(&base, &custom);
    let layout = &merged["keyboard"]["qwerty"]["layout"];
    assert_eq!(layout["columns"], 12);
    assert!(layout["rows"].is_array());
    assert_eq!(layout["row_align"], "stretch");
}

/// schemas 并集追加（correction.schemas / fuzzy_pinyin.schemas）。
#[test]
fn schemas_union() {
    let base = yaml(
        r#"
correction:
  schemas:
    - terra_pinyin
fuzzy_pinyin:
  schemas:
    - terra_pinyin
"#,
    );
    let custom = yaml(
        r#"
correction:
  schemas:
    - luna_pinyin
fuzzy_pinyin:
  schemas:
    - luna_pinyin
"#,
    );
    let merged = merge_document(&base, &custom);
    let c = merged["correction"]["schemas"].as_array().unwrap();
    assert!(c.contains(&json!("terra_pinyin")));
    assert!(c.contains(&json!("luna_pinyin")));
    let f = merged["fuzzy_pinyin"]["schemas"].as_array().unwrap();
    assert_eq!(f.len(), 2);
}

/// color_schemes 字段级深合并 + dynamic_color OR + background 整体替换 + name 空回退。
#[test]
fn color_schemes_deep_merge() {
    let base = yaml(
        r#"
color_schemes:
  mine:
    name: "我的主题"
    primary_color: 0xFF6750A4
    dynamic_color: true
    key_bg_color: 0xFFFFFFFF
    keyboard_background:
      type: solid
      color: 0xFF111111
"#,
    );
    let custom = yaml(
        r#"
color_schemes:
  mine:
    name: ""
    dynamic_color: false
    key_bg_color: 0xFFEEEEEE
    keyboard_background:
      type: gradient
      colors: [0xFF000000, 0xFFFFFFFF]
      angle: 45
"#,
    );
    let merged = merge_document(&base, &custom);
    let scheme = &merged["color_schemes"]["mine"];
    // name 空 → 回退基座名
    assert_eq!(scheme["name"], "我的主题");
    // 未写字段保留
    assert_eq!(scheme["primary_color"], 0xFF6750A4u64);
    // custom 字段覆盖
    assert_eq!(scheme["key_bg_color"], 0xFFEEEEEEu64);
    // dynamic_color OR
    assert_eq!(scheme["dynamic_color"], true);
    // background 整体替换（gradient 不带基座 solid 的 color）
    let bg = &scheme["keyboard_background"];
    assert_eq!(bg["type"], "gradient");
    assert!(bg["colors"].is_array());
    assert_eq!(bg["angle"], 45);
    assert!(bg.get("color").is_none());
}

/// base_urls 整段替换。
#[test]
fn base_urls_replacement() {
    let base = yaml(
        r#"
xime_index:
  base_urls:
    - https://a/
    - https://b/
"#,
    );
    let custom = yaml(
        r#"
xime_index:
  base_urls:
    - https://c/
"#,
    );
    let merged = merge_document(&base, &custom);
    let urls = merged["xime_index"]["base_urls"].as_array().unwrap();
    assert_eq!(urls.len(), 1);
    assert_eq!(urls[0], "https://c/");
}

/// keyboard.colors tiered：custom 字段覆盖基座，其余保留。
#[test]
fn keyboard_colors_tiered() {
    let base = yaml(
        r#"
keyboard:
  colors:
    key_bg_color: 0xFFFFFFFF
    key_bg_color_dark: 0xFF202124
    key_text_color: 0xFF202124
"#,
    );
    let custom = yaml(
        r#"
keyboard:
  colors:
    key_bg_color_dark: 0xFF303030
"#,
    );
    let merged = merge_document(&base, &custom);
    let colors = &merged["keyboard"]["colors"];
    assert_eq!(colors["key_bg_color"], 0xFFFFFFFFu64);
    assert_eq!(colors["key_bg_color_dark"], 0xFF303030u64);
    assert_eq!(colors["key_text_color"], 0xFF202124u64);
}

/// 标量/映射逐字段覆盖，未写回退基座（§1）。
#[test]
fn scalar_mapping_fallback() {
    let base = yaml(
        r#"
style:
  color_scheme:
    light: lavender_purple
    dark: slate_gray
  dark_mode: 2
metadata:
  app_name: Xime
  config_version: 1
"#,
    );
    let custom = yaml(
        r#"
style:
  color_scheme:
    light: mu_shan_zi
metadata:
  app_name: ""
"#,
    );
    let merged = merge_document(&base, &custom);
    assert_eq!(merged["style"]["color_scheme"]["light"], "mu_shan_zi");
    assert_eq!(merged["style"]["color_scheme"]["dark"], "slate_gray");
    assert_eq!(merged["style"]["dark_mode"], 2);
    assert_eq!(merged["metadata"]["app_name"], "");
    assert_eq!(merged["metadata"]["config_version"], 1);
}

/// side_symbols 整段替换。
#[test]
fn side_symbols_replacement() {
    let base = yaml(
        r#"
keyboard:
  t9:
    side_symbols: [，, 。, ？, ！]
"#,
    );
    let custom = yaml(
        r#"
keyboard:
  t9:
    side_symbols: [〜, ～]
"#,
    );
    let merged = merge_document(&base, &custom);
    let syms = merged["keyboard"]["t9"]["side_symbols"].as_array().unwrap();
    assert_eq!(syms.len(), 2);
}
