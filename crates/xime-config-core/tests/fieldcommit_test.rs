//! 共享字段提交（`fieldcommit`）集成测试：桌面 formui 写回与 CLI `doc set --key`
//! 共用语义的外部形态——hex 落盘、数字/布尔收敛、平台标量↔数组、空值剪枝、
//! 平台数组对齐，以及 commit → 规范化 YAML → 重解析的落盘往返稳定性。

use serde_json::{json, Value};
use xime_config_core::fieldcommit::{self, FieldCtx};
use xime_config_core::model::{FieldDescriptor, FieldType};

/// 无 descriptor 的裸上下文（按路径叶名推断）。
fn ctx(pointer: &str) -> FieldCtx<'_> {
    FieldCtx {
        pointer,
        field_type: None,
        options: None,
    }
}

/// 测试便捷：只取落盘值（告警见 `dynamic_scheme_readonly_warning`）。
fn cv(old: Option<&Value>, new: Value, ctx: &FieldCtx<'_>) -> Option<Value> {
    fieldcommit::commit_value(old, new, ctx).value
}

/// 带 descriptor 的上下文（模拟 formui/CLI 的描述符查表）。
fn descriptor_ctx<'a>(pointer: &'a str, d: &'a FieldDescriptor) -> FieldCtx<'a> {
    FieldCtx::from_descriptor(pointer, Some(d))
}

/// 颜色 descriptor（`/color_schemes/{id}/primary_color` 同型）。
fn color_descriptor() -> FieldDescriptor {
    FieldDescriptor::new(
        "/color_schemes/{id}/primary_color",
        "主色",
        "color_scheme",
        FieldType::Color,
        "",
        "",
    )
}

// ── 颜色 hex 落盘 ──

#[test]
fn color_string_hex_to_int_with_alpha_padding() {
    let d = color_descriptor();
    // `0x` 前缀 6 位 → 0xFFRRGGBB 整数
    let v = cv(
        None,
        json!("0x8F73E2"),
        &descriptor_ctx("/color_schemes/a/primary_color", &d),
    );
    assert_eq!(v, Some(json!(0xFF8F_73E2u32)));
    // 裸 hex 同口径（与 color::parse_hex_string 一致）
    let v = cv(
        None,
        json!("8F73E2"),
        &descriptor_ctx("/color_schemes/a/primary_color", &d),
    );
    assert_eq!(v, Some(json!(0xFF8F_73E2u32)));
    // 8 位原样
    let v = cv(
        None,
        json!("0xFF8F73E2"),
        &descriptor_ctx("/color_schemes/a/primary_color", &d),
    );
    assert_eq!(v, Some(json!(0xFF8F_73E2u32)));
    // 24 位整数补 alpha
    let v = cv(
        None,
        json!(0x8F73E2u32),
        &descriptor_ctx("/color_schemes/a/primary_color", &d),
    );
    assert_eq!(v, Some(json!(0xFF8F_73E2u32)));
    // 已是 0xFFRRGGBB → 不变（幂等）
    let v = cv(
        Some(&json!(0xFF8F_73E2u32)),
        json!(0xFF8F_73E2u32),
        &descriptor_ctx("/color_schemes/a/primary_color", &d),
    );
    assert_eq!(v, Some(json!(0xFF8F_73E2u32)));
}

#[test]
fn color_non_hex_strings_preserved() {
    let d = color_descriptor();
    // 主题记号 → 字符串保留
    assert_eq!(
        cv(
            None,
            json!("primary"),
            &descriptor_ctx("/color_schemes/a/primary_color", &d)
        ),
        Some(json!("primary"))
    );
    // 叶名含 color 但无 descriptor（CLI 推断）同样处理
    assert_eq!(
        cv(
            None,
            json!("0x60FFFFFF"),
            &ctx("/color_schemes/a/key_color")
        ),
        Some(json!(0x60FF_FFFFu32))
    );
    assert_eq!(
        cv(None, json!("accent"), &ctx("/color_schemes/a/key_color")),
        Some(json!("accent"))
    );
    // 非颜色键不转换
    assert_eq!(
        cv(None, json!("0x8F73E2"), &ctx("/metadata/note")),
        Some(json!("0x8F73E2"))
    );
    // 颜色叶名但布尔值（dynamic_color）原样
    assert_eq!(
        cv(None, json!(true), &ctx("/color_schemes/a/dynamic_color")),
        Some(json!(true))
    );
}

