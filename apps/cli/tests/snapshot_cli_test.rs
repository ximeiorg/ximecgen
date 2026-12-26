//! `snapshot` 子命令测试（计划 §3.11 快照/基座同步差异检查）。
//!
//! 全部用临时目录（--source/--dest 覆盖），不触碰真实 fixtures。

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xcg"))
        .args(args)
        .output()
        .expect("spawn")
}

fn json_of(out: &Output) -> Value {
    serde_json::from_slice::<Value>(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "JSON 解析失败: {e}\n{}",
            String::from_utf8_lossy(&out.stdout)
        )
    })["data"]
        .clone()
}

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ximecgen-snap-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// 造模板工程目录。
fn make_tpl(dir: &Path, id: &str, config: &str, extra: &[(&str, &[u8])]) {
    let t = dir.join(id);
    std::fs::create_dir_all(&t).unwrap();
    std::fs::write(t.join("xime.custom.yaml"), config).unwrap();
    for (rel, bytes) in extra {
        let p = t.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
}

/// layouts：added/removed/changed 报告 + sync 闭环。
#[test]
fn layouts_diff_and_sync() {
    let base = tmp("layouts");
    let src = base.join("upstream");
    let dst = base.join("snapshot");
    // 初始一致：a、b
    make_tpl(&src, "a", "config: a", &[("0.jpg", b"jpg-a")]);
    make_tpl(&src, "b", "config: b", &[]);
    make_tpl(&dst, "a", "config: a", &[("0.jpg", b"jpg-a")]);
    make_tpl(&dst, "b", "config: b", &[]);
    // 上游变化：a 加 preview 排除项 + .DS_Store、c 新模板、b 修改
    make_tpl(
        &src,
        "a",
        "config: a",
        &[("0.jpg", b"jpg-a"), (".DS_Store", b"x")],
    );
    std::fs::create_dir_all(src.join("a/previews")).unwrap();
    std::fs::write(src.join("a/previews/1.png"), b"png").unwrap();
    make_tpl(&src, "c", "config: c", &[]);
    std::fs::write(src.join("b/xime.custom.yaml"), "config: b2").unwrap();
    // dest 的 b 修改（模拟快照过期）
    std::fs::write(dst.join("b/xime.custom.yaml"), "config: b1").unwrap();

    let out = run(&[
        "--json",
        "snapshot",
        "layouts",
        "--source",
        src.to_str().unwrap(),
        "--dest",
        dst.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["inSync"], false);
    assert_eq!(data["added"], serde_json::json!(["c/xime.custom.yaml"]));
    assert_eq!(data["removed"], serde_json::json!(Vec::<String>::new()));
    assert_eq!(data["changed"], serde_json::json!(["b/xime.custom.yaml"]));
    // 模板级状态
    let per = data["perTemplate"].as_array().unwrap();
    let c = per.iter().find(|t| t["id"] == "c").unwrap();
    assert_eq!(c["status"], "added");
    let a = per.iter().find(|t| t["id"] == "a").unwrap();
    assert_eq!(a["status"], "unchanged", "previews/.DS_Store 应被排除");

    // sync → 一致 + MANIFEST 重生成
    let out = run(&[
        "--json",
        "snapshot",
        "layouts",
        "--source",
        src.to_str().unwrap(),
        "--dest",
        dst.to_str().unwrap(),
        "--sync",
    ]);
    let data = json_of(&out);
    assert_eq!(data["synced"], true);
    assert!(dst.join("MANIFEST.json").is_file());
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dst.join("MANIFEST.json")).unwrap()).unwrap();
    let file_entry = &manifest["files"]["c/xime.custom.yaml"];
    assert!(file_entry["sha256"].is_string());
    assert!(file_entry["bytes"].is_u64());
    assert!(dst.join("c/xime.custom.yaml").is_file());
    assert!(!dst.join("a/previews").exists(), "previews 不随快照");
    assert!(!dst.join("a/.DS_Store").exists());

    // 再查 → 一致
    let out = run(&[
        "--json",
        "snapshot",
        "layouts",
        "--source",
        src.to_str().unwrap(),
        "--dest",
        dst.to_str().unwrap(),
    ]);
    assert_eq!(json_of(&out)["inSync"], true);
}

/// layouts：快照多出模板 → removed。
#[test]
fn layouts_removed_template() {
    let base = tmp("layouts-removed");
    let src = base.join("upstream");
    let dst = base.join("snapshot");
    make_tpl(&src, "a", "config: a", &[]);
    make_tpl(&dst, "a", "config: a", &[]);
    make_tpl(&dst, "gone", "config: gone", &[]);

    let out = run(&[
        "--json",
        "snapshot",
        "layouts",
        "--source",
        src.to_str().unwrap(),
        "--dest",
        dst.to_str().unwrap(),
    ]);
    let data = json_of(&out);
    assert_eq!(
        data["removed"],
        serde_json::json!(["gone/xime.custom.yaml"])
    );
    let per = data["perTemplate"].as_array().unwrap();
    assert_eq!(
        per.iter().find(|t| t["id"] == "gone").unwrap()["status"],
        "removed"
    );

    let out = run(&[
        "--json",
        "snapshot",
        "layouts",
        "--source",
        src.to_str().unwrap(),
        "--dest",
        dst.to_str().unwrap(),
        "--sync",
    ]);
    assert_eq!(json_of(&out)["synced"], true);
    assert!(!dst.join("gone").exists());
}

