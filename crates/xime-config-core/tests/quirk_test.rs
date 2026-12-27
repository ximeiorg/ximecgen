//! Xime 关键 quirk 测试（TODO 1.4 / `docs/config-quirks.md`）。
//!
//! 只覆盖解析/合并/Resolved 层可验证的条目（渲染层 quirk 归阶段 2）。

use serde_json::{json, Value};
use xime_config_core::resolved::ResolveOptions;
use xime_config_core::{bases, gesture, merge, parser, resolved, rows, validator, warning::code};
use xime_versions::Catalog;

fn yaml(s: &str) -> Value {
    parser::yaml_to_value(s).expect("YAML 解析")
}

fn catalog() -> Catalog {
    Catalog::builtin()
}

fn base_value() -> Value {
    parser::yaml_to_value(bases::BUILTIN_BASE_YAML).expect("基座解析")
}

fn resolve(yaml_custom: &str, opts: ResolveOptions) -> resolved::ResolvedConfig {
    let custom = if yaml_custom.trim().is_empty() {
        Value::Object(serde_json::Map::new())
    } else {
        yaml(yaml_custom)
    };
    resolved::resolve(&base_value(), &custom, &catalog(), &opts)
}

fn default_opts() -> ResolveOptions {
    ResolveOptions {
        target_version: Some("3.7.2".into()),
        ..Default::default()
    }
}

/// Q-14：elevation 浮点 toIntOrNull 失败回退 1；corner_radius 回退 shadow.shape_radius。
#[test]
fn q14_shadow_elevation_and_corner_radius() {
    let cfg = resolve(
        r#"
keyboard:
  shadow:
    elevation: 0.5
  key:
    spacing_x: 3
"#,
        default_opts(),
    );
    // 基座 elevation 0.5 → 回退 1 + 告警
    assert_eq!(cfg.keyboard.shadow.elevation, 1.0);
    assert!(cfg
        .warnings
        .iter()
        .any(|w| w.code == code::SHADOW_ELEVATION_FALLBACK));
    // corner_radius 缺失 → 回退 shadow.shape_radius（基座值）
    assert!(cfg.keyboard.key.corner_radius > 0.0);
    assert_eq!(cfg.keyboard.key.spacing_x, 3.0);
}

/// Q-15/Q-16：T9 三列布局 + 笔画键 id 为键面标签。
#[test]
fn q15_t9_three_columns() {
    let cfg = resolve("", default_opts());
    let t9 = cfg.keyboard.sections.iter().find(|s| s.id == "t9").unwrap();
    let (left, rows, right) = match &t9.layout {
        resolved::SectionLayout::T9 { left, rows, right } => (left, rows, right),
        other => panic!("t9 应为 T9 布局: {other:?}"),
    };
    // left 是键列表（candidates/symbol 各一行）
    assert!(!left.is_empty());
    assert!(!rows.is_empty());
    assert!(!right.is_empty());
    assert_eq!(t9.side_symbols.len(), 5);
}

/// Q-19：合并键默认手势（tap=send_rime 组 id、long_press 组内字母、swipe_up 数字）。
#[test]
fn q19_merged_key_defaults() {
    let binding = rows::merged_key_defaults("qw", 0);
    let tap = binding.tap.as_ref().unwrap();
    assert_eq!(tap.action.as_deref(), Some("send_rime"));
    assert_eq!(tap.value, "qw");
    let lp = binding
        .long_press
        .as_ref()
        .expect("多字母合并键有 long_press");
    let labels: Vec<&str> = lp.values.iter().map(|v| v.value.as_str()).collect();
    assert_eq!(labels, vec!["q", "w"]);
    // 单字母合并键无 long_press
    let single = rows::merged_key_defaults("q", 0);
    assert!(single.long_press.is_none());
}

/// Q-24：平板段整段替换（不继承基础段 keys）。
#[test]
fn q24_tablet_section_replacement() {
    let cfg = resolve(
        r#"
keyboard:
  qwerty_tablet:
    keys:
      q:
        tap: "TABLET"
"#,
        ResolveOptions {
            is_tablet: true,
            ..Default::default()
        },
    );
    let tablet = cfg
        .keyboard
        .sections
        .iter()
        .find(|s| s.id == "qwerty_tablet")
        .unwrap();
    assert_eq!(tablet.keys["q"].tap.as_ref().unwrap().value, "TABLET");
    // 不继承基础段：基座 qwerty_tablet 的其他键仍来自基座合并
    assert!(tablet.keys.len() > 1);
    // 非平板档：*_tablet 不出现
    let cfg2 = resolve(
        r#"
keyboard:
  qwerty_tablet:
    keys:
      q:
        tap: "TABLET"
"#,
        default_opts(),
    );
    assert!(!cfg2
        .keyboard
        .sections
        .iter()
        .any(|s| s.id == "qwerty_tablet"));
}

