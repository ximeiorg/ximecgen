//! `xcg preview interact` 集成测试（计划 §4.4/§5 M3）：事件脚本回放。
//!
//! 用 `CARGO_BIN_EXE_xcg` 子进程 + 临时 `XIMECGEN_HOME` 隔离 settings
//! （抄 `cli_test.rs` 模式）。覆盖：tap 序列/按压态/长按气泡与 item 选择/
//! Shift 与面板切换重建/未知事件与键/settings 默认设备/perStep 产物/
//! 滑动清空撤回/候选选择。

use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_xcg"))
}

/// 子进程运行（`XIMECGEN_HOME` 隔离 settings）。
fn run_at(home: &Path, args: &[&str], stdin: Option<&str>) -> Output {
    let mut child = bin()
        .env("XIMECGEN_HOME", home)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    if let Some(text) = stdin {
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    } else {
        drop(child.stdin.take());
    }
    child.wait_with_output().expect("wait")
}

fn stdout_json(out: &Output) -> Value {
    serde_json::from_slice::<Value>(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "JSON 解析失败: {e}\n{}",
            String::from_utf8_lossy(&out.stdout)
        )
    })
}

/// 临时工程 + home（每测试独立）。
fn setup(name: &str) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("ximecgen-interact-test-{name}"));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("home")).unwrap();
    let proj = base.join("proj");
    let out = run_at(
        &base.join("home"),
        &[
            "project",
            "init",
            proj.to_str().unwrap(),
            "--target",
            "3.7.2",
        ],
        None,
    );
    assert!(
        out.status.success(),
        "init 失败: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    (proj, base.join("home"))
}

/// 完整脚本（schemaVersion + events）。
fn script(events: Value) -> String {
    json!({ "schemaVersion": "ximecgen.preview/1", "events": events }).to_string()
}