/// xime：base + config_examples diff/sync + SOURCE.json sha256 更新。
#[test]
fn xime_diff_and_sync() {
    let base = tmp("xime");
    let src = base.join("upstream");
    let dst = base.join("snapshot");
    // 上游仓库
    std::fs::create_dir_all(src.join("app/src/main/assets")).unwrap();
    std::fs::write(
        src.join("app/src/main/assets/xime.yaml"),
        "key_broadcaster:\n  ascii_mode: true\n",
    )
    .unwrap();
    std::fs::create_dir_all(src.join("docs/config_examples/full")).unwrap();
    std::fs::write(
        src.join("docs/config_examples/full/xime.custom.yaml"),
        "a: 1\n",
    )
    .unwrap();
    std::fs::create_dir_all(src.join("docs/config_examples/glass")).unwrap();
    std::fs::write(
        src.join("docs/config_examples/glass/xime.custom.yaml"),
        "b: 2\n",
    )
    .unwrap();
    // 快照：base 过期 + 只有 full 样例
    std::fs::create_dir_all(dst.join("base")).unwrap();
    std::fs::write(
        dst.join("base/xime.yaml"),
        "key_broadcaster:\n  ascii_mode: false\n",
    )
    .unwrap();
    std::fs::create_dir_all(dst.join("config_examples/full")).unwrap();
    std::fs::write(dst.join("config_examples/full/xime.custom.yaml"), "a: 1\n").unwrap();
    std::fs::write(
        dst.join("SOURCE.json"),
        r#"{"description":"t","source":{"repo_local":"x","remote":"y","commit":"old"},"base":{"path":"base/xime.yaml","sha256":"0000","synced_at":"2026-01-01"}}"#,
    )
    .unwrap();

    let out = run(&[
        "--json",
        "snapshot",
        "xime",
        "--source",
        src.to_str().unwrap(),
        "--dest",
        dst.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["base"]["inSync"], false);
    let ce = &data["configExamples"];
    assert_eq!(ce["inSync"], false);
    assert_eq!(ce["added"], serde_json::json!(["glass/xime.custom.yaml"]));

    let out = run(&[
        "--json",
        "snapshot",
        "xime",
        "--source",
        src.to_str().unwrap(),
        "--dest",
        dst.to_str().unwrap(),
        "--sync",
    ]);
    assert_eq!(json_of(&out)["synced"], true);
    // base 更新 + glass 拷入 + SOURCE.json sha256/synced_at 刷新（其余字段保留）
    let sv: Value =
        serde_json::from_str(&std::fs::read_to_string(dst.join("SOURCE.json")).unwrap()).unwrap();
    assert_ne!(sv["base"]["sha256"], "0000");
    assert_eq!(sv["base"]["sha256"], sv["base"]["sha256"].as_str().unwrap());
    assert_ne!(sv["base"]["synced_at"], "2026-01-01");
    assert_eq!(sv["description"], "t", "其余字段保留");
    assert_eq!(sv["source"]["remote"], "y");
    assert!(dst.join("config_examples/glass/xime.custom.yaml").is_file());
    let local_base = std::fs::read_to_string(dst.join("base/xime.yaml")).unwrap();
    assert!(local_base.contains("ascii_mode: true"));

    // 再查 → 一致（无 git 时 commit 不变，仅内容比对）
    let out = run(&[
        "--json",
        "snapshot",
        "xime",
        "--source",
        src.to_str().unwrap(),
        "--dest",
        dst.to_str().unwrap(),
    ]);
    assert_eq!(json_of(&out)["inSync"], true);
}

/// 真实 fixtures 冒烟：snapshot layouts（只读差异报告，不强制一致）。
///
/// 缺省 source = SOURCE.json `source.repo_local`（机器相关上游路径）；
/// 无上游的机器（如 CI runner）优雅跳过——diff/sync 逻辑已由上面三个临时目录用例覆盖。
#[test]
fn real_fixtures_smoke() {
    let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let source_json = manifest.join("../../fixtures/xime-layouts/SOURCE.json");
    if let Ok(text) = std::fs::read_to_string(&source_json) {
        let v: Value = serde_json::from_str(&text).unwrap();
        let raw = v["source"]["repo_local"].as_str().unwrap_or_default();
        let expanded = match raw.strip_prefix("~/") {
            Some(rest) => {
                std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(rest)
            }
            None => std::path::PathBuf::from(raw),
        };
        if !expanded.is_dir() {
            eprintln!("skip: 上游仓库不存在 {}", expanded.display());
            return;
        }
    }
    let out = run(&["--json", "snapshot", "layouts"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert!(data["templates"].as_u64().unwrap() >= 15);
    // 报告结构完整
    assert!(data["perTemplate"].is_array());
}
