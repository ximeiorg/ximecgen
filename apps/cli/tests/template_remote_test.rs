//! 模板远端/本地管理集成测试（TODO 3.1 远端批次；阶段 3.3.5）：
//! sync 索引报告（本地样本）、save-as 本地 store、本地模板 resolve/use、
//! reset-template 恢复。

use std::process::{Command, Output};

use serde_json::Value;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xcg"))
        .args(args)
        .output()
        .expect("spawn")
}

/// 隔离 store 环境。
fn store_env(cmd: &mut Command) -> &mut Command {
    cmd.env("XIMECGEN_TEMPLATES", "/tmp/ximecgen-remote-test-store")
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

fn tmp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ximecgen-remote-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// 隔离 `XIMECGEN_HOME`（模板索引缓存落临时目录）。
fn run_home(home: &std::path::Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xcg"))
        .args(args)
        .env("XIMECGEN_HOME", home)
        .output()
        .expect("spawn")
}

fn index_sample() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/remote-index-sample.yaml")
}

/// sync 本地样本索引：21 条 + remoteOnly 标记；缓存落 `$XIMECGEN_HOME`。
#[test]
fn sync_index_report() {
    let home = tmp_dir("home-sync");
    let out = run_home(
        &home,
        &[
            "--json",
            "template",
            "sync",
            "--index",
            index_sample().to_str().unwrap(),
            "--target",
            "3.7.2",
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["count"], 21);
    assert_eq!(data["indexVersion"], 1);
    assert_eq!(data["fromCache"], false);
    // 缓存文件已写（$XIMECGEN_HOME/template_index.yaml）
    assert!(home.join("template_index.yaml").is_file(), "索引缓存应落盘");
    let remote_only = data["remoteOnly"].as_array().unwrap();
    assert!(!remote_only.is_empty(), "应含内置快照外条目");
    // builtin 标记正确（colorful/liquidglass 在内置快照中；mimipc 不在）
    let layouts = data["layouts"].as_array().unwrap();
    let colorful = layouts.iter().find(|l| l["id"] == "colorful").unwrap();
    assert_eq!(colorful["builtin"], true);
    assert_eq!(colorful["remoteOnly"], false);
    let mimipc = layouts.iter().find(|l| l["id"] == "mimipc").unwrap();
    assert_eq!(mimipc["builtin"], false);
    assert_eq!(mimipc["remoteOnly"], true);
}

/// 缓存语义：--offline 读缓存；失效源回落缓存（warning）；--refresh 强制。
#[test]
fn sync_cache_offline_refresh() {
    let home = tmp_dir("home-cache");
    let sample = index_sample();
    // 首次同步写缓存
    let out = run_home(
        &home,
        &[
            "--json",
            "template",
            "sync",
            "--index",
            sample.to_str().unwrap(),
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(json_of(&out)["fromCache"], false);

    // --offline：只读缓存
    let out = run_home(
        &home,
        &[
            "--json",
            "template",
            "sync",
            "--offline",
            "--index",
            sample.to_str().unwrap(),
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["fromCache"], true);
    assert_eq!(data["count"], 21);

    // 失效源 + 缺省模式 → 回落缓存（warning）
    let missing = home.join("nope-index.yaml");
    let out = run_home(
        &home,
        &[
            "--json",
            "template",
            "sync",
            "--index",
            missing.to_str().unwrap(),
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["fromCache"], true);
    assert!(data["warning"].as_str().is_some(), "回落缓存应有 warning");

    // 失效源 + --refresh → 错误（不回落）
    let out = run_home(
        &home,
        &[
            "--json",
            "template",
            "sync",
            "--refresh",
            "--index",
            missing.to_str().unwrap(),
        ],
    );
    assert!(!out.status.success(), "--refresh 失效源应失败");

    // 无缓存 + --offline → not-found
    std::fs::remove_file(home.join("template_index.yaml")).unwrap();
    let out = run_home(
        &home,
        &[
            "--json",
            "template",
            "sync",
            "--offline",
            "--index",
            sample.to_str().unwrap(),
        ],
    );
    assert!(!out.status.success());
    let env: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(env["error"]["code"], "not-found");
}

/// save-as → 本地 store → list 含本地 → use 本地模板。
#[test]
fn save_as_and_use_local() {
    let store = "/tmp/ximecgen-remote-test-store";
    let _ = std::fs::remove_dir_all(store);
    let dir = tmp_dir("saveas");
    let out = run(&["template", "use", "piano", dir.to_str().unwrap()]);
    assert!(out.status.success());

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xcg"));
    store_env(&mut cmd);
    let out = store_env(cmd.args([
        "--json",
        "template",
        "save-as",
        "my_piano",
        dir.to_str().unwrap(),
        "--title",
        "我的钢琴",
    ]))
    .output()
    .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(std::path::Path::new(store)
        .join("my_piano/xime.custom.yaml")
        .is_file());

    // list 含本地条目
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xcg"));
    let out = store_env(cmd.args(["--json", "template", "list"]))
        .output()
        .unwrap();
    let data = json_of(&out);
    let templates = data["templates"].as_array().unwrap();
    let local = templates.iter().find(|t| t["id"] == "my_piano").unwrap();
    assert_eq!(local["source"], "local");
    assert_eq!(local["assets"], 33, "资源随模板保存");

    // use 本地模板到新工程
    let dir2 = tmp_dir("use-local");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xcg"));
    let out = store_env(cmd.args(["template", "use", "my_piano", dir2.to_str().unwrap()]))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(dir2.join("xime.custom.yaml").is_file());
    assert!(dir2.join("sounds/piano/c4.ogg").is_file());
    // project.toml 记录模板来源
    let toml_text = std::fs::read_to_string(dir2.join(".ximecgen/project.toml")).unwrap();
    assert!(toml_text.contains("my_piano"));
}

/// reset-template：无 template 记录报错；有记录恢复原样。
#[test]
fn reset_template() {
    let dir = tmp_dir("reset");
    let out = run(&["project", "init", dir.to_str().unwrap()]);
    assert!(out.status.success());
    // 无 template 记录 → 错误
    let out = run(&["project", "reset-template", dir.to_str().unwrap(), "--yes"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("模板"));

    // 模板派生 + 编辑 + 重置
    let out = run(&["template", "use", "piano", dir.to_str().unwrap()]);
    assert!(out.status.success());
    let custom = dir.join("xime.custom.yaml");
    std::fs::write(
        &custom,
        format!(
            "{}\n# 编辑痕迹\n",
            std::fs::read_to_string(&custom).unwrap()
        ),
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("themes")).unwrap();
    std::fs::write(dir.join("themes/extra.png"), b"x").unwrap();

    // 无 --yes → 拒绝
    let out = run(&["project", "reset-template", dir.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));

    let out = run(&[
        "--json",
        "project",
        "reset-template",
        dir.to_str().unwrap(),
        "--yes",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["template"], "piano");
    assert_eq!(data["assetsRestored"], 33);
    let text = std::fs::read_to_string(&custom).unwrap();
    assert!(!text.contains("编辑痕迹"), "配置应恢复模板原样");
    assert!(dir.join("sounds/piano/c4.ogg").is_file());
    // 多余资源不删（resource remove 的职责）
    assert!(dir.join("themes/extra.png").is_file());
}

/// sync --download 需要网络（sha256 校验）：环境变量门控
/// `XIMECGEN_REMOTE_TEST=1` 时真实下载 colorful。
/// GitHub Release 直连不通的网络需 `https_proxy`（ureq 自动读环境变量）。
#[test]
fn sync_download_real() {
    if std::env::var("XIMECGEN_REMOTE_TEST").is_ok() {
        let dir = tmp_dir("download");
        let out = run(&[
            "template",
            "sync",
            "--download",
            "colorful",
            "--dir",
            dir.to_str().unwrap(),
            "--target",
            "3.7.2",
        ]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(dir.join("xime.custom.yaml").is_file());
    }
}
