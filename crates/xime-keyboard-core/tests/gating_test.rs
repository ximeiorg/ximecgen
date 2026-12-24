//! 版本能力门控测试（TODO 2.5；`docs/version-model.md`）。
//!
//! 覆盖：目标版本不支持 t9/stroke/handwriting → 回退 qwerty 段；
//! 最新版本不门控；空能力快照（目录无条目）不门控按最新能力工作。

use serde_json::{Map, Value};
use xime_config_core::{bases, parser, resolved};
use xime_keyboard_core::layout::build_scene;
use xime_keyboard_core::{CandidateBar, DarkMode, PreviewContext};
use xime_versions::Catalog;

fn resolved(target: &str) -> resolved::ResolvedConfig {
    let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).expect("基座解析");
    let catalog = Catalog::builtin();
    resolved::resolve(
        &base,
        &Value::Object(Map::new()),
        &catalog,
        &resolved::ResolveOptions {
            target_version: Some(target.into()),
            is_tablet: false,
        },
    )
}

fn ctx(section: &str) -> PreviewContext {
    PreviewContext {
        section: section.into(),
        dark: DarkMode::Light,
        candidate_bar: Some(CandidateBar {
            items: vec!["啊".to_string()],
            selected: Some(0),
        }),
        ..Default::default()
    }
}

fn key_ids(scene: &xime_keyboard_core::KeyboardScene) -> Vec<String> {
    scene.keys.iter().map(|k| k.key_id.clone()).collect()
}

/// 能力快照本身：2.5.0 无 t9/stroke/handwriting，3.7.2 全有。
#[test]
fn capability_snapshot_by_version() {
    let old = resolved("2.5.0");
    assert!(!old.supports("t9.config"));
    assert!(!old.supports("stroke.config"));
    assert!(!old.supports("handwriting.config"));
    assert!(old.supports("config.base-schema"), "基座 schema 2.4 即有");
    assert!(!old.supports("layout.rows"), "行布局 2.5.2 才有");

    let new = resolved("3.7.2");
    assert!(new.supports("t9.config"));
    assert!(new.supports("stroke.config"));
    assert!(new.supports("handwriting.config"));

    // 未知版本近似到最近条目，不 panic
    let unknown = resolved("9.9.9");
    assert!(unknown.supports("t9.config"));
}

/// 2.5.0 + t9 段 → 回退 qwerty 行布局（键面为字母键）。
#[test]
fn t9_gate_falls_back_to_qwerty() {
    let cfg = resolved("2.5.0");
    let scene = build_scene(&cfg, &ctx("t9"));
    let ids = key_ids(&scene);
    assert!(
        ids.contains(&"q".to_string()),
        "回退后应为 qwerty 键: {ids:?}"
    );
    assert!(!ids.contains(&"5".to_string()), "不应是 T9 数字键: {ids:?}");
    assert_eq!(ids.len(), 33);
}

/// 3.7.2 + t9 段 → 正常 T9 三列布局（数字键 + 功能键）。
#[test]
fn t9_supported_at_latest() {
    let cfg = resolved("3.7.2");
    let scene = build_scene(&cfg, &ctx("t9"));
    let ids = key_ids(&scene);
    assert!(ids.contains(&"5".to_string()), "T9 数字键: {ids:?}");
    assert!(ids.contains(&"space".to_string()));
    assert!(ids.contains(&"candidates".to_string()));
}

/// stroke 同理：旧版本回退 qwerty。
#[test]
fn stroke_gate_falls_back_to_qwerty() {
    let old = resolved("2.5.0");
    let scene = build_scene(&old, &ctx("stroke"));
    assert!(key_ids(&scene).contains(&"q".to_string()));

    let new = resolved("3.7.2");
    let scene = build_scene(&new, &ctx("stroke"));
    assert!(
        !key_ids(&scene).contains(&"q".to_string()),
        "笔画段非 qwerty"
    );
}

/// 空能力快照 = 目录无条目 → 不门控，按最新能力工作。
#[test]
fn empty_snapshot_disables_gating() {
    let mut cfg = resolved("2.5.0");
    assert!(!cfg.supported_features.contains(&"t9.config".into()));
    cfg.supported_features.clear(); // 模拟目录无条目
    let scene = build_scene(&cfg, &ctx("t9"));
    assert!(
        key_ids(&scene).contains(&"5".to_string()),
        "空快照应不门控，直接构建 T9"
    );
}