#[test]
fn color_yaml_disk_roundtrip_stable() {
    // commit → value_to_yaml → 重解析 → 再 commit：幂等（落盘 0x 十六进制形态）
    let committed = cv(
        None,
        json!("0x8F73E2"),
        &ctx("/color_schemes/a/primary_color"),
    )
    .unwrap();
    let yaml = xime_config_core::parser::value_to_yaml(&json!({
        "color_schemes": { "a": { "primary_color": committed } }
    }))
    .unwrap();
    assert!(yaml.contains("0xFF8F73E2"), "{yaml}");
    let reparsed = xime_config_core::parser::yaml_to_value(&yaml).unwrap();
    let again = cv(
        Some(&reparsed["color_schemes"]["a"]["primary_color"]),
        reparsed["color_schemes"]["a"]["primary_color"].clone(),
        &ctx("/color_schemes/a/primary_color"),
    );
    assert_eq!(again, Some(json!(0xFF8F_73E2u32)));
}

// ── 数字/布尔收敛 ──

#[test]
fn number_text_converges_to_scalar() {
    let d = FieldDescriptor::new(
        "/style/font_size",
        "字号",
        "style",
        FieldType::Number,
        "",
        "14",
    );
    let c = descriptor_ctx("/style/font_size", &d);
    assert_eq!(cv(None, json!("15"), &c), Some(json!(15)));
    assert_eq!(cv(None, json!(" 1.5 "), &c), Some(json!(1.5)));
    // 非数字文本原样
    assert_eq!(cv(None, json!("auto"), &c), Some(json!("auto")));
    // 当前值数字 + 数字文本 → 数字（形态保持，无 descriptor 亦然）
    assert_eq!(
        cv(Some(&json!(3)), json!("7"), &ctx("/style/dark_mode")),
        Some(json!(7))
    );
    // Select 选项全数字 → 数字落盘（style.dark_mode 0/1/2）
    let dark = FieldDescriptor::new(
        "/style/dark_mode",
        "显示模式",
        "style",
        FieldType::Select,
        "",
        "0",
    )
    .with_options(vec!["0".into(), "1".into(), "2".into()]);
    assert_eq!(
        cv(None, json!("2"), &descriptor_ctx("/style/dark_mode", &dark)),
        Some(json!(2))
    );
}

#[test]
fn bool_text_converges_to_scalar() {
    let d = FieldDescriptor::new(
        "/keyboard/qwerty/show_candidate_on_click",
        "开关",
        "keyboard_key",
        FieldType::Boolean,
        "",
        "true",
    );
    let c = descriptor_ctx("/keyboard/qwerty/show_candidate_on_click", &d);
    for t in ["true", "TRUE", "1", "yes", "是"] {
        assert_eq!(cv(None, json!(t), &c), Some(json!(true)), "{t}");
    }
    for t in ["false", "0", "no", "否", "随便"] {
        assert_eq!(cv(None, json!(t), &c), Some(json!(false)), "{t}");
    }
    // 已是布尔 → 原样
    assert_eq!(cv(Some(&json!(true)), json!(true), &c), Some(json!(true)));
}

// ── 平台标量 ↔ 数组 ──

#[test]
fn platform_scalar_and_array_forms() {
    let p = "/metadata/platform";
    // 标量保留
    assert_eq!(cv(None, json!("android"), &ctx(p)), Some(json!("android")));
    // 单元素数组 → 标量（Xime 原生形态）
    assert_eq!(
        cv(None, json!(["harmonyos"]), &ctx(p)),
        Some(json!("harmonyos"))
    );
    // 多元素 → 数组（去重保序 = 对齐）
    assert_eq!(
        cv(None, json!(["harmonyos", "android", "harmonyos"]), &ctx(p)),
        Some(json!(["harmonyos", "android"]))
    );
    // 标量 → 数组（多选扩展）
    assert_eq!(
        cv(
            Some(&json!("android")),
            json!(["android", "harmonyos"]),
            &ctx(p)
        ),
        Some(json!(["android", "harmonyos"]))
    );
    // 数组 → 标量（取消多选）
    assert_eq!(
        cv(
            Some(&json!(["android", "harmonyos"])),
            json!("android"),
            &ctx(p)
        ),
        Some(json!("android"))
    );
}