/// tap 序列回放（stdin `-`）：状态摘要 output/selectedKey/commands。
#[test]
fn tap_sequence_replay() {
    let (proj, home) = setup("tap");
    let s = script(json!([
        { "type": "tap", "key": "q" },
        { "type": "tap", "key": "w" }
    ]));
    let out = run_at(
        &home,
        &[
            "--json",
            "preview",
            "interact",
            proj.to_str().unwrap(),
            "--events",
            "-",
        ],
        Some(&s),
    );
    assert!(
        out.status.success(),
        "interact: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = stdout_json(&out)["data"].clone();
    assert_eq!(data["schemaVersion"], "ximecgen.preview/1");
    assert!(data["schema"].is_object(), "data.schema 描述");
    assert_eq!(data["eventCount"], 2);
    assert_eq!(data["context"]["device"], "phone-portrait");
    assert_eq!(data["context"]["section"], "qwerty");

    let steps = data["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    let s0 = &steps[0];
    assert_eq!(s0["index"], 1);
    assert_eq!(s0["event"]["type"], "tap");
    assert_eq!(s0["event"]["key"], "q");
    assert_eq!(s0["output"], "q");
    assert_eq!(s0["selectedKey"], "q");
    assert_eq!(s0["section"], "qwerty");
    assert_eq!(s0["shift"], "off");
    assert_eq!(s0["commands"][0]["type"], "commit_text");
    assert_eq!(s0["commands"][0]["text"], "q");
    assert_eq!(steps[1]["output"], "qw");
    assert_eq!(data["final"]["output"], "qw");
}

/// 原始指针事件（裸数组脚本）：down 按压态/按压缩放动画，up 提交。
#[test]
fn press_state_raw_events() {
    let (proj, home) = setup("press");
    // 裸事件数组 = 仅 events
    let s = json!([
        { "type": "down", "key": "q" },
        { "type": "up" }
    ])
    .to_string();
    let out = run_at(
        &home,
        &[
            "--json",
            "preview",
            "interact",
            proj.to_str().unwrap(),
            "--events",
            "-",
        ],
        Some(&s),
    );
    assert!(out.status.success());
    let data = stdout_json(&out)["data"].clone();
    let steps = data["steps"].as_array().unwrap();
    // down：按压中 + 按压缩放动画（PRESS_ANIM_SCALE 0.96）
    assert_eq!(steps[0]["pressing"], true);
    assert_eq!(steps[0]["pressedKey"], "q");
    let anim = &steps[0]["animation"];
    assert_eq!(anim["duration_ms"], 100);
    assert!((anim["scale"].as_f64().unwrap() - 0.96).abs() < 1e-6);
    // up：提交
    assert_eq!(steps[1]["pressing"], false);
    assert_eq!(steps[1]["output"], "q");
    assert_eq!(steps[1]["commands"][0]["type"], "commit_text");
}

/// 长按气泡：down + tick 弹气泡（items q/Q），up 提交第 0 项；
/// `long_press.item: 1` 抬考前滑选第 1 项（Q）。
#[test]
fn long_press_bubble_and_item() {
    let (proj, home) = setup("longpress");
    let s = script(json!([
        { "type": "down", "key": "q" },
        { "type": "tick", "ms": 450 },
        { "type": "up" },
        { "type": "long_press", "key": "q", "item": 1 }
    ]));
    let out = run_at(
        &home,
        &[
            "--json",
            "preview",
            "interact",
            proj.to_str().unwrap(),
            "--events",
            "-",
        ],
        Some(&s),
    );
    assert!(out.status.success());
    let data = stdout_json(&out)["data"].clone();
    let steps = data["steps"].as_array().unwrap();
    // tick：气泡弹出（基座 q 长按 [q, Q]）
    let bubble = &steps[1]["bubble"];
    assert_eq!(bubble["anchor"], "q");
    assert_eq!(bubble["items"], json!(["q", "Q"]));
    assert_eq!(bubble["selected"], Value::Null);
    assert_eq!(steps[1]["pressing"], true);
    // up：提交选中项（缺省第 0 项）
    assert_eq!(steps[2]["output"], "q");
    assert_eq!(steps[2]["bubble"], Value::Null);
    // long_press item 1：滑选 Q
    assert_eq!(steps[3]["output"], "qQ");
    assert_eq!(steps[3]["commands"][0]["text"], "Q");
}

/// Shift 切换 + 面板切换重建：tap shift → single；tap mode_change → number
/// 面板（场景重建、绑定承接）；tap 1（custom 绑定）上屏。
#[test]
fn shift_toggle_and_panel_switch() {
    let (proj, home) = setup("panel");
    // number 面板 "1" 键绑定（基座 number 段无 keys 绑定；section 直接挂 keyboard.<id>）
    std::fs::write(
        proj.join("xime.custom.yaml"),
        "keyboard:\n  number:\n    keys:\n      \"1\": { tap: \"1\" }\n",
    )
    .unwrap();
    let s = script(json!([
        { "type": "tap", "key": "shift" },
        { "type": "tap", "key": "mode_change" },
        { "type": "tap", "key": "1" }
    ]));
    let out = run_at(
        &home,
        &[
            "--json",
            "preview",
            "interact",
            proj.to_str().unwrap(),
            "--events",
            "-",
        ],
        Some(&s),
    );
    assert!(
        out.status.success(),
        "interact: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = stdout_json(&out)["data"].clone();
    let steps = data["steps"].as_array().unwrap();
    // shift：单击切换
    assert_eq!(steps[0]["shift"], "single");
    assert_eq!(steps[0]["commands"][0]["type"], "shift_single");
    // mode_change：面板切换 + 场景重建
    assert_eq!(steps[1]["section"], "number");
    assert_eq!(steps[1]["commands"][0]["type"], "set_panel");
    assert_ne!(steps[0]["sceneHash"], steps[1]["sceneHash"]);
    // number 面板 tap 1（重建后绑定承接）
    assert_eq!(steps[2]["section"], "number");
    assert_eq!(steps[2]["output"], "1");
}

/// 未知事件/未知键 → 结构化错误（code + path 指到事件下标）。
#[test]
fn unknown_event_and_key() {
    let (proj, home) = setup("errors");
    // 未知事件类型
    let s = script(json!([
        { "type": "tap", "key": "q" },
        { "type": "bogus" }
    ]));
    let out = run_at(
        &home,
        &[
            "--json",
            "preview",
            "interact",
            proj.to_str().unwrap(),
            "--events",
            "-",
        ],
        Some(&s),
    );
    assert_eq!(out.status.code(), Some(1));
    let env = stdout_json(&out);
    assert_eq!(env["ok"], false);
    assert_eq!(env["error"]["code"], "unknown-event");
    assert_eq!(env["error"]["path"], "events[1].type");
    assert!(env["error"]["hint"].as_str().unwrap().contains("tap"));
    // 未知键
    let s = script(json!([
        { "type": "tap", "key": "q" },
        { "type": "tap", "key": "zzz" }
    ]));
    let out = run_at(
        &home,
        &[
            "--json",
            "preview",
            "interact",
            proj.to_str().unwrap(),
            "--events",
            "-",
        ],
        Some(&s),
    );
    assert_eq!(out.status.code(), Some(1));
    let env = stdout_json(&out);
    assert_eq!(env["error"]["code"], "unknown-key");
    assert_eq!(env["error"]["path"], "events[1].key");
}

/// settings 默认设备生效（XIMECGEN_HOME 写 settings.json）+ CLI 覆盖 + 损坏回退。
#[test]
fn settings_default_device() {
    let (proj, home) = setup("settings");
    std::fs::write(
        home.join("settings.json"),
        r#"{ "default_device": "tablet", "appearance": "dark" }"#,
    )
    .unwrap();
    let out = run_at(
        &home,
        &[
            "--json",
            "preview",
            "interact",
            proj.to_str().unwrap(),
            "--events",
            "-",
        ],
        Some(&script(json!([
            { "type": "tap", "key": "q" }
        ]))),
    );
    assert!(out.status.success());
    let data = stdout_json(&out)["data"].clone();
    assert_eq!(data["context"]["device"], "tablet");
    assert_eq!(data["context"]["dark"], "dark");

    // CLI 显式覆盖 settings
    let out = run_at(
        &home,
        &[
            "--json",
            "preview",
            "interact",
            proj.to_str().unwrap(),
            "--events",
            "-",
            "--device",
            "phone-portrait",
            "--dark",
            "light",
        ],
        Some(&script(json!([
            { "type": "tap", "key": "q" }
        ]))),
    );
    assert!(out.status.success());
    let data = stdout_json(&out)["data"].clone();
    assert_eq!(data["context"]["device"], "phone-portrait");
    assert_eq!(data["context"]["dark"], "light");

    // 损坏 settings → 内置默认
    std::fs::write(home.join("settings.json"), "{ broken").unwrap();
    let out = run_at(
        &home,
        &[
            "--json",
            "preview",
            "interact",
            proj.to_str().unwrap(),
            "--events",
            "-",
        ],
        Some(&script(json!([
            { "type": "tap", "key": "q" }
        ]))),
    );
    assert!(out.status.success());
    let data = stdout_json(&out)["data"].clone();
    assert_eq!(data["context"]["device"], "phone-portrait");
}

/// perStep 产物：png/hitmap/scene/meta 每步落盘且非空。
#[test]
fn per_step_artifacts() {
    let (proj, home) = setup("artifacts");
    let shots = proj.parent().unwrap().join("shots");
    let s = json!({
        "schemaVersion": "ximecgen.preview/1",
        "events": [
            { "type": "tap", "key": "q" },
            { "type": "tap", "key": "w" }
        ],
        "output": { "perStep": true, "png": true, "hitmap": true, "scene": true, "dir": null }
    })
    .to_string();
    let out = run_at(
        &home,
        &[
            "--json",
            "preview",
            "interact",
            proj.to_str().unwrap(),
            "--events",
            "-",
            "--out-dir",
            shots.to_str().unwrap(),
        ],
        Some(&s),
    );
    assert!(
        out.status.success(),
        "interact: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = stdout_json(&out)["data"].clone();
    assert_eq!(data["outDir"], shots.display().to_string());
    // 每步 4 产物 × 2 步
    assert_eq!(data["artifacts"].as_array().unwrap().len(), 8);
    for nn in ["01", "02"] {
        for name in [
            format!("step-{nn}.png"),
            format!("step-{nn}-hitmap.png"),
            format!("step-{nn}-scene.json"),
            format!("meta.step{nn}.json"),
        ] {
            let path = shots.join(&name);
            let bytes = std::fs::read(&path).unwrap_or_else(|e| {
                panic!("{}: {e}", path.display());
            });
            assert!(!bytes.is_empty(), "{name} 为空");
            if name.ends_with(".png") {
                assert_eq!(&bytes[0..4], b"\x89PNG", "{name} PNG 魔数");
            }
            if name.ends_with(".json") {
                assert!(
                    serde_json::from_slice::<Value>(&bytes).is_ok(),
                    "{name} 合法 JSON"
                );
            }
        }
    }
    // meta 摘要与 steps 一致
    let meta: Value =
        serde_json::from_slice(&std::fs::read(shots.join("meta.step02.json")).unwrap()).unwrap();
    assert_eq!(meta["output"], "qw");
    assert_eq!(meta["index"], 2);
}

/// 滑动 delete：上滑清空 / 下滑撤回（基座绑定 clear_all/undo_clear）。
#[test]
fn swipe_delete_clear_undo() {
    let (proj, home) = setup("swipe");
    let s = script(json!([
        { "type": "tap", "key": "q" },
        { "type": "swipe", "key": "delete", "direction": "up" },
        { "type": "swipe", "key": "delete", "direction": "down" }
    ]));
    let out = run_at(
        &home,
        &[
            "--json",
            "preview",
            "interact",
            proj.to_str().unwrap(),
            "--events",
            "-",
        ],
        Some(&s),
    );
    assert!(out.status.success());
    let data = stdout_json(&out)["data"].clone();
    let steps = data["steps"].as_array().unwrap();
    assert_eq!(steps[0]["output"], "q");
    assert_eq!(steps[1]["commands"][0]["type"], "clear_all");
    assert_eq!(steps[1]["output"], "");
    assert_eq!(steps[2]["commands"][0]["type"], "undo_clear");
    assert_eq!(steps[2]["output"], "q");
}

/// 候选选择（context.candidates + select_candidate 联动输出）。
#[test]
fn select_candidate_commit() {
    let (proj, home) = setup("candidates");
    let s = json!({
        "schemaVersion": "ximecgen.preview/1",
        "context": { "candidates": ["啊", "阿姨"] },
        "events": [
            { "type": "select_candidate", "index": 1 },
            { "type": "commit", "text": "!" }
        ]
    })
    .to_string();
    let out = run_at(
        &home,
        &[
            "--json",
            "preview",
            "interact",
            proj.to_str().unwrap(),
            "--events",
            "-",
        ],
        Some(&s),
    );
    assert!(out.status.success());
    let data = stdout_json(&out)["data"].clone();
    let steps = data["steps"].as_array().unwrap();
    assert_eq!(steps[0]["candidates"], json!(["啊", "阿姨"]));
    assert_eq!(steps[0]["commands"][0]["type"], "select_candidate");
    assert_eq!(steps[0]["output"], "阿姨");
    assert_eq!(steps[1]["output"], "阿姨!");
}
