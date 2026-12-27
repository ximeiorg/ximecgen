//! 桌面/GUI 领域操作 ↔ CLI 命令映射清单（共享核心计划 §3.2）：`tools parity --json` 的
//! 映射表必须结构完整——状态枚举合法、非 ui-only 条目必有 `xcg` 命令、
//! ui-only 条目命令为空；另跑两条已落地命令做存活探针。

use serde_json::Value;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xcg"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn")
        .wait_with_output()
        .expect("wait")
}

fn stdout_json(out: &Output) -> Value {
    serde_json::from_slice::<Value>(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "JSON 解析失败: {e}\n{}",
            String::from_utf8_lossy(&out.stdout)
        )
    })
}

#[test]
fn parity_manifest_structure() {
    let out = run(&["tools", "parity", "--json"]);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json = stdout_json(&out);
    let entries = json["data"]["entries"].as_array().expect("entries 数组");
    assert!(entries.len() >= 40, "条目过少: {}", entries.len());

    for e in entries {
        let gui = e["gui"].as_str().expect("gui");
        let cli = e["cli"].as_str().expect("cli");
        let status = e["status"].as_str().expect("status");
        assert!(!gui.is_empty(), "gui 为空");
        assert!(
            matches!(status, "done" | "planned" | "ui_only" | "desktop_only"),
            "非法状态 {status}（{gui}）"
        );
        if status == "ui_only" || status == "desktop_only" {
            assert!(
                cli.is_empty(),
                "纯界面/桌面会话状态条目应无命令: {gui} → {cli}"
            );
        } else {
            assert!(
                cli.starts_with("xcg "),
                "非排除条目应以 xcg 开头: {gui} → {cli}"
            );
        }
    }

    // 状态计数与条目一致
    let counts = &json["data"]["counts"];
    let done = entries.iter().filter(|e| e["status"] == "done").count();
    let planned = entries.iter().filter(|e| e["status"] == "planned").count();
    let desktop_only = entries
        .iter()
        .filter(|e| e["status"] == "desktop_only")
        .count();
    assert_eq!(counts["done"].as_u64().unwrap() as usize, done);
    assert_eq!(counts["planned"].as_u64().unwrap() as usize, planned);
    assert_eq!(
        counts["desktop_only"].as_u64().unwrap() as usize,
        desktop_only
    );
}

#[test]
fn parity_done_commands_alive() {
    // 已落地命令存活探针（轻量、无副作用）
    for args in [
        vec!["tools", "parity", "--json"],
        vec!["version", "list", "--json"],
        vec!["tools", "commands", "--json"],
    ] {
        let out = run(&args);
        assert!(
            out.status.success(),
            "{args:?} 失败: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(stdout_json(&out)["schemaVersion"], "ximecgen.cli/1");
    }
}

/// 关键配置键示例在真实 fixture 工程上可跑通（§3.1 键路径语法的回归锚）。
#[test]
fn parity_key_examples_on_fixture() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixture = manifest
        .join("../../fixtures/xime-layouts/jelly/xime.custom.yaml")
        .canonicalize()
        .expect("jelly fixture");
    let text = std::fs::read_to_string(&fixture).unwrap();
    let value = xime_config_core::parser::yaml_to_value(&text).expect("yaml 解析");

    // 下标路径：第 3 行第 9 列 = delete
    let segs =
        xime_config_core::keypath::parse_key_path("keyboard.qwerty.layout.rows[2][8]").unwrap();
    assert_eq!(
        xime_config_core::keypath::get_value(&value, &segs),
        Some(&serde_json::json!("delete"))
    );

    // 引号键路径：t9 的数字形态键
    let segs2 = xime_config_core::keypath::parse_key_path("keyboard.t9.keys[\"1\"].icon").unwrap();
    assert_eq!(
        xime_config_core::keypath::get_value(&value, &segs2),
        Some(&serde_json::json!("themes/jelly/key_icons/sparkle.svg"))
    );

    // 写回/删除往返（克隆，不动 fixture）
    let mut clone = value.clone();
    xime_config_core::keypath::set_value(&mut clone, &segs, serde_json::json!("X")).unwrap();
    assert_eq!(
        xime_config_core::keypath::get_value(&clone, &segs),
        Some(&serde_json::json!("X"))
    );
    xime_config_core::keypath::remove_value(&mut clone, &segs).unwrap();
    // 行内删除后该行 9 元素，下标 8 越界 → None（左移语义）
    assert_eq!(xime_config_core::keypath::get_value(&clone, &segs), None);

    // JSON Pointer 回退形态同值（纯数字段在 Pointer 里键/下标同形，回显为下标形态）
    let ptr = xime_config_core::keypath::segs_to_pointer(&segs2);
    assert_eq!(ptr, "/keyboard/t9/keys/1/icon");
    // 非纯数字的引号键可严格往返
    let segs3 = xime_config_core::keypath::parse_key_path("meta[\"1.5\"].x").unwrap();
    let ptr3 = xime_config_core::keypath::segs_to_pointer(&segs3);
    let back3 = xime_config_core::keypath::pointer_to_key_path(&ptr3);
    assert_eq!(
        xime_config_core::keypath::parse_key_path(&back3).unwrap(),
        segs3
    );
}