#[test]
fn platform_alignment_and_pruning() {
    let p = "/metadata/platform";
    // 全清 → 剪枝（删键回退默认）
    assert_eq!(cv(Some(&json!("android")), json!([]), &ctx(p)), None);
    // 空白成员剔除后单元素 → 标量
    assert_eq!(
        cv(None, json!([" android ", ""]), &ctx(p)),
        Some(json!("android"))
    );
    // 空白标量 → 剪枝
    assert_eq!(cv(None, json!("   "), &ctx(p)), None);
}

// ── 空值剪枝 ──

#[test]
fn empty_value_pruning() {
    for empty in [json!(null), json!(""), json!("  "), json!([])] {
        assert_eq!(
            cv(Some(&json!("x")), empty.clone(), &ctx("/a/b")),
            None,
            "{empty}"
        );
    }
    // 非空保留（0/false 不是空值）
    assert_eq!(cv(None, json!(0), &ctx("/a/b")), Some(json!(0)));
    assert_eq!(cv(None, json!(false), &ctx("/a/b")), Some(json!(false)));
    // 剪枝后落盘 YAML 无该键
    let mut doc = json!({"metadata": {"app_name": "X", "note": ""}});
    // 模拟 CLI set 剪枝路径：commit → None → 删键
    if cv(
        Some(&doc["metadata"]["note"]),
        json!(""),
        &ctx("/metadata/note"),
    )
    .is_none()
    {
        doc["metadata"].as_object_mut().unwrap().remove("note");
    }
    let yaml = xime_config_core::parser::value_to_yaml(&doc).unwrap();
    assert!(!yaml.contains("note"), "{yaml}");
}

// ── 值参数解析 ──

#[test]
fn parse_value_kinds() {
    // auto：JSON 优先
    assert_eq!(
        fieldcommit::parse_commit_value("{\"a\": 1}", "auto").unwrap(),
        json!({"a": 1})
    );
    // auto：YAML 回退（标量/列表/映射/流式）
    assert_eq!(
        fieldcommit::parse_commit_value("0x8F73E2", "auto").unwrap(),
        json!(0x8F73E2u32)
    );
    assert_eq!(
        fieldcommit::parse_commit_value("[android, harmonyos]", "auto").unwrap(),
        json!(["android", "harmonyos"])
    );
    assert_eq!(
        fieldcommit::parse_commit_value("{action: mode_change}", "auto").unwrap(),
        json!({"action": "mode_change"})
    );
    // strict_booleans：y/n 保持字符串
    assert_eq!(
        fieldcommit::parse_commit_value("y", "auto").unwrap(),
        json!("y")
    );
    assert_eq!(
        fieldcommit::parse_commit_value("true", "auto").unwrap(),
        json!(true)
    );
    // 显式 kind
    assert_eq!(
        fieldcommit::parse_commit_value("a: 1", "yaml").unwrap(),
        json!({"a": 1})
    );
    assert_eq!(
        fieldcommit::parse_commit_value("[1, 2]", "yaml").unwrap(),
        json!([1, 2])
    );
    assert!(fieldcommit::parse_commit_value("[1,", "json").is_err());
    // 空白 → Null（剪枝语义）
    assert_eq!(
        fieldcommit::parse_commit_value("   ", "auto").unwrap(),
        json!(null)
    );
    // 非法 → Err
    assert!(fieldcommit::parse_commit_value("a: [1", "yaml").is_err());
}

// ── dry-run diff ──

