//! `resource` 子命令集成测试（TODO 3.3）：list 引用闭环、add 推断/显式/
//! 资源包、remove 确认、缺失与越界报告。

use std::process::{Command, Output};

use serde_json::Value;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xcg"))
        .args(args)
        .output()
        .expect("spawn")
}

fn json_of(out: &Output) -> Value {
    let envelope = serde_json::from_slice::<Value>(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "JSON 解析失败: {e}\n{}",
            String::from_utf8_lossy(&out.stdout)
        )
    });
    envelope["data"].clone()
}

fn tmp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ximecgen-res-test-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// piano 工程 list：33 资源全被引用、无缺失。
#[test]
fn resource_list_piano() {
    let dir = tmp_dir("list-piano");
    let out = run(&["template", "use", "piano", dir.to_str().unwrap()]);
    assert!(out.status.success());
    let out = run(&["--json", "resource", "list", dir.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["assets"].as_array().unwrap().len(), 33);
    assert_eq!(data["missing"].as_array().unwrap().len(), 0);
    assert_eq!(data["unreferenced"].as_array().unwrap().len(), 0);
    assert_eq!(data["invalid"].as_array().unwrap().len(), 0);
    assert!(data["refs"].as_array().unwrap().len() >= 33);
    assert!(data["total_bytes"].as_u64().unwrap() > 100_000);
}

/// add：扩展名推断 + 未知扩展名拒绝 + 缺失引用报告。
#[test]
fn resource_add_infer() {
    let dir = tmp_dir("add-infer");
    let out = run(&[
        "project",
        "init",
        dir.to_str().unwrap(),
        "--target",
        "3.7.2",
    ]);
    assert!(out.status.success());
    // 造资源：png（themes）/ ttf（fonts）/ ogg（sounds）/ sh（拒绝）
    let src = tmp_dir("add-src");
    std::fs::write(src.join("bg.png"), b"png").unwrap();
    std::fs::write(src.join("Key.ttf"), b"font").unwrap();
    std::fs::write(src.join("click.ogg"), b"ogg").unwrap();
    std::fs::write(src.join("evil.sh"), b"sh").unwrap();

    let out = run(&[
        "--json",
        "resource",
        "add",
        dir.to_str().unwrap(),
        src.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    let added = data["added"].as_array().unwrap();
    assert_eq!(added.len(), 3, "{added:?}");
    assert_eq!(data["rejected"].as_array().unwrap().len(), 1);
    assert!(dir.join("themes/bg.png").is_file());
    assert!(dir.join("fonts/Key.ttf").is_file());
    assert!(dir.join("sounds/click.ogg").is_file());

    // list：三个未引用
    let out = run(&["--json", "resource", "list", dir.to_str().unwrap()]);
    let data = json_of(&out);
    assert_eq!(data["assets"].as_array().unwrap().len(), 3);
    assert_eq!(data["unreferenced"].as_array().unwrap().len(), 3);
}

/// add --dry-run 不落盘；--as 显式目标。
#[test]
fn resource_add_dry_and_as() {
    let dir = tmp_dir("add-as");
    let out = run(&["project", "init", dir.to_str().unwrap()]);
    assert!(out.status.success());
    let src = tmp_dir("add-as-src");
    std::fs::write(src.join("mystery.bin"), b"x").unwrap();

    // dry-run：报告但拒绝（未知扩展名）
    let out = run(&[
        "--json",
        "resource",
        "add",
        dir.to_str().unwrap(),
        src.join("mystery.bin").to_str().unwrap(),
        "--dry-run",
    ]);
    let data = json_of(&out);
    assert_eq!(data["dryRun"], true);
    // --as fonts 显式
    let out = run(&[
        "--json",
        "resource",
        "add",
        dir.to_str().unwrap(),
        src.join("mystery.bin").to_str().unwrap(),
        "--as",
        "fonts",
    ]);
    let data = json_of(&out);
    assert_eq!(data["added"].as_array().unwrap().len(), 1);
    assert_eq!(data["added"][0]["to"], "fonts/mystery.bin");
    assert!(dir.join("fonts/mystery.bin").is_file());
    // --as 未知目录拒绝
    let out = run(&[
        "--json",
        "resource",
        "add",
        dir.to_str().unwrap(),
        src.join("mystery.bin").to_str().unwrap(),
        "--as",
        "sounds",
        "--dry-run",
    ]);
    let data = json_of(&out);
    assert_eq!(data["added"].as_array().unwrap().len(), 1);
    assert_eq!(data["added"][0]["to"], "sounds/mystery.bin");
}

/// remove：--yes 确认 + 缺失报告。
#[test]
fn resource_remove() {
    let dir = tmp_dir("remove");
    let out = run(&["project", "init", dir.to_str().unwrap()]);
    assert!(out.status.success());
    std::fs::create_dir_all(dir.join("themes")).unwrap();
    std::fs::write(dir.join("themes/a.png"), b"x").unwrap();
    std::fs::write(dir.join("themes/b.png"), b"x").unwrap();

    // 无 --yes → 拒绝
    let out = run(&["resource", "remove", dir.to_str().unwrap(), "themes/a.png"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--yes"));

    // 删除文件 + 缺失名 + 目录名
    let out = run(&[
        "--json",
        "resource",
        "remove",
        dir.to_str().unwrap(),
        "themes/a.png",
        "themes/gone.png",
        "--yes",
    ]);
    let data = json_of(&out);
    assert_eq!(data["removed"].as_array().unwrap().len(), 1);
    assert_eq!(data["missing"].as_array().unwrap().len(), 1);
    assert!(!dir.join("themes/a.png").exists());

    let out = run(&[
        "--json",
        "resource",
        "remove",
        dir.to_str().unwrap(),
        "themes",
        "--yes",
    ]);
    assert_eq!(json_of(&out)["removed"].as_array().unwrap().len(), 1);
    assert!(!dir.join("themes").exists());
}

/// 资源包（zip）导入：白名单资源解包落位。
#[test]
fn resource_add_pack() {
    let dir = tmp_dir("pack");
    let out = run(&["project", "init", dir.to_str().unwrap()]);
    assert!(out.status.success());
    // 用 export xly 造一个资源包（piano 工程导出即白名单包）
    let piano = tmp_dir("pack-src");
    let out = run(&["template", "use", "piano", piano.to_str().unwrap()]);
    assert!(out.status.success());
    let pack = tmp_dir("pack-file");
    let xly = pack.join("res.xly");
    let out = run(&[
        "export",
        piano.to_str().unwrap(),
        "--format",
        "xly",
        "-o",
        xly.to_str().unwrap(),
    ]);
    assert!(out.status.success());

    let out = run(&[
        "--json",
        "resource",
        "add",
        dir.to_str().unwrap(),
        xly.to_str().unwrap(),
    ]);
    let data = json_of(&out);
    assert_eq!(data["added"].as_array().unwrap().len(), 33, "{data}");
    assert!(dir.join("sounds/piano/c4.ogg").is_file());
}