/// Q-25：keyboard.actions 预设 + {use} 引用；未知预设告警。
#[test]
fn q25_presets_and_use() {
    let cfg = resolve(
        r#"
keyboard:
  actions:
    my_space:
      action: command
      value: space
  qwerty:
    keys:
      q:
        tap:
          use: my_space
      w:
        tap:
          use: missing_preset
"#,
        default_opts(),
    );
    let qwerty = cfg
        .keyboard
        .sections
        .iter()
        .find(|s| s.id == "qwerty")
        .unwrap();
    // 预设展开
    let q = qwerty.keys["q"].tap.as_ref().unwrap();
    assert_eq!(q.action.as_deref(), Some("command"));
    assert_eq!(q.value.as_str(), "space");
    // 未知 use → 告警
    assert!(cfg.warnings.iter().any(|w| w.code == code::UNKNOWN_PRESET));
}

/// Q-26：app_version 约束（简单前缀比较；不满足仅告警）。
#[test]
fn q26_app_version_constraint() {
    let cfg = resolve(
        r#"
metadata:
  app_version: "<3.4.0"
"#,
        default_opts(),
    );
    assert!(cfg
        .warnings
        .iter()
        .any(|w| w.code == code::VERSION_CONSTRAINT));
    // 满足时无告警
    let cfg2 = resolve(
        r#"
metadata:
  app_version: ">=3.0.0"
"#,
        default_opts(),
    );
    assert!(!cfg2
        .warnings
        .iter()
        .any(|w| w.code == code::VERSION_CONSTRAINT));
}

/// Q-28：dynamic_color 合并为 OR（custom=false 关不掉基座 true）。
#[test]
fn q28_dynamic_color_or() {
    let custom = yaml(
        r#"
color_schemes:
  lavender_purple:
    dynamic_color: false
"#,
    );
    let base = base_value();
    // 基座该方案 dynamic_color 值任意：合并结果 = base || custom
    let merged = xime_config_core::merge::merge_document(&base, &custom);
    let out = merged["color_schemes"]["lavender_purple"]["dynamic_color"].as_bool();
    let base_val = base["color_schemes"]["lavender_purple"]["dynamic_color"]
        .as_bool()
        .unwrap_or(false);
    assert_eq!(out, Some(base_val || false));
    // 基座 true + custom false → true
    let base2 = json!({
        "color_schemes": { "s": { "dynamic_color": true, "name": "S" } }
    });
    let custom2 = yaml(
        r#"
color_schemes:
  s:
    dynamic_color: false
"#,
    );
    let merged2 = xime_config_core::merge::merge_document(&base2, &custom2);
    assert_eq!(
        merged2["color_schemes"]["s"]["dynamic_color"].as_bool(),
        Some(true)
    );
}

/// Q-29：fonts 空串是显式值（custom 写空串清空回系统默认；基座本身写 ""）。
#[test]
fn q29_fonts_empty_string_explicit() {
    let cfg = resolve(
        r#"
keyboard:
  fonts:
    key_font: "Inter"
"#,
        default_opts(),
    );
    assert_eq!(cfg.keyboard.fonts.key_font, "Inter");
    // 基座 fonts 四字段均为显式空串（系统默认字体）
    let cfg2 = resolve("", default_opts());
    assert_eq!(cfg2.keyboard.fonts.key_font, "");
    assert_eq!(cfg2.keyboard.fonts.candidate_font, "");
}

/// Q-27：keyboard.colors.keyboard_bg_color 保留在解析结果（Android 不读但文档有）。
#[test]
fn q27_colors_fields_preserved() {
    let cfg = resolve(
        r#"
keyboard:
  colors:
    keyboard_bg_color: 0xFF112233
    candidate_bar_bg_color_dark: 0xFF445566
"#,
        default_opts(),
    );
    assert_eq!(
        cfg.keyboard.colors.fields.get("keyboard_bg_color").copied(),
        Some(0xFF112233)
    );
    assert_eq!(
        cfg.keyboard
            .colors
            .fields
            .get("candidate_bar_bg_color_dark")
            .copied(),
        Some(0xFF445566)
    );
}

