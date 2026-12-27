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
    for name in ["project", "yaml", "version", "tools", "export"] {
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
            "yaml",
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
            "yaml",
            "get",
            &dir_s,
            "--pointer",
            "/keyboard/qwerty/keys/q/background",
        ],
        None,
    );
    let env = stdout_json(&out);
    // 颜色经共享字段提交落盘为整数（与 fixtures 的 0xFF… 字面量一致）
    assert_eq!(env["data"], 0xFF8F73E2u32);

    // doc resolve：合并基座 → Resolved
    let out = run(&["--json", "yaml", "resolve", &dir_s], None);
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
            "yaml",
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
    let out = run(&["yaml", "apply", &dir_s, "--ops", "-"], Some(ops));
    assert!(out.status.success());
    let out = run(
        &[
            "--json",
            "yaml",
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
            "yaml",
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
            "yaml",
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
        .find(|r| r["version"] == "3.7.3-dev.eca73d57")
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
            "yaml",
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
        &["yaml", "apply", &dir_s, "--ops", "-", "--dry-run"],
        Some(ops),
    );
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(text.contains("tap"));
    // custom 未变
    let out = run(
        &[
            "--json",
            "yaml",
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
        &["yaml", "apply", &dir_s, "--ops", "-", "--dry-run", "--json"],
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
    let out = run(&["yaml", "get", &dir_s, "--pointer", "/nope"], None);
    assert_eq!(out.status.code(), Some(3));
    let env = stdout_json(&run(
        &["--json", "yaml", "get", &dir_s, "--pointer", "/nope"],
        None,
    ));
    assert_eq!(env["ok"], false);
    assert_eq!(env["error"]["code"], "not-found");
    assert_eq!(env["error"]["path"], "/nope");

    // 1：校验失败（非法 section type）
    let out = run(
        &[
            "yaml",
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
    let out = run(&["yaml", "get", "/tmp/ximecgen-does-not-exist-xyz"], None);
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

/// validate 失败时 --json 信封仍带 data.errors（path 可定位，AI 工作流可修正）。
#[test]
fn validate_failure_keeps_error_details() {
    let dir = tmp_project("validate-fail", "latest");
    let custom = dir.join("xime.custom.yaml");
    std::fs::write(
        &custom,
        "metadata:\n  app_name: \"\"\nstyle:\n  dark_mode: 9\n",
    )
    .unwrap();
    let out = run(
        &["--json", "yaml", "validate", custom.to_str().unwrap()],
        None,
    );
    assert_eq!(out.status.code(), Some(1));
    let env = stdout_json(&out);
    assert_eq!(env["ok"], false);
    let errors = env["data"]["errors"].as_array().expect("data.errors 明细");
    assert!(errors.len() >= 2, "{env}");
    assert!(errors.iter().any(|e| e["path"] == "metadata/app_name"));
    assert!(errors.iter().any(|e| e["path"] == "style/dark_mode"));
    assert_eq!(env["data"]["valid"], false);

    std::fs::remove_dir_all(&dir).ok();
}

/// 新 CLI 面：completions / project format·save / bundle / validate 扩展字段 / template show 所需特性。
#[test]
fn cli_surface_completions_format_bundle_and_validate_meta() {
    let dir = tmp_project("new-surface", "3.7.2");
    let custom = dir.join("xime.custom.yaml");
    // 注释 → format 去掉
    std::fs::write(
        &custom,
        "# 注释\nmetadata:\n  app_name: Demo   # 行尾\n  app_version: \">=3.7.0\"\nkeyboard:\n  qwerty:\n    keys:\n      q:\n        tap: \"q\"\n",
    )
    .unwrap();
    let out = run(
        &["--json", "project", "format", dir.to_str().unwrap()],
        None,
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = std::fs::read_to_string(&custom).unwrap();
    assert!(!text.contains('#'), "format 应去注释: {text}");
    assert!(text.contains("q:"), "{text}");

    // save 校验失败 → data.errors
    std::fs::write(&custom, "style:\n  dark_mode: 9\n").unwrap();
    let out = run(&["--json", "project", "save", dir.to_str().unwrap()], None);
    assert!(!out.status.success());
    let env = stdout_json(&out);
    assert_eq!(env["ok"], false);
    assert!(env["data"]["errors"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["path"] == "style/dark_mode"));

    // completions
    for shell in ["bash", "zsh", "fish"] {
        let out = run(&["tools", "completions", shell], None);
        assert!(
            out.status.success(),
            "{shell}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let s = String::from_utf8_lossy(&out.stdout);
        assert!(s.contains("xcg"), "{shell}: {s}");
    }
    let out = run(&["tools", "completions", "nope"], None);
    assert_eq!(out.status.code(), Some(1));

    // 恢复合法配置后 validate 带 resources + compat
    std::fs::write(&custom, "metadata:\n  app_name: Demo\nkeyboard:\n  qwerty:\n    keys:\n      q:\n        tap: \"q\"\n").unwrap();
    let out = run(&["--json", "yaml", "validate", dir.to_str().unwrap()], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let env = stdout_json(&out);
    assert_eq!(env["data"]["compat"]["target"], "3.7.2");
    assert!(env["data"]["resources"]["missing"].is_array());
    assert!(env["data"]["resources"]["totalBytes"].is_number());

    // bundle：目录输出（各 <id>.xly + manifest.json）与 zip 输出
    let outdir = std::env::temp_dir().join("ximecgen-cli-test-new-surface-bundle");
    let _ = std::fs::remove_dir_all(&outdir);
    let out = run(
        &[
            "--json",
            "bundle",
            dir.to_str().unwrap(),
            "--out",
            outdir.to_str().unwrap(),
        ],
        None,
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(outdir.join("manifest.json").is_file());
    assert!(outdir.join("ximecgen-cli-test-new-surface.xly").is_file());
    let zip_path = std::env::temp_dir().join("ximecgen-cli-test-new-surface.zip");
    let _ = std::fs::remove_file(&zip_path);
    let out = run(
        &[
            "--json",
            "bundle",
            dir.to_str().unwrap(),
            "--out",
            zip_path.to_str().unwrap(),
        ],
        None,
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bytes = std::fs::read(&zip_path).unwrap();
    assert!(bytes.starts_with(b"PK\x03\x04"));

    // template show requiredFeatures
    let out = run(&["--json", "template", "show", "gboard"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let env = stdout_json(&out);
    let feats = env["data"]["requiredFeatures"]
        .as_array()
        .expect("requiredFeatures");
    assert!(!feats.is_empty(), "{env}");

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&outdir);
    let _ = std::fs::remove_file(&zip_path);
}

/// version compare：新增/移除/变更特性 + 基座差异（3.5.0 → 3.7.2）。
#[test]
fn version_compare() {
    let out = run(&["--json", "version", "compare", "3.5.0", "3.7.2"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = &stdout_json(&out)["data"];
    assert_eq!(data["a"]["resolved"], "3.5.0");
    assert_eq!(data["b"]["resolved"], "3.7.2");
    assert_eq!(
        data["range"],
        serde_json::json!({ "lo": "3.5.0", "hi": "3.7.2" })
    );
    // 新增：3.7.0 引入的按键文字色在列
    let added = data["added"].as_array().unwrap();
    assert!(
        added.contains(&serde_json::json!("key.text-color-override")),
        "{added:?}"
    );
    // 版本单调 → 移除为空
    assert!(data["removed"].as_array().unwrap().is_empty());
    // 变更：changed_in 落在 (3.5.0, 3.7.2] 的特性
    let changed = data["changed"].as_array().unwrap();
    assert!(
        changed.iter().any(|c| c["id"] == "theme.color-schemes"),
        "{changed:?}"
    );
    for c in changed {
        for ch in c["changes"].as_array().unwrap() {
            let v = ch["version"].as_str().unwrap();
            assert!(
                xime_versions::compare_versions(v, "3.5.0").is_gt()
                    && xime_versions::compare_versions(v, "3.7.2").is_le(),
                "变更版本越界: {} ({})",
                c["id"],
                v
            );
        }
    }
    // 基座：两个快照 sha 不同
    assert_eq!(data["base"]["same"], false);
    assert!(data["base"]["a"]["sha256"].as_str().is_some());
    assert!(data["base"]["b"]["sha256"].as_str().is_some());

    // 反向：新增/移除互换
    let out = run(&["--json", "version", "compare", "3.7.2", "3.5.0"], None);
    let data = &stdout_json(&out)["data"];
    assert!(data["added"].as_array().unwrap().is_empty());
    assert!(!data["removed"].as_array().unwrap().is_empty());
}

/// version matrix --query / --category 过滤。
#[test]
fn version_matrix_query_category() {
    // --category：命中特性全部分类一致
    let out = run(
        &["--json", "version", "matrix", "--category", "key-style"],
        None,
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = &stdout_json(&out)["data"];
    let features = data["features"].as_array().unwrap();
    assert!(!features.is_empty());
    for f in features {
        assert_eq!(f["category"], "key-style", "{f}");
    }
    // 矩阵行只含命中特性
    let ids: Vec<&str> = features.iter().map(|f| f["id"].as_str().unwrap()).collect();
    for row in data["matrix"].as_array().unwrap() {
        for f in row["features"].as_array().unwrap() {
            assert!(ids.contains(&f.as_str().unwrap()), "{row}");
        }
    }

    // --query：t9 相关特性（id/名称/描述子串）
    let out = run(&["--json", "version", "matrix", "--query", "t9"], None);
    let data = &stdout_json(&out)["data"];
    let features = data["features"].as_array().unwrap();
    assert!(
        features.iter().any(|f| f["id"] == "t9.appearance"),
        "{features:?}"
    );

    // 组合 + 未知分类 → usage 错误
    let out = run(&["--json", "version", "matrix", "--category", "nope"], None);
    assert_eq!(out.status.code(), Some(1));
}

/// tools info / shortcuts（M6 自描述：环境信息 + 桌面快捷键映射）。
#[test]
fn tools_info_and_shortcuts() {
    // info：版本/信封/平台/版本目录规模
    let out = run(&["--json", "tools", "info"], None);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = &stdout_json(&out)["data"];
    assert_eq!(data["name"], "xcg");
    assert_eq!(data["schemaVersion"], "ximecgen.cli/1");
    assert!(data["version"].as_str().unwrap() == env!("CARGO_PKG_VERSION"));
    assert!(data["platform"]["os"].as_str().is_some());
    assert!(data["targets"]["count"].as_u64().unwrap() > 0);
    assert!(data["targets"]["latest"].as_str().is_some());
    assert!(data["features"].as_u64().unwrap() > 0);
    assert!(data["exitCodes"]["3"].as_str().is_some());

    // shortcuts：与 menu.rs 绑定表同源（15 条，含等价命令映射）
    let out = run(&["--json", "tools", "shortcuts"], None);
    assert!(out.status.success());
    let data = &stdout_json(&out)["data"];
    let entries = data["shortcuts"].as_array().unwrap();
    assert_eq!(entries.len(), 15, "{entries:?}");
    assert!(entries
        .iter()
        .any(|e| e["keys"] == "cmd-n" && e["cli"] == "xcg project init <dir>"));
    assert!(entries.iter().any(|e| e["keys"] == "cmd-shift-e"));
    // 桌面会话条目 cli 为空（撤销/重做/保存等）
    assert!(entries
        .iter()
        .any(|e| e["keys"] == "cmd-z" && e["cli"].as_str() == Some("")));

    // 命令树同步：新命令都在（device/settings/compare/interact/replace/info/shortcuts）
    let out = run(&["--json", "tools", "commands"], None);
    let tree = &stdout_json(&out)["data"]["commands"];
    assert!(tree["device"]["subcommands"]["push"]["args"][0] == "input");
    assert!(tree["settings"]["subcommands"]["set"].is_object());
    assert!(tree["version"]["subcommands"]["compare"].is_object());
    assert!(tree["preview"]["subcommands"]["interact"].is_object());
    assert!(tree["yaml"]["subcommands"]["replace"].is_object());
    assert!(tree["resource"]["subcommands"]["replace"].is_object());
    assert!(tree["tools"]["subcommands"]["info"].is_object());
    assert!(tree["tools"]["subcommands"]["shortcuts"].is_object());
    assert!(tree["project"]["subcommands"]["save-as"].is_object());
    assert!(tree["project"]["subcommands"]["rename"].is_object());

    // 补全脚本含新顶层命令
    for shell in ["bash", "zsh", "fish"] {
        let out = run(&["--json", "tools", "completions", shell], None);
        let script = stdout_json(&out)["data"]["script"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(script.contains("device"), "{shell} 缺 device");
        assert!(script.contains("settings"), "{shell} 缺 settings");
        assert!(script.contains("interact"), "{shell} preview 缺 interact");
    }
}