#[test]
fn diff_report_added_removed_changed() {
    let before: Value = json!({
        "metadata": {"app_name": "X"},
        "style": {"dark_mode": 0, "font_size": 14},
    });
    let after: Value = json!({
        "metadata": {"app_name": "Y"},
        "style": {"font_size": 15, "corner_radius": 8},
    });
    let r = fieldcommit::diff_report(&before, &after);
    assert_eq!(r.added, 1); // style/corner_radius
    assert_eq!(r.removed, 1); // style/dark_mode
    assert_eq!(r.changed, 2); // app_name、font_size
    assert_eq!(r.changes.len(), 4);
    // path 为 JSON Pointer，按路径排序
    let paths: Vec<&str> = r.changes.iter().map(|c| c.path.as_str()).collect();
    let mut sorted = paths.clone();
    sorted.sort();
    assert_eq!(paths, sorted);
    assert!(paths.contains(&"/metadata/app_name"));
    // before/after 片段：缺失为 null
    let c = r
        .changes
        .iter()
        .find(|c| c.path == "/style/dark_mode")
        .unwrap();
    assert!(c.before.is_some());
    assert_eq!(c.after, None);
    let c = r
        .changes
        .iter()
        .find(|c| c.path == "/style/corner_radius")
        .unwrap();
    assert_eq!(c.before, None);
    assert!(c.after.is_some());
    // JSON 形态（§3.4 冻结字段）
    let j = r.to_json();
    assert_eq!(j["added"], 1);
    assert_eq!(j["removed"], 1);
    assert_eq!(j["changed"], 2);
    assert!(j["changes"].is_array());
    // text 为 unified diff（上下文 3 行，@@ 头）
    assert!(r.text.contains("@@ -"));
    assert!(r.text.starts_with("--- before\n+++ after\n"));
}

#[test]
fn diff_report_identical_is_empty() {
    let v: Value = json!({"metadata": {"app_name": "X"}});
    let r = fieldcommit::diff_report(&v, &v);
    assert!(r.changes.is_empty());
    assert_eq!(r.text, "");
}

#[test]
fn unified_diff_marks_context_and_changes() {
    // 10 行、变更居中：hunk 只带变更位 ±3 行上下文
    let before = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\n";
    let after = "a\nb\nc\nd\ne\nF\ng\nh\ni\nj\n";
    let text = fieldcommit::unified_diff(before, after);
    assert!(text.contains("-f\n"), "{text}");
    assert!(text.contains("+F\n"), "{text}");
    // 上下文 3 行：c/d/e/g/h/i 保留；a/b 与 j 在上下文窗外
    assert!(text.contains(" c\n"), "{text}");
    assert!(text.contains(" e\n"), "{text}");
    assert!(!text.contains(" a\n"), "{text}");
    assert!(!text.contains(" j\n"), "{text}");
    // 相同 → 空
    assert_eq!(fieldcommit::unified_diff(before, before), "");
}
// ── dynamic 方案只读保护 ──

#[test]
fn dynamic_scheme_readonly_warning_shared() {
    // 子路径写入 → 值照常提交 + 告警（桌面 formui 与 doc set 同一判定）
    let out = fieldcommit::commit_value(
        None,
        json!("0x123456"),
        &ctx("/color_schemes/dynamic/primary_color"),
    );
    assert_eq!(out.value, Some(json!(0xFF12_3456u32)));
    assert_eq!(out.warnings.len(), 1);
    // 方案根整体写入同样告警
    let out = fieldcommit::commit_value(
        None,
        json!({"primary_color": 1}),
        &ctx("/color_schemes/dynamic"),
    );
    assert!(out.value.is_some());
    assert_eq!(out.warnings.len(), 1);
    // 普通方案无告警
    let out = fieldcommit::commit_value(
        None,
        json!("0x123456"),
        &ctx("/color_schemes/snow/primary_color"),
    );
    assert!(out.value.is_some());
    assert!(out.warnings.is_empty());
    // 剪枝路径也带告警
    let out = fieldcommit::commit_value(
        None,
        json!(""),
        &ctx("/color_schemes/dynamic/primary_color"),
    );
    assert_eq!(out.value, None);
    assert_eq!(out.warnings.len(), 1);
}