/// 长按数组简写告警 + ≤10 截断 + display 回退 bubble。
#[test]
fn long_press_array_shorthand_and_truncation() {
    let node = json!({
        "values": [
            {"action": "commit", "value": "1"},
            {"action": "commit", "value": "2"},
            {"action": "commit", "value": "3"},
            {"action": "commit", "value": "4"},
            {"action": "commit", "value": "5"},
            {"action": "commit", "value": "6"},
            {"action": "commit", "value": "7"},
            {"action": "commit", "value": "8"},
            {"action": "commit", "value": "9"},
            {"action": "commit", "value": "0"},
            {"action": "commit", "value": "11"},
            {"action": "commit", "value": "12"}
        ]
    });
    let mut ctx = gesture::GestureCtx {
        presets: &Default::default(),
        warnings: Vec::new(),
    };
    let lp = gesture::parse_long_press(&node, &mut ctx, "/keyboard/qwerty/keys/q/long_press")
        .expect("长按解析");
    assert_eq!(lp.values.len(), 10); // 截断
                                     // display 默认 bubble
    assert!(matches!(lp.display, gesture::DisplayMode::Bubble));

    // 数组简写（旧版 [a, b]）→ 告警
    let node2 = json!(["1", "2", "3"]);
    let mut ctx2 = gesture::GestureCtx {
        presets: &Default::default(),
        warnings: Vec::new(),
    };
    let lp2 = gesture::parse_long_press(&node2, &mut ctx2, "/keyboard/qwerty/keys/q/long_press");
    // v3 数组简写不再支持：告警 + 降级 None
    assert!(lp2.is_none());
    assert!(ctx2
        .warnings
        .iter()
        .any(|w| w.code == code::LONG_PRESS_ARRAY));
}

/// display=key/both → 按 bubble 处理并告警（Q-10 系）。
#[test]
fn long_press_display_fallback() {
    let node = json!({
        "display": "key",
        "values": [{"action": "commit", "value": "1"}]
    });
    let mut ctx = gesture::GestureCtx {
        presets: &Default::default(),
        warnings: Vec::new(),
    };
    let lp = gesture::parse_long_press(&node, &mut ctx, "/p").expect("解析");
    assert!(matches!(lp.display, gesture::DisplayMode::Bubble));
    assert!(!ctx.warnings.is_empty());
}

/// double_tap 仅 shift 生效，其余键告警。
#[test]
fn double_tap_shift_only() {
    let doc = yaml(
        r#"
keyboard:
  qwerty:
    keys:
      q:
        double_tap: "Q"
      shift:
        double_tap: "shift_caps"
"#,
    );
    let mut ctx = gesture::GestureCtx {
        presets: &Default::default(),
        warnings: Vec::new(),
    };
    let keys =
        gesture::parse_key_bindings(doc["keyboard"]["qwerty"].get("keys"), "qwerty", &mut ctx);
    assert!(keys.contains_key("q"));
    assert!(keys.contains_key("shift"));
    assert!(ctx
        .warnings
        .iter()
        .any(|w| w.code == code::DOUBLE_TAP_NON_SHIFT));
}

/// 颜色解析：6 位补 alpha、8 位保留、token 色、对比文字色。
#[test]
fn color_parsing_rules() {
    use xime_config_core::color::{contrast_text_color, parse_key_color, KeyColor};
    // 6 位 → 补 0xFF alpha
    assert_eq!(
        parse_key_color(&json!(0x8F73E2)).flatten(),
        Some(KeyColor::Hex(0xFF8F_73E2))
    );
    // 8 位保留
    assert_eq!(
        parse_key_color(&json!(0xFF8F73E2u64)).flatten(),
        Some(KeyColor::Hex(0xFF8F_73E2))
    );
    // 字符串 hex
    assert_eq!(
        parse_key_color(&json!("0x8F73E2")).flatten(),
        Some(KeyColor::Hex(0xFF8F_73E2))
    );
    // token
    assert_eq!(
        parse_key_color(&json!("accent")).flatten(),
        Some(KeyColor::Token("accent".into()))
    );
    // 对比文字色：深底白字、浅底黑字
    assert_eq!(contrast_text_color(0xFF202124), 0xFFE8EAED);
    assert_eq!(contrast_text_color(0xFFE8EAED), 0xFF202124);
}

