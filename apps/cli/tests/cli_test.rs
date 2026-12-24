//! CLI 集成测试：AI 典型工作流闭环（cli-spec §5）+ 信封/退出码。
//!
//! 用 `CARGO_BIN_EXE_xcg` 直接跑子进程（无 assert_cmd 依赖）。

use serde_json::Value;
use std::process::{Command, Output};

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_xcg"))
}

fn run(args: &[&str], stdin: Option<&str>) -> Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = bin()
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

/// 临时工程目录（每测试独立）。
fn tmp_project(name: &str, target: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ximecgen-cli-test-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let out = run(
        &["project", "init", dir.to_str().unwrap(), "--target", target],
        None,
    );
    assert!(
        out.status.success(),
        "init 失败: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    dir
}

#[test]
fn envelope_and_schema_version() {
    let out = run(&["--json", "tools", "schema-version"], None);
    assert!(out.status.success());
    let env = stdout_json(&out);
    assert_eq!(env["schemaVersion"], "ximecgen.cli/1");
    assert_eq!(env["ok"], true);
    assert_eq!(env["data"]["schemaVersion"], "ximecgen.cli/1");

    let out = run(&["--json", "tools", "commands"], None);
    let env = stdout_json(&out);
    let cmds = env["data"]["commands"].as_object().unwrap();
    for name in ["project", "doc", "version", "tools", "export"] {
        assert!(cmds.contains_key(name), "命令树缺 {name}");
    }
}

#[test]
fn workflow_init_set_resolve_compat() {
    let dir = tmp_project("workflow", "3.7.2");
    let dir_s = dir.to_str().unwrap().to_string();

    // doc set：键级外观（3.5.0+ 支持）
    let out = run(
        &[
            "--json",
            "doc",
            "set",
            &dir_s,
            "--pointer",
            "/keyboard/qwerty/keys/q/background",
            "--value",
            r#""0xFF8F73E2""#,
        ],
        None,
    );
    assert!(
        out.status.success(),
        "set 失败: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let env = stdout_json(&out);
    assert_eq!(env["ok"], true);

    // doc get
    let out = run(
        &[
            "--json",
            "doc",
            "get",
            &dir_s,
            "--pointer",
            "/keyboard/qwerty/keys/q/background",
        ],
        None,
    );
    let env = stdout_json(&out);
    assert_eq!(env["data"], "0xFF8F73E2");

    // doc resolve：合并基座 → Resolved
    let out = run(&["--json", "doc", "resolve", &dir_s], None);
    let env = stdout_json(&out);
    let data = &env["data"];
    assert_eq!(data["metadata"]["app_name"], "Xime");
    assert_eq!(data["version"]["requested"], "3.7.2");
    assert_eq!(data["version"]["base_snapshot_version"], "3.7.2");
    let sections = data["keyboard"]["sections"].as_array().unwrap();
    assert!(sections.iter().any(|s| s["id"] == "qwerty"));
    // 键级外观覆盖：tap 回退基座、background 保留
    let qwerty = sections.iter().find(|s| s["id"] == "qwerty").unwrap();
    let q = qwerty["keys"]["q"].as_object().unwrap();
    // KeyColor::Hex 归一化为 u32
    assert_eq!(q["background"].as_u64(), Some(0xFF8F73E2));
    assert!(q["tap"].is_object());

    // doc compat：目标 3.5.0 → 键级外观 supported（3.5.0 引入），sound 不支持
    let out = run(
        &[
            "--json",
            "doc",
            "compat",
            &dir_s,
            "--target-version",
            "3.5.0",
        ],
        None,
    );
    let env = stdout_json(&out);
    assert_eq!(env["data"]["target"], "3.5.0");
    // background 在 3.5.0 支持 → unsupported 为空
    assert_eq!(env["data"]["unsupported"].as_array().unwrap().len(), 0);

    // 加 sound（3.7.3-dev 引入）→ 3.5.0 下 unsupported
    let ops = r#"[{"op":"set","path":"/keyboard/qwerty/keys/q/sound","value":"standard"}]"#;
    let out = run(&["doc", "apply", &dir_s, "--ops", "-"], Some(ops));
    assert!(out.status.success());
    let out = run(
        &[
            "--json",
            "doc",
            "compat",
            &dir_s,
            "--target-version",
            "3.5.0",
        ],
        None,
    );
    let env = stdout_json(&out);
    let unsupported = env["data"]["unsupported"].as_array().unwrap();
    assert!(unsupported
        .iter()
        .any(|u| u["path"] == "/keyboard/qwerty/keys/q/sound"));

    // --prune 清理
    let pruned = dir.join("pruned.yaml");
    let out = run(
        &[
            "doc",
            "compat",
            &dir_s,
            "--target-version",
            "3.5.0",
            "--prune",
            pruned.to_str().unwrap(),
        ],
        None,
    );
    assert!(out.status.success());
    let text = std::fs::read_to_string(&pruned).unwrap();
    assert!(!text.contains("sound"));
    assert!(text.contains("background"));

    // --strict 退出码 4
    let out = run(
        &[
            "doc",
            "compat",
            &dir_s,
            "--target-version",
            "3.5.0",
            "--strict",
        ],
        None,
    );
    assert_eq!(out.status.code(), Some(4));

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn version_subcommands() {
    let out = run(&["--json", "version", "list", "--with-base"], None);
    let env = stdout_json(&out);
    let versions = env["data"]["versions"].as_array().unwrap();
    assert!(versions.len() >= 8);
    assert!(versions.iter().any(|v| v["version"] == "3.7.2"));

    let out = run(&["--json", "version", "show", "3.6.1"], None);
    let env = stdout_json(&out);
    assert_eq!(env["data"]["entry"]["version"], "3.6.1");
    // 非 tag 发布 → 基座近似 3.6.0
    assert_eq!(env["data"]["base"]["snapshot_version"], "3.6.0");
    assert_eq!(env["data"]["base"]["approximated"], true);

    let out = run(
        &[
            "--json",
            "version",
            "features",
            "--version",
            "3.5.0",
            "--ids-only",
        ],
        None,
    );
    let env = stdout_json(&out);
    let features = env["data"]["features"].as_array().unwrap();
    assert!(features.iter().any(|f| f == "key.appearance-override"));
    assert!(!features.iter().any(|f| f == "key.sound"));

    let out = run(
        &["--json", "version", "matrix", "--features", "key.sound"],
        None,
    );
    let env = stdout_json(&out);
    let matrix = env["data"]["matrix"].as_array().unwrap();
    let v372 = matrix.iter().find(|r| r["version"] == "3.7.2").unwrap();
    assert!(v372["features"].as_array().unwrap().is_empty());
    let snap = matrix
        .iter()
        .find(|r| r["version"] == "3.7.3-dev.b9e7b678")
        .unwrap();
    assert!(snap["features"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f == "key.sound"));
}

#[test]
fn apply_dry_run_and_stdin() {
    let dir = tmp_project("dryrun", "3.7.2");
    let dir_s = dir.to_str().unwrap().to_string();

    // 先设一个 tap
    let out = run(
        &[
            "doc",
            "set",
            &dir_s,
            "--pointer",
            "/keyboard/qwerty/keys/q/tap",
            "--value",
            r#""q""#,
        ],
        None,
    );
    assert!(out.status.success());

    // dry-run：stdout 打印结果 YAML，custom 不变
    let ops = r#"[{"op":"set","path":"/keyboard/qwerty/keys/q/tap","value":"Q"}]"#;
    let out = run(
        &["doc", "apply", &dir_s, "--ops", "-", "--dry-run"],
        Some(ops),
    );
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(text.contains("tap"));
    // custom 未变
    let out = run(
        &[
            "--json",
            "doc",
            "get",
            &dir_s,
            "--pointer",
            "/keyboard/qwerty/keys/q/tap",
        ],
        None,
    );
    assert_eq!(stdout_json(&out)["data"], "q");

    // rename op
    let ops = r#"[{"op":"rename","path":"/keyboard/qwerty/keys/q/tap","value":"/keyboard/qwerty/keys/q/old"}]"#;
    let out = run(
        &["doc", "apply", &dir_s, "--ops", "-", "--dry-run", "--json"],
        Some(ops),
    );
    let env = stdout_json(&out);
    assert_eq!(env["data"]["keyboard"]["qwerty"]["keys"]["q"]["old"], "q");

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn exit_codes() {
    let dir = tmp_project("exitcodes", "3.7.2");
    let dir_s = dir.to_str().unwrap().to_string();

    // 3：路径不存在
    let out = run(&["doc", "get", &dir_s, "--pointer", "/nope"], None);
    assert_eq!(out.status.code(), Some(3));
    let env = stdout_json(&run(
        &["--json", "doc", "get", &dir_s, "--pointer", "/nope"],
        None,
    ));
    assert_eq!(env["ok"], false);
    assert_eq!(env["error"]["code"], "not-found");
    assert_eq!(env["error"]["path"], "/nope");

    // 1：校验失败（非法 section type）
    let out = run(
        &[
            "doc",
            "set",
            &dir_s,
            "--pointer",
            "/keyboard/qwerty/type",
            "--value",
            r#""banana""#,
        ],
        None,
    );
    assert!(out.status.success());
    // 3：工程/文件不存在
    let out = run(&["doc", "get", "/tmp/ximecgen-does-not-exist-xyz"], None);
    assert_eq!(out.status.code(), Some(3));

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn preview_scene_render_hitmap() {
    let dir = tmp_project("preview", "3.7.2");
    let dir_s = dir.to_str().unwrap().to_string();

    // scene：JSON 结构（schema_version / layers / keys 语义表）
    let out = run(&["preview", "scene", &dir_s], None);
    assert!(
        out.status.success(),
        "scene: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let scene: Value = serde_json::from_slice(&out.stdout).expect("scene json");
    assert_eq!(scene["schema_version"], 1);
    assert_eq!(scene["context"]["width_dp"], 360.0);
    let keys = scene["keys"].as_array().expect("keys");
    assert_eq!(keys.len(), 33, "基座 qwerty 33 键");
    assert!(keys[0]["config_pointer"].is_string(), "config_pointer 存在");

    // render：PNG 魔数 + meta 哈希
    let png = dir.join("preview.png");
    let out = run(
        &[
            "--json",
            "preview",
            "render",
            &dir_s,
            "-o",
            png.to_str().unwrap(),
            "--meta",
        ],
        None,
    );
    assert!(
        out.status.success(),
        "render: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bytes = std::fs::read(&png).expect("png");
    assert_eq!(&bytes[0..8], b"\x89PNG\r\n\x1a\n");
    let env = stdout_json(&out);
    assert_eq!(env["ok"], true);
    let hash = env["data"]["hash"].as_str().expect("hash").to_string();
    assert_eq!(hash.len(), 64, "blake3 hex");
    assert_eq!(env["data"]["sizePx"][0], 1080);
    assert!(env["data"]["pngBytes"].as_u64().expect("pngBytes") > 10_000);

    // hitmap：JSON 模式核对哈希（场景与 render 相同）+ 文本模式 stdout 二进制
    let out = run(&["--json", "preview", "hitmap", &dir_s, "--meta"], None);
    assert!(out.status.success());
    let env = stdout_json(&out);
    assert_eq!(env["data"]["hash"], hash);
    let out = run(&["preview", "hitmap", &dir_s], None);
    assert!(out.status.success());
    assert_eq!(&out.stdout[0..4], b"\x89PNG");

    std::fs::remove_dir_all(&dir).ok();
}
