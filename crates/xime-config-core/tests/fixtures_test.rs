//! fixtures 解析往返回归（TODO 1.4）：config_examples + 全部基座快照。
//!
//! 规则：`yaml → Value → YAML → Value` 语义相等；全量解析无错误；
//! 校验器对基座与示例无 error 级输出（warning 允许）。

use std::path::{Path, PathBuf};

use xime_config_core::{parser, validator};

fn repo_root() -> PathBuf {
    // CARGO_MANIFEST_DIR = crates/xime-config-core
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn config_examples() -> Vec<PathBuf> {
    let dir = repo_root().join("fixtures/xime/config_examples");
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("config_examples 目录存在")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .map(|d| d.join("xime.custom.yaml"))
        .filter(|p| p.is_file())
        .collect();
    out.sort();
    out
}

fn base_snapshots() -> Vec<PathBuf> {
    let dir = repo_root().join("fixtures/xime/base");
    let mut out = vec![dir.join("xime.yaml")];
    for entry in std::fs::read_dir(&dir).expect("base 目录存在") {
        let p = entry.unwrap().path();
        if p.is_dir() {
            out.push(p.join("xime.yaml"));
        }
    }
    out.sort();
    out
}

fn all_yaml_files() -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for p in config_examples() {
        let label = p
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "example".into());
        out.push((label, p));
    }
    for p in base_snapshots() {
        let label = p
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "base".into());
        out.push((format!("base/{label}"), p));
    }
    out
}

/// 往返回归：解析 → 序列化 → 再解析，语义相等。
#[test]
fn fixtures_roundtrip_semantic_equal() {
    let files = all_yaml_files();
    assert!(
        files.len() >= 20,
        "应覆盖 config_examples + 基座（{}）",
        files.len()
    );
    for (label, path) in &files {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{label}: {e}"));
        let first =
            parser::yaml_to_value(&text).unwrap_or_else(|e| panic!("{label} 首次解析失败: {e}"));
        let yaml =
            parser::value_to_yaml(&first).unwrap_or_else(|e| panic!("{label} 序列化失败: {e}"));
        let second =
            parser::yaml_to_value(&yaml).unwrap_or_else(|e| panic!("{label} 二次解析失败: {e}"));
        assert_eq!(first, second, "{label} 往返语义不一致");
    }
}

/// 全量解析 + 校验：无 error 级输出（warning 允许）。
#[test]
fn fixtures_validate_no_errors() {
    for (label, path) in all_yaml_files() {
        let text = std::fs::read_to_string(&path).unwrap();
        let value =
            parser::yaml_to_value(&text).unwrap_or_else(|e| panic!("{label} 解析失败: {e}"));
        let result = validator::validate(&value);
        assert!(
            result.valid,
            "{label} 校验失败: {:?}",
            result
                .errors
                .iter()
                .map(|e| format!("{} {}", e.path, e.message))
                .collect::<Vec<_>>()
        );
    }
}

/// config_examples 数量下限（防目录被清空）。
#[test]
fn fixtures_inventory() {
    let examples = config_examples();
    assert!(
        examples.len() >= 14,
        "config_examples 应 ≥14（{}）",
        examples.len()
    );
    let bases = base_snapshots();
    assert!(bases.len() >= 8, "基座快照应 ≥8（{}）", bases.len());
}