/// isStyleOnlyOverride：仅外观 + sound 覆盖保留原手势。
#[test]
fn style_only_override() {
    // 仅外观 → style-only
    assert!(gesture::is_style_only_json(
        &json!({ "background": 0xFF8F73E2u64 })
    ));
    assert!(gesture::is_style_only_json(&json!({ "sound": "standard" })));
    // 外观 + tap → 非 style-only
    assert!(!gesture::is_style_only_json(
        &json!({ "background": 0xFF8F73E2u64, "tap": "q" })
    ));
    // 合并：基座手势保留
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
        background: 0xFF8F73E2
"#,
    );
    let merged = gesture::merge_key_binding_json(
        Some(&base["keyboard"]["qwerty"]["keys"]["q"]),
        &custom["keyboard"]["qwerty"]["keys"]["q"],
    );
    assert_eq!(merged["tap"], "q");
    assert!(merged["long_press"].is_object());
    assert_eq!(merged["background"], 0xFF8F73E2u64);
}

/// commit_literal_digit 推导：commit + composition literal + 单字符数字。
#[test]
fn commit_literal_digit_derivation() {
    let node = json!({
        "action": "commit",
        "value": "5",
        "composition": "literal"
    });
    let mut ctx = gesture::GestureCtx {
        presets: &Default::default(),
        warnings: Vec::new(),
    };
    let action = gesture::parse_key_action(&node, "tap", &mut ctx, "/p");
    assert_eq!(action.action.as_deref(), Some("commit_literal_digit"));
    // 非数字 → 保持 commit
    let node2 = json!({ "action": "commit", "value": "a", "composition": "literal" });
    let action2 = gesture::parse_key_action(&node2, "tap", &mut ctx, "/p");
    assert_eq!(action2.action.as_deref(), Some("commit"));
}

/// 版本约束函数（Q-26 前缀比较语义）。
#[test]
fn version_constraint_semantics() {
    use xime_versions::check_version_constraint;
    assert!(check_version_constraint(">=3.5.0", "3.7.2"));
    assert!(!check_version_constraint("<3.4.0", "3.7.2"));
    assert!(check_version_constraint("^3.5.0", "3.6.0")); // 同 major 即满足
    assert!(check_version_constraint("~3.5.0", "3.5.9"));
    assert!(check_version_constraint("==3.7.2", "3.7.2"));
    assert!(check_version_constraint("", "3.7.2")); // 空恒 true
    assert!(check_version_constraint("2.5.0", "3.7.2")); // 无操作符恒 true
}

/// 校验器与 `gesture.rs` 常量同源：合法动作/命令不误报（cursor_* / tab / cycle_schema /
/// select_candidate / command emoji|symbol）。
#[test]
fn validator_accepts_full_action_and_command_sets() {
    let cfg = json!({
        "metadata": { "app_name": "Xime" },
        "color_schemes": { "t": { "name": "T", "primary_color": 4287591394u64 } },
        "keyboard": {
            "qwerty": {
                "keys": {
                    "q": {
                        "tap": { "action": "cursor_left" },
                        "double_tap": { "action": "cursor_right" },
                        "swipe_up": { "action": "command", "value": "emoji" },
                        "swipe_down": { "action": "command", "value": "symbol" },
                        "swipe_left": { "action": "select_candidate", "value": "1" },
                        "swipe_right": { "action": "cycle_schema" },
                        "long_press": { "values": [ { "label": "a", "action": "tab" } ] }
                    }
                }
            }
        }
    });
    let r = validator::validate(&cfg);
    assert!(r.valid, "errors: {:?}", r.errors);
    let hits: Vec<_> = r
        .warnings
        .iter()
        .filter(|w| w.message.contains("未知动作") || w.message.contains("未知 command"))
        .collect();
    assert!(hits.is_empty(), "误报: {hits:?}");
}

/// 基座配置校验：合法字段（key.alpha/rim/覆盖、*_tablet、background）不再误报未知字段。
#[test]
fn validator_base_has_no_unknown_field_warnings() {
    use xime_config_core::bases;
    let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).unwrap();
    let r = validator::validate(&base);
    assert!(r.valid, "{:?}", r.errors);
    let unknown: Vec<_> = r
        .warnings
        .iter()
        .filter(|w| w.message.contains("未知字段") || w.message.contains("未知的"))
        .collect();
    assert!(unknown.is_empty(), "基座误报未知字段: {unknown:?}");
}

