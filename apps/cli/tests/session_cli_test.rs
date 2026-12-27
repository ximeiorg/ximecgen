//! M1 CLI 集成测试：工程生命周期（save-as/rename/duplicate/delete）+
//! settings get/set/reset，`XIMECGEN_HOME` 临时目录隔离。
//!
//! 子进程模式 `env!("CARGO_BIN_EXE_xcg")`（抄 cli_test.rs 助手）。

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::Value;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_xcg"))
}

/// 临时 `XIMECGEN_HOME`（每测试唯一 tag）。
fn tmp_home(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ximecgen-m1-home-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_in(home: &Path, args: &[&str]) -> Output {
    bin()
        .args(args)
        .env("XIMECGEN_HOME", home)
        .stdin(Stdio::null())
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

fn assert_ok(out: &Output) -> Value {
    assert!(
        out.status.success(),
        "失败: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let env = stdout_json(out);
    assert_eq!(env["ok"], true, "信封: {env}");
    env
}

/// 临时工程（init 落盘；每测试唯一 tag）。
fn tmp_project(home: &Path, tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ximecgen-m1-proj-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let out = run_in(
        home,
        &[
            "project",
            "init",
            dir.to_str().unwrap(),
            "--target",
            "3.7.2",
        ],
    );
    assert!(
        out.status.success(),
        "init 失败: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    dir
}

// ―― save-as / duplicate / rename / delete 闭环 ――

#[test]
fn project_save_as_duplicate_rename_delete_chain() {
    let home = tmp_home("lifecycle");
    let dir = tmp_project(&home, "lifecycle");
    let p2 = dir
        .parent()
        .unwrap()
        .join(format!("{}-copy", dir.display()));
    let p3 = dir.parent().unwrap().join(format!("{}-dup", dir.display()));

    // 源工程带资源
    std::fs::create_dir_all(dir.join("sounds")).unwrap();
    std::fs::write(dir.join("sounds/a.wav"), "wav").unwrap();

    // save-as：配置 + 资源 + 元数据
    let env = assert_ok(&run_in(
        &home,
        &[
            "--json",
            "project",
            "save-as",
            dir.to_str().unwrap(),
            p2.to_str().unwrap(),
        ],
    ));
    assert_eq!(env["data"]["from"], dir.to_str().unwrap());
    assert_eq!(env["data"]["to"], p2.to_str().unwrap());
    assert!(p2.join("xime.custom.yaml").is_file());
    assert!(p2.join(".ximecgen/project.toml").is_file());
    assert!(p2.join("sounds/a.wav").is_file());

    // save-as 目标非空（已存在）→ not-found（退出码 3）
    let out = run_in(
        &home,
        &[
            "--json",
            "project",
            "save-as",
            dir.to_str().unwrap(),
            p2.to_str().unwrap(),
        ],
    );
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(stdout_json(&out)["error"]["code"], "not-found");

    // duplicate：排除 .ximecgen/history（p2 先 save 造历史——init 后无历史目录，
    // 手工造一个验证排除）
    std::fs::create_dir_all(p2.join(".ximecgen/history")).unwrap();
    std::fs::write(p2.join(".ximecgen/history/000001.json"), "{}").unwrap();
    assert_ok(&run_in(
        &home,
        &[
            "--json",
            "project",
            "duplicate",
            p2.to_str().unwrap(),
            p3.to_str().unwrap(),
        ],
    ));
    assert!(p3.join("xime.custom.yaml").is_file());
    assert!(p3.join("sounds/a.wav").is_file());
    assert!(
        !p3.join(".ximecgen/history").exists(),
        "duplicate 应排除 history"
    );

    // rename：目录改名（--name）
    let new_name = format!("{}-renamed", p3.file_name().unwrap().to_string_lossy());
    let env = assert_ok(&run_in(
        &home,
        &[
            "--json",
            "project",
            "rename",
            p3.to_str().unwrap(),
            "--name",
            &new_name,
        ],
    ));
    let renamed = PathBuf::from(env["data"]["to"].as_str().unwrap());
    assert!(renamed.is_dir());
    assert!(!p3.exists());
    assert_eq!(
        renamed.file_name().unwrap().to_string_lossy(),
        new_name.as_str()
    );

    // delete：无 --yes → usage（退出码 1）；有 --yes → 删除
    let out = run_in(
        &home,
        &["--json", "project", "delete", renamed.to_str().unwrap()],
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stdout_json(&out)["error"]["code"], "usage");
    let env = assert_ok(&run_in(
        &home,
        &[
            "--json",
            "project",
            "delete",
            renamed.to_str().unwrap(),
            "--yes",
        ],
    ));
    assert_eq!(env["data"]["removed"], true);
    assert!(!renamed.exists());

    for p in [dir, p2, p3] {
        std::fs::remove_dir_all(&p).ok();
    }
    std::fs::remove_dir_all(&home).ok();
}

// ―― settings ――

#[test]
fn settings_set_get_reset() {
    let home = tmp_home("settings");
    let settings_path = home.join("settings.json");

    // 默认
    let env = assert_ok(&run_in(&home, &["--json", "settings", "get", "font-size"]));
    assert_eq!(env["data"]["value"], "16");
    let env = assert_ok(&run_in(&home, &["--json", "settings", "get"]));
    assert_eq!(env["data"]["settings"]["appearance"], "light");
    assert_eq!(env["data"]["settings"]["default_device"], "phone-portrait");

    // set（flag 形态）→ 落盘 $XIMECGEN_HOME/settings.json → get
    assert_ok(&run_in(
        &home,
        &["--json", "settings", "set", "--font-size", "14"],
    ));
    assert!(settings_path.is_file());
    let env = assert_ok(&run_in(&home, &["--json", "settings", "get", "font-size"]));
    assert_eq!(env["data"]["value"], "14");
    let env = assert_ok(&run_in(
        &home,
        &[
            "--json",
            "settings",
            "set",
            "--appearance",
            "dark",
            "--default-device",
            "tablet",
        ],
    ));
    assert_eq!(env["data"]["applied"].as_array().unwrap().len(), 2);
    let env = assert_ok(&run_in(&home, &["--json", "settings", "get"]));
    assert_eq!(env["data"]["settings"]["appearance"], "dark");
    assert_eq!(env["data"]["settings"]["default_device"], "tablet");
    assert_eq!(env["data"]["settings"]["font_size"], 14);

    // 非法值 → code=settings（退出码 1）；未知键 get → 同
    let out = run_in(&home, &["--json", "settings", "set", "--font-size", "big"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stdout_json(&out)["error"]["code"], "settings");
    let out = run_in(
        &home,
        &["--json", "settings", "set", "--appearance", "neon"],
    );
    assert_eq!(out.status.code(), Some(1));
    let out = run_in(&home, &["--json", "settings", "get", "nope"]);
    assert_eq!(out.status.code(), Some(1));
    // 无项 set → usage
    let out = run_in(&home, &["--json", "settings", "set"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(stdout_json(&out)["error"]["code"], "usage");

    // 单键 reset → 16；appearance 保留
    let env = assert_ok(&run_in(
        &home,
        &["--json", "settings", "reset", "font-size"],
    ));
    assert_eq!(env["data"]["settings"]["font_size"], 16);
    assert_eq!(env["data"]["settings"]["appearance"], "dark");

    // 全量 reset → 默认
    let env = assert_ok(&run_in(&home, &["--json", "settings", "reset"]));
    assert_eq!(env["data"]["settings"]["appearance"], "light");
    assert_eq!(env["data"]["settings"]["default_device"], "phone-portrait");

    std::fs::remove_dir_all(&home).ok();
}
