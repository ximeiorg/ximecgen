//! Resolved JSON 黄金测试（TODO 1.4）：基座解析 + 示例合并的 Resolved 输出快照。
//!
//! 变更黄金：`XIMECGEN_BLESS=1 cargo test -p xime-config-core --test resolved_golden_test`。

use std::path::PathBuf;

use serde_json::Value;
use xime_config_core::resolved::ResolveOptions;
use xime_config_core::{bases, parser, resolved};
use xime_versions::Catalog;

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn assert_golden(name: &str, config: &resolved::ResolvedConfig) {
    let json = serde_json::to_string_pretty(config).unwrap_or_else(|e| panic!("序列化失败: {e}"));
    let path = golden_dir().join(format!("{name}.json"));
    if std::env::var("XIMECGEN_BLESS").is_ok() || !path.exists() {
        std::fs::create_dir_all(golden_dir()).expect("golden 目录");
        std::fs::write(&path, &json).expect("写黄金文件");
    }
    let expected =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(
        expected,
        json,
        "{} 与黄金不一致（XIMECGEN_BLESS=1 重新生成）",
        path.display()
    );
}

fn catalog() -> Catalog {
    Catalog::builtin()
}

fn base_value() -> Value {
    parser::yaml_to_value(bases::BUILTIN_BASE_YAML).expect("基座解析")
}

/// 基座 + 空 custom：全量 Resolved 快照。
#[test]
fn resolved_base_golden() {
    let cfg = resolved::resolve(
        &base_value(),
        &Value::Object(serde_json::Map::new()),
        &catalog(),
        &ResolveOptions {
            target_version: Some("3.7.2".into()),
            ..Default::default()
        },
    )
    .with_base_info(
        Some("3.7.2".into()),
        Some(bases::BUILTIN_BASE_SHA256.into()),
    );
    assert_golden("resolved_base", &cfg);
}

/// glass 示例合并：基座 + fixtures 示例。
#[test]
fn resolved_example_golden() {
    let text = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("fixtures/xime/config_examples/glass/xime.custom.yaml"),
    )
    .expect("glass 示例存在");
    let custom = parser::yaml_to_value(&text).expect("示例解析");
    let cfg = resolved::resolve(
        &base_value(),
        &custom,
        &catalog(),
        &ResolveOptions {
            target_version: Some("3.7.2".into()),
            ..Default::default()
        },
    );
    assert_golden("resolved_example_glass", &cfg);
}
