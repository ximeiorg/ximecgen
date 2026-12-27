//! 远端索引解析测试（计划 §3.3.1；index.ximei.me/layouts 兼容）。
//!
//! 用 CLI 测试 fixture 里的真实索引样本（2026-12-22 抓取，21 条）。

use xime_layouts::parse_remote_index_yaml;

fn sample() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/cli/tests/fixtures/remote-index-sample.yaml");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("读索引样本失败: {}\npath={}", e, path.display()))
}

#[test]
fn parse_index_root() {
    let index = parse_remote_index_yaml(&sample()).unwrap();
    assert_eq!(index.index_version, 1);
    assert_eq!(index.updated_at, "2026-12-22");
    assert_eq!(index.layouts.len(), 21, "{} 条", index.layouts.len());
}

#[test]
fn entries_shape() {
    let index = parse_remote_index_yaml(&sample()).unwrap();
    let adcd = index.layouts.iter().find(|l| l.id == "adcd").expect("adcd");
    assert_eq!(adcd.name, "字母顺序布局");
    assert_eq!(adcd.author, "kingzcheung");
    assert_eq!(adcd.app_version.as_deref(), Some(">=3.4.0"));
    assert!(adcd.tags.contains(&"布局".to_string()));
    let current = adcd.current().expect("版本条目");
    assert_eq!(current.version, "1.0.0");
    let dl = current.downloads.first().expect("下载项");
    assert!(dl.url.ends_with(".zip"));
    // sha256 hex + sizeBytes
    assert!(dl.sha256.as_deref().is_some_and(|s| s.len() == 64));
    assert!(dl.size_bytes.is_some());
}

#[test]
fn current_matches_declared() {
    let index = parse_remote_index_yaml(&sample()).unwrap();
    for layout in &index.layouts {
        if let Some(declared) = &layout.current_version {
            let current = layout.current().expect("currentVersion 应命中");
            assert_eq!(current.version, *declared, "{}", layout.id);
        }
    }
}

#[test]
fn tolerant_missing_optional() {
    // 最小条目：只有 id + versions 必填
    let text = "\
index_version: 1
layouts:
  - id: bare
    versions:
      - version: 0.1.0
";
    let index = parse_remote_index_yaml(text).unwrap();
    let l = &index.layouts[0];
    assert_eq!(l.id, "bare");
    assert!(l.name.is_empty());
    assert!(l.app_version.is_none());
    // currentVersion 未声明 → 回退首个版本条目
    assert_eq!(l.current().expect("回退首条").version, "0.1.0");
    assert_eq!(l.versions[0].downloads.len(), 0);
}
