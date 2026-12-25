//! 内嵌版本目录的落库校验（阶段 1.2）：
//! 引用完整性、latest、版本/基座解析、sha256 校验、基座字段覆盖、模板约束、能力门控。

use std::path::Path;
use xime_versions::Catalog;

fn catalog() -> Catalog {
    Catalog::builtin()
}

fn bases_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/xime/base")
        .leak()
}

#[test]
fn builtin_catalog_integrity() {
    let c = catalog();
    assert!(c.versions.len() >= 27, "版本条目应至少 27 个");
    assert!(c.features.len() >= 42, "特性条目应至少 42 个");
    let issues = c.check_integrity();
    assert!(issues.is_empty(), "引用完整性问题:\n{}", issues.join("\n"));
}

#[test]
fn latest_is_snapshot() {
    let c = catalog();
    let latest = c.latest_version().unwrap();
    assert_eq!(latest.version, "3.7.3-dev.eca73d57");
    assert!(latest.latest);
    assert_eq!(latest.channel, xime_versions::Channel::UnreleasedSnapshot);
}

#[test]
fn resolve_variants() {
    let c = catalog();
    // 精确稳定 tag
    let r = c.resolve("v3.7.2");
    assert!(r.approximated_from.is_none());
    assert_eq!(r.entry.as_ref().unwrap().version, "3.7.2");
    // 非 tag 发布 3.6.1 有精确条目
    let r = c.resolve("3.6.1");
    assert!(r.approximated_from.is_none());
    assert_eq!(r.entry.as_ref().unwrap().tag, None);
    // 未知中间版本 → 3.6.1 近似
    let r = c.resolve("3.6.5");
    assert_eq!(r.approximated_from.as_deref(), Some("3.6.1"));
    // 快照伪版本主体
    let r = c.resolve("3.7.3");
    assert_eq!(r.entry.as_ref().unwrap().version, "3.7.3-dev.eca73d57");
    // 未来版本 → 最新快照
    let r = c.resolve("4.0.0");
    assert_eq!(r.entry.as_ref().unwrap().version, "3.7.3-dev.eca73d57");
}

#[test]
fn base_snapshot_resolution_and_sha256() {
    let c = catalog();
    let root = bases_root();
    // 精确快照
    let b = c.resolve_base("3.7.2", Some(root)).unwrap().unwrap();
    assert_eq!(b.snapshot_version, "3.7.2");
    assert!(b.sha256_verified, "3.7.2 快照 sha256 应一致");
    assert!(b.text.is_some());
    // 非 tag 3.6.1 → 基座近似 3.6.0
    let b = c.resolve_base("3.6.1", Some(root)).unwrap().unwrap();
    assert_eq!(b.snapshot_version, "3.6.0");
    assert!(b.sha256_verified);
    // 3.5.2 → 3.5.0 快照
    let b = c.resolve_base("3.5.2", Some(root)).unwrap().unwrap();
    assert_eq!(b.snapshot_version, "3.5.0");
    // 3.3.0 → 3.2.0 快照（3.3.0 无快照文件）
    let b = c.resolve_base("3.3.0", Some(root)).unwrap().unwrap();
    assert_eq!(b.snapshot_version, "3.2.0");
    // 低于最旧快照版本（3.0.0）→ 无基座
    let b = c.resolve_base("2.9.0", Some(root)).unwrap();
    assert!(b.is_none());
    // 快照默认（latest）
    let b = c
        .resolve_base("3.7.3-dev.eca73d57", Some(root))
        .unwrap()
        .unwrap();
    assert_eq!(b.snapshot_version, "3.7.3");
    assert!(b.sha256_verified);
}

#[test]
fn every_snapshot_verifies_against_manifest() {
    let c = catalog();
    let root = bases_root();
    for v in c.versions.iter().filter(|v| v.base_snapshot.is_some()) {
        let b = c
            .resolve_base(&v.version, Some(root))
            .unwrap()
            .unwrap_or_else(|| panic!("{} 应有基座", v.version));
        assert!(
            b.sha256_verified,
            "{} 快照 sha256 与目录记录不一致",
            v.version
        );
    }
}

#[test]
fn base_field_coverage() {
    let c = catalog();
    let root = bases_root();
    let mut failures = Vec::new();
    for entry in [
        ("3.0.0", "3.0.0/xime.yaml"),
        ("3.2.0", "3.2.0/xime.yaml"),
        ("3.5.0", "3.5.0/xime.yaml"),
        ("3.6.0", "3.6.0/xime.yaml"),
        ("3.7.2", "3.7.2/xime.yaml"),
        ("3.7.3-dev", "xime.yaml"),
    ] {
        let text = std::fs::read_to_string(root.join(entry.1)).unwrap();
        let value: serde_json::Value = xime_config_core::parser::yaml_to_value(&text).unwrap();
        let report = c.check_base_coverage(&value);
        if !report.unmapped.is_empty() {
            failures.push(format!(
                "{}: {}/{} 未映射\n  {}",
                entry.0,
                report.unmapped.len(),
                report.total,
                report.unmapped.join("\n  ")
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn template_version_constraints() {
    use xime_versions::check_version_constraint;
    // liquidglass 模板 >=3.6.1
    assert!(check_version_constraint(">=3.6.1", "3.6.1"));
    assert!(check_version_constraint(">=3.6.1", "3.7.2"));
    assert!(!check_version_constraint(">=3.6.1", "3.6.0"));
    // 无约束模板恒兼容
    assert!(check_version_constraint("", "2.4.0"));
    // flypy >=2.4.2
    assert!(check_version_constraint(">=2.4.2", "2.5.0"));
    assert!(!check_version_constraint(">=2.4.2", "2.4.0"));
}

#[test]
fn capability_gating_sound() {
    let c = catalog();
    let cap_372 = c.capabilities("3.7.2");
    assert!(!cap_372
        .supported_features
        .contains(&"key.sound".to_string()));
    let cap_snap = c.capabilities("3.7.3-dev.eca73d57");
    assert!(cap_snap
        .supported_features
        .contains(&"key.sound".to_string()));
    // 3.5.0：有按键外观，无文字色/玻璃/音效
    let cap_350 = c.capabilities("3.5.0");
    assert!(cap_350
        .supported_features
        .contains(&"key.appearance-override".to_string()));
    assert!(!cap_350
        .supported_features
        .contains(&"key.text-color-override".to_string()));
    assert!(!cap_350
        .supported_features
        .contains(&"glass.key-alpha-rim".to_string()));
}

#[test]
fn features_for_path() {
    let c = catalog();
    let feats = c.features_for_path("/keyboard/qwerty/keys/q/corner_radius");
    let ids: Vec<&str> = feats.iter().map(|f| f.id.as_str()).collect();
    assert!(ids.contains(&"key.appearance-override"));
    let feats = c.features_for_path("/color_schemes/lavender_purple/keyboard_background");
    let ids: Vec<&str> = feats.iter().map(|f| f.id.as_str()).collect();
    assert!(ids.contains(&"theme.background-types"));
}

#[test]
fn latest_target_resolves_to_latest_version() {
    let c = xime_versions::Catalog::builtin();
    let latest = c.latest_version().expect("latest").version.clone();
    let norm = xime_versions::normalize_version(&latest);
    let r = c.resolve("latest");
    assert_eq!(
        r.entry.as_ref().map(|e| e.version.as_str()),
        Some(latest.as_str())
    );
    assert_eq!(r.requested, norm);
    let cap = c.capabilities("latest");
    assert_eq!(cap.version, norm);
    assert!(!cap.supported_features.is_empty());
    assert!(!cap.beyond_catalog);
}
