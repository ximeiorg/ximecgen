//! 版本能力门控矩阵测试（TODO 1.4）：多版本切换、未知版本近似、路径门控。

use xime_versions::{Catalog, SchemaGeneration};

fn catalog() -> Catalog {
    Catalog::builtin()
}

/// 特性按 introduced_in 门控（3.4 / 3.5 / 3.7.2 / 快照）。
#[test]
fn capability_gating_by_version() {
    let catalog = catalog();
    let v340 = catalog.capabilities("3.4.0");
    assert!(!v340
        .supported_features
        .contains(&"key.appearance-override".to_string()));
    assert!(!v340.supported_features.contains(&"key.sound".to_string()));

    let v350 = catalog.capabilities("3.5.0");
    assert!(v350
        .supported_features
        .contains(&"key.appearance-override".to_string()));
    assert!(!v350.supported_features.contains(&"key.sound".to_string()));

    let v372 = catalog.capabilities("3.7.2");
    assert!(v372
        .supported_features
        .contains(&"key.appearance-override".to_string()));
    assert!(!v372.supported_features.contains(&"key.sound".to_string()));

    let snap = catalog.capabilities("3.7.3-dev.eca73d57");
    assert!(snap.supported_features.contains(&"key.sound".to_string()));
}

/// 路径门控：supported_paths 随版本增长。
#[test]
fn path_gating_grows() {
    let catalog = catalog();
    let v350 = catalog.capabilities("3.5.0");
    let v340 = catalog.capabilities("3.4.0");
    assert!(v350.supported_paths.iter().any(|p| p.contains("keys/*")));
    assert!(!v340.supported_paths.iter().any(|p| p.contains("sound")));
}

/// 非 tag 发布 3.6.1：目录条目精确命中（无快照），基座近似 3.6.0。
#[test]
fn approximated_version() {
    let catalog = catalog();
    let resolve = catalog.resolve("3.6.1");
    assert_eq!(resolve.requested, "3.6.1");
    // 3.6.1 是目录条目（非 tag 发布）→ 精确命中
    assert_eq!(resolve.entry.map(|e| e.version), Some("3.6.1".into()));

    // 基座近似：无快照 → 向下回退 3.6.0
    let base = catalog.resolve_base("3.6.1", None).unwrap().unwrap();
    assert_eq!(base.snapshot_version, "3.6.0");

    // 未收录版本 → 条目近似
    let resolve2 = catalog.resolve("3.6.5");
    assert_eq!(resolve2.entry.map(|e| e.version), Some("3.6.1".into()));
    assert_eq!(resolve2.approximated_from.as_deref(), Some("3.6.1"));
}

/// 未知大版本：近似到最高收录版本 + beyond_catalog 提示。
#[test]
fn unknown_future_version() {
    let catalog = catalog();
    let resolve = catalog.resolve("9.9.9");
    // 无精确条目 → 近似（最高不高于 9.9.9 的条目 = latest 快照）
    assert_eq!(
        resolve.entry.map(|e| e.version).unwrap_or_default(),
        "3.7.3-dev.eca73d57"
    );
    let caps = catalog.capabilities("9.9.9");
    assert!(caps.beyond_catalog);
}

/// 版本目录低于最旧快照：resolve_base 返回 None（仅语法解析）。
#[test]
fn base_below_oldest_snapshot() {
    let catalog = catalog();
    let base = catalog.resolve_base("2.4.0", None).unwrap();
    assert!(base.is_none());
    let base = catalog.resolve_base("3.0.0", None).unwrap();
    assert_eq!(base.unwrap().snapshot_version, "3.0.0");
}

/// schema 代际分界：v2（<3.0.0）/ v3（>=3.0.0）。
#[test]
fn schema_generation_boundary() {
    let catalog = catalog();
    for version in ["2.4.0", "2.8.6"] {
        let resolve = catalog.resolve(version);
        let entry = resolve.entry.unwrap();
        assert_eq!(entry.schema_generation, SchemaGeneration::V2, "{version}");
    }
    for version in ["3.0.0", "3.7.2", "3.7.3-dev.eca73d57"] {
        let resolve = catalog.resolve(version);
        let entry = resolve.entry.unwrap();
        assert_eq!(entry.schema_generation, SchemaGeneration::V3, "{version}");
    }
}

/// features_for_path 精确/子树模式。
#[test]
fn features_for_path_patterns() {
    let catalog = catalog();
    // 精确字段
    let feats = catalog.features_for_path("/keyboard/qwerty/keys/q/sound");
    assert!(feats.iter().any(|f| f.id == "key.sound"));
    // 子树模式（键级外观）
    let feats = catalog.features_for_path("/keyboard/t9/keys/candidates/background");
    assert!(feats.iter().any(|f| f.id == "key.appearance-override"));
    // 结构路径（/keyboard）→ ALWAYS 豁免
    let feats = catalog.features_for_path("/keyboard");
    assert!(feats.is_empty());
}

/// 基座覆盖检查：所有基座键路径至少映射一个特性或 ALWAYS。
#[test]
fn base_coverage_complete() {
    let catalog = catalog();
    let value = xime_config_core::parser::yaml_to_value(bases_yaml()).unwrap();
    let report = catalog.check_base_coverage(&value);
    assert_eq!(
        report.unmapped.len(),
        0,
        "未映射路径: {:?}",
        report.unmapped
    );
    assert!(report.total > 100);
}

fn bases_yaml() -> &'static str {
    xime_config_core::bases::BUILTIN_BASE_YAML
}