/// 自定义段 / 对象行 / 面板 left·right / side_symbols / background 范围校验。
#[test]
fn validator_sections_and_glass() {
    let ok = json!({
        "keyboard": {
            "qwerty": { "keys": {} },
            "my_custom": {
                "type": "full",
                "schemas": ["my_schema"],
                "layout": {
                    "columns": 10,
                    "row_align": "stretch",
                    "rows": [
                        { "keys": ["a", ["b", "c"]], "align": "uniform", "width": 0.8 },
                        { "keys": "- d, e" }
                    ]
                },
                "keys": {
                    "a": {
                        "corner_radius": 6,
                        "background": "accent",
                        "background_dark": "0x33FF0000",
                        "text_color": "theme.primary",
                        "text_color_dark": 4294967295u64,
                        "sound": "standard"
                    }
                }
            },
            "number": {
                "type": "columns",
                "layout": {
                    "left": [["+", "-"], "back"],
                    "rows": [[1, 2, 3]],
                    "right": ["delete", "enter"]
                }
            },
            "t9": { "side_symbols": ["，", "。"] },
            "background": { "alpha": 80, "alpha_dark": 70, "blur_radius": 20, "corner_radius": 12 },
            "key": {
                "alpha": 90, "alpha_dark": 80, "rim": 0.5,
                "qwerty": { "corner_radius": 10 },
                "qwerty_tablet": { "spacing_x": 4 },
                "t9_tablet": { "spacing_y": 4 }
            }
        },
        "correction": { "schemas": ["wubi86"] },
        "fuzzy_pinyin": { "schemas": ["pinyin_simp"] }
    });
    let r = validator::validate(&ok);
    assert!(r.valid, "{:?}", r.errors);
    let bad: Vec<_> = r
        .warnings
        .iter()
        .filter(|w| w.message.contains("未知"))
        .collect();
    assert!(bad.is_empty(), "误报: {bad:?}");

    let err_cfg = json!({
        "keyboard": {
            "x": { "type": "nope", "side_symbols": "bad" },
            "background": { "alpha": 5, "blur_radius": 999 },
            "number": { "layout": { "left": "not-array" } }
        }
    });
    let er = validator::validate(&err_cfg);
    assert!(!er.valid);
    let paths: Vec<_> = er.errors.iter().map(|e| e.path.as_str()).collect();
    assert!(paths.contains(&"keyboard/x/type"), "{paths:?}");
    assert!(paths.contains(&"keyboard/x/side_symbols"), "{paths:?}");
    assert!(paths.contains(&"keyboard/background/alpha"), "{paths:?}");
    assert!(
        paths.contains(&"keyboard/background/blur_radius"),
        "{paths:?}"
    );
    assert!(paths.contains(&"keyboard/number/layout/left"), "{paths:?}");
}

// ── 2026-12-26 Xime HEAD 对齐（Q-34–Q-37 模型层；渲染层归 parity 阶段）──

/// Q-37：`keyboard.key.background_image×4` 解析（trim + 空→null）+ 3.7.2 门控。
#[test]
fn q37_key_background_image_fields() {
    let cfg = resolve(
        r#"
keyboard:
  key:
    background_image: "themes/snow/key.9.png"
    background_image_dark: ""
    background_image_special: " themes/snow/key_fn.9.png "
    background_image_special_dark: null
"#,
        default_opts(),
    );
    let key = &cfg.keyboard.key;
    assert_eq!(
        key.background_image.as_deref(),
        Some("themes/snow/key.9.png")
    );
    assert_eq!(key.background_image_dark, None, "空串 → null");
    assert_eq!(
        key.background_image_special.as_deref(),
        Some("themes/snow/key_fn.9.png"),
        "trim 生效"
    );
    assert_eq!(key.background_image_special_dark, None);
    // 特性 glass.key-background-image 引入于 3.7.3-dev → 3.7.2 报不支持
    assert!(
        cfg.unsupported_fields
            .iter()
            .any(|u| u.path == "/keyboard/key/background_image"),
        "3.7.2 能力集应报不支持"
    );
}

/// Q-37：文档层字段级合并——custom 只写 `_special`，基座 `background_image` 保留。
#[test]
fn q37_background_image_merge_field_level() {
    let base = yaml(
        r#"
keyboard:
  key:
    corner_radius: 8
    background_image: "themes/a/key.9.png"
"#,
    );
    let custom = yaml(
        r#"
keyboard:
  key:
    background_image_special: "themes/a/key_fn.9.png"
"#,
    );
    let merged = merge::merge_document(&base, &custom);
    let key = merged["keyboard"]["key"].as_object().unwrap();
    assert_eq!(key["background_image"], json!("themes/a/key.9.png"));
    assert_eq!(
        key["background_image_special"],
        json!("themes/a/key_fn.9.png")
    );
    assert_eq!(key["corner_radius"], json!(8));
}

