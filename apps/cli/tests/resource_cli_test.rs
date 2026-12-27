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

/// add 已存在门禁：缺省拒绝，--overwrite 覆盖。
#[test]
fn resource_add_overwrite() {
    let dir = tmp_dir("overwrite");
    let out = run(&["project", "init", dir.to_str().unwrap()]);
    assert!(out.status.success());
    std::fs::create_dir_all(dir.join("sounds")).unwrap();
    std::fs::write(dir.join("sounds/a.ogg"), b"old").unwrap();
    let src = tmp_dir("overwrite-src");
    std::fs::write(src.join("a.ogg"), b"new").unwrap();

    // 缺省：目标已存在 → 拒绝（不落盘）
    let out = run(&[
        "--json",
        "resource",
        "add",
        dir.to_str().unwrap(),
        src.join("a.ogg").to_str().unwrap(),
    ]);
    let data = json_of(&out);
    assert_eq!(data["added"].as_array().unwrap().len(), 0, "{data}");
    let rejected = data["rejected"].as_array().unwrap();
    assert_eq!(rejected.len(), 1, "{data}");
    assert!(rejected[0]["why"].as_str().unwrap().contains("已存在"));
    assert_eq!(
        std::fs::read(dir.join("sounds/a.ogg")).unwrap(),
        b"old",
        "缺省不应覆盖"
    );

    // --overwrite：覆盖 + 报告
    let out = run(&[
        "--json",
        "resource",
        "add",
        dir.to_str().unwrap(),
        src.join("a.ogg").to_str().unwrap(),
        "--overwrite",
    ]);
    let data = json_of(&out);
    let added = data["added"].as_array().unwrap();
    assert_eq!(added.len(), 1, "{data}");
    assert_eq!(added[0]["overwritten"], true);
    assert_eq!(std::fs::read(dir.join("sounds/a.ogg")).unwrap(), b"new");
}

/// replace：文件目标（单文件覆盖）+ 目录目标（清空后落位）+ --yes 门禁。
#[test]
fn resource_replace() {
    let dir = tmp_dir("replace");
    let out = run(&["project", "init", dir.to_str().unwrap()]);
    assert!(out.status.success());
    std::fs::create_dir_all(dir.join("sounds/piano")).unwrap();
    std::fs::write(dir.join("sounds/piano/c4.ogg"), b"old4").unwrap();
    std::fs::write(dir.join("sounds/piano/e4.ogg"), b"olde").unwrap();
    let src = tmp_dir("replace-src");
    std::fs::write(src.join("c4.ogg"), b"new4").unwrap();
    std::fs::write(src.join("f4.ogg"), b"newf").unwrap();

    // 无 --yes → 拒绝
    let out = run(&[
        "resource",
        "replace",
        dir.to_str().unwrap(),
        "sounds/piano/c4.ogg",
        src.join("c4.ogg").to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--yes"));

    // 文件目标：单文件覆盖（目标路径不变）
    let out = run(&[
        "--json",
        "resource",
        "replace",
        dir.to_str().unwrap(),
        "sounds/piano/c4.ogg",
        src.join("c4.ogg").to_str().unwrap(),
        "--yes",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["kind"], "file");
    assert_eq!(data["replaced"][0]["to"], "sounds/piano/c4.ogg");
    assert_eq!(
        std::fs::read(dir.join("sounds/piano/c4.ogg")).unwrap(),
        b"new4"
    );
    // 其他文件不动
    assert!(dir.join("sounds/piano/e4.ogg").is_file());

    // 文件目标 + 多文件来源 → 用法错误
    let out = run(&[
        "resource",
        "replace",
        dir.to_str().unwrap(),
        "sounds/piano/c4.ogg",
        src.to_str().unwrap(),
        "--yes",
    ]);
    assert_eq!(out.status.code(), Some(1));

    // 目录目标：dry-run 先清空报告，再实际替换（e4 清除、f4 落入）
    let out = run(&[
        "--json",
        "resource",
        "replace",
        dir.to_str().unwrap(),
        "sounds/piano",
        src.to_str().unwrap(),
        "--yes",
        "--dry-run",
    ]);
    let data = json_of(&out);
    assert_eq!(data["kind"], "dir");
    assert_eq!(data["dryRun"], true);
    assert_eq!(data["replaced"].as_array().unwrap().len(), 2);
    assert!(
        dir.join("sounds/piano/e4.ogg").is_file(),
        "dry-run 不应落盘"
    );

    let out = run(&[
        "--json",
        "resource",
        "replace",
        dir.to_str().unwrap(),
        "sounds/piano",
        src.to_str().unwrap(),
        "--yes",
    ]);
    let data = json_of(&out);
    assert_eq!(data["cleared"], true);
    assert!(!dir.join("sounds/piano/e4.ogg").exists(), "旧文件应清除");
    assert!(dir.join("sounds/piano/c4.ogg").is_file());
    assert!(dir.join("sounds/piano/f4.ogg").is_file());

    // 目标不存在 → not-found；非白名单目标 → usage
    let out = run(&[
        "resource",
        "replace",
        dir.to_str().unwrap(),
        "sounds/piano/gone.ogg",
        src.join("c4.ogg").to_str().unwrap(),
        "--yes",
    ]);
    assert_eq!(out.status.code(), Some(3));
    let out = run(&[
        "resource",
        "replace",
        dir.to_str().unwrap(),
        "images/x.png",
        src.join("c4.ogg").to_str().unwrap(),
        "--yes",
    ]);
    assert_eq!(out.status.code(), Some(1));
}