/// Q-35：`keys.<id>.icon` 解析 + style-only 覆盖保留基座手势。
#[test]
fn q35_key_icon_style_only() {
    let cfg = resolve(
        r#"
keyboard:
  qwerty:
    keys:
      z:
        icon: "themes/jelly/key_icons/sparkle.svg"
      space:
        icon: ""
"#,
        default_opts(),
    );
    let qwerty = cfg
        .keyboard
        .sections
        .iter()
        .find(|s| s.id == "qwerty")
        .unwrap();
    let z = qwerty.keys.get("z").unwrap();
    assert_eq!(
        z.icon.as_deref(),
        Some("themes/jelly/key_icons/sparkle.svg")
    );
    assert!(z.tap.is_some(), "style-only 应保留基座 tap");
    assert!(z.long_press.is_some(), "style-only 应保留基座长按气泡");
    let space = qwerty.keys.get("space").unwrap();
    assert_eq!(space.icon, None, "空串 → null");
    assert!(
        space.tap.is_some(),
        "空 icon 在文档层仍按 raw key 存在视为 style-only"
    );
}

/// Q-36：`style.inherit_default_color_schemes` 解析（未配置 = None）。
#[test]
fn q36_inherit_default_color_schemes() {
    let cfg = resolve(
        r#"
style:
  inherit_default_color_schemes: true
"#,
        default_opts(),
    );
    assert_eq!(cfg.style.inherit_default_color_schemes, Some(true));
    assert_eq!(
        resolve("", default_opts())
            .style
            .inherit_default_color_schemes,
        None
    );
}

/// Q-34：`candidate_bar_icons` 顶层段模型 + 3.7.2 门控。
#[test]
fn q34_candidate_bar_icons_model() {
    let cfg = resolve(
        r#"
candidate_bar_icons:
  logo: "themes/jelly/logo.svg"
  logo_dark: "  "
  logo_background: false
  toolbar_icon_tint: true
  toolbar_icons:
    emoji: "themes/jelly/icons/emoji.svg"
    symbol: "themes/jelly/icons/symbol.svg"
"#,
        default_opts(),
    );
    let icons = cfg
        .candidate_bar_icons
        .as_ref()
        .expect("candidate_bar_icons");
    assert_eq!(icons.logo.as_deref(), Some("themes/jelly/logo.svg"));
    assert_eq!(icons.logo_dark, None, "空串 → null");
    assert_eq!(icons.logo_background, Some(false));
    assert_eq!(icons.toolbar_icon_tint, Some(true));
    assert_eq!(icons.toolbar_icons.len(), 2);
    assert!(icons.toolbar_icons_dark.is_empty());
    assert!(resolve("", default_opts()).candidate_bar_icons.is_none());
    // 特性 candidate-bar.icons 引入于 3.7.3-dev → 3.7.2 报不支持
    assert!(
        cfg.unsupported_fields
            .iter()
            .any(|u| u.path.starts_with("/candidate_bar_icons")),
        "3.7.2 能力集应报不支持"
    );
}

/// Q-34：文档层字段级合并——标量 custom 覆盖、`toolbar_icons` 按 id 合并。
#[test]
fn q34_candidate_bar_icons_merge_by_id() {
    let base = json!({
        "candidate_bar_icons": {
            "logo": "themes/base/logo.svg",
            "toolbar_icons": { "emoji": "themes/base/emoji.svg", "symbol": "themes/base/symbol.svg" },
        },
    });
    let custom = json!({
        "candidate_bar_icons": {
            "logo": "themes/custom/logo.svg",
            "toolbar_icons": { "symbol": "themes/custom/symbol.svg", "voice": "themes/custom/voice.svg" },
        },
    });
    let merged = merge::merge_document(&base, &custom);
    let cbi = merged.get("candidate_bar_icons").unwrap();
    assert_eq!(cbi["logo"], json!("themes/custom/logo.svg"));
    let ti = cbi["toolbar_icons"].as_object().unwrap();
    assert_eq!(ti.len(), 3, "emoji 保留 / symbol 覆盖 / voice 新增");
    assert_eq!(ti["emoji"], json!("themes/base/emoji.svg"));
    assert_eq!(ti["symbol"], json!("themes/custom/symbol.svg"));
    assert_eq!(ti["voice"], json!("themes/custom/voice.svg"));
}
