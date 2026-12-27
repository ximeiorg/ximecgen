//! `export` / `import` 集成测试（TODO 3.2/3.4）：piano `.xly` 往返、
//! needs-xly 拦截、yaml 规范化、导入闭环与覆盖保护。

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
    let dir = std::env::temp_dir().join(format!("ximecgen-xly-test-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// YAML → Value（语义比较用）。
fn parse_yaml(text: &str) -> Value {
    xime_config_core::parser::yaml_to_value(text).expect("yaml 解析")
}

/// piano `.xly` 往返：模板派生 → 导出 → 导入 → 字节级等价（TODO 3.4 piano 项）。
#[test]
fn piano_xly_roundtrip() {
    let dir = tmp_dir("roundtrip-proj");
    let xly_path = std::env::temp_dir().join("ximecgen-xly-test-piano.xly");
    let back = tmp_dir("roundtrip-back");

    // 派生工程（piano：33 音效）
    let out = run(&[
        "template",
        "use",
        "piano",
        dir.to_str().unwrap(),
        "--target",
        "3.7.2",
    ]);
    assert!(out.status.success());

    // 导出 .xly
    let out = run(&[
        "--json",
        "export",
        dir.to_str().unwrap(),
        "--format",
        "xly",
        "-o",
        xly_path.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["format"], "xly");
    assert_eq!(data["assets"], 33);
    assert!(xly_path.is_file());

    // 导入回来
    let out = run(&[
        "--json",
        "import",
        xly_path.to_str().unwrap(),
        back.to_str().unwrap(),
        "--target",
        "3.7.2",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["format"], "xly");
    assert_eq!(data["assets"], 33);
    assert_eq!(data["skipped"].as_array().unwrap().len(), 0);

    // 音效逐个字节一致（不混入 .yaml）
    let mut mismatch = 0;
    for rel in [
        "sounds/piano/c4.ogg",
        "sounds/piano/a3.ogg",
        "sounds/piano/cs4.ogg",
    ] {
        let a = std::fs::read(dir.join(rel)).unwrap();
        let b = std::fs::read(back.join(rel)).unwrap_or_default();
        if a != b {
            mismatch += 1;
        }
    }
    assert_eq!(mismatch, 0, "ogg 字节应一致");

    // custom 语义一致（导出规范化不保留注释；源为原始模板文本）
    let a = parse_yaml(&std::fs::read_to_string(dir.join("xime.custom.yaml")).unwrap());
    let b = parse_yaml(&std::fs::read_to_string(back.join("xime.custom.yaml")).unwrap());
    assert_eq!(a, b, "xime.custom.yaml 规范化后应语义一致");

    // resolve 闭环
    let out = run(&["--json", "yaml", "resolve", back.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert!(data["keyboard"]["sections"].as_array().unwrap().len() >= 5);

    let _ = std::fs::remove_file(&xly_path);
}

/// 含资源工程导出单文件 yaml → needs-xly 拦截；--force 放行。
#[test]
fn export_yaml_needs_xly() {
    let dir = tmp_dir("needs-xly");
    let out_y = std::env::temp_dir().join("ximecgen-xly-test-forced.yaml");
    let out = run(&["template", "use", "piano", dir.to_str().unwrap()]);
    assert!(out.status.success());

    // 默认 yaml → needs-xly（exit 1）
    let out = run(&[
        "export",
        dir.to_str().unwrap(),
        "-o",
        out_y.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("needs-xly"), "{stderr}");

    // --force → 单文件导出
    let out = run(&[
        "export",
        dir.to_str().unwrap(),
        "-o",
        out_y.to_str().unwrap(),
        "--force",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = std::fs::read_to_string(&out_y).unwrap();
    assert!(text.contains("metadata"), "规范化 yaml");
    assert!(!text.contains("#"), "导出规范化不保留注释");
    let _ = std::fs::remove_file(&out_y);
}

/// yaml 导入：文件 → 工程（target 记录）。
#[test]
fn import_yaml() {
    let dir = tmp_dir("import-yaml");
    let src = dir.join("custom.yaml");
    std::fs::write(
        &src,
        "metadata:\n  app_name: Xime\n  app_version: \">=3.0.0\"\n",
    )
    .unwrap();
    let proj = tmp_dir("import-yaml-proj");
    let out = run(&[
        "--json",
        "import",
        src.to_str().unwrap(),
        proj.to_str().unwrap(),
        "--target",
        "3.5.0",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["format"], "yaml");
    assert_eq!(data["target"], "3.5.0");
    assert_eq!(data["assets"], 0);
    assert!(proj.join("xime.custom.yaml").is_file());
    assert!(proj.join(".ximecgen/project.toml").is_file());
}

/// 已有工程覆盖保护：无 --force → exit 1；--force 放行。
#[test]
fn import_overwrite_guard() {
    let dir = tmp_dir("import-overwrite");
    let src = dir.join("custom.yaml");
    std::fs::write(&src, "metadata:\n  app_name: Xime\n").unwrap();

    let out = run(&["import", src.to_str().unwrap(), dir.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(0), "首次导入（无工程）应成功");

    let out = run(&["import", src.to_str().unwrap(), dir.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1), "二次导入应被拦截");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("--force"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let out = run(&[
        "import",
        src.to_str().unwrap(),
        dir.to_str().unwrap(),
        "--force",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// 坏 .xly（非 zip）→ xly 打开失败。
#[test]
fn import_bad_xly() {
    let dir = tmp_dir("bad-xly");
    let bad = dir.join("broken.xly");
    std::fs::write(&bad, b"not a zip").unwrap();
    let proj = tmp_dir("bad-xly-proj");
    let out = run(&["import", bad.to_str().unwrap(), proj.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("xly"));
}

/// export --prune / --apply-app-version（与 GUI 导出弹窗同源，只作用导出值）。
#[test]
fn export_prune_and_app_version() {
    let root = tmp_dir("prune");
    let dir = root.join("proj");
    // 空白工程（latest 目标 → skeleton app_version ">=3.7"）+ 3.7.0 新字段
    let out = run(&["project", "init", dir.to_str().unwrap()]);
    assert!(out.status.success());
    let out = run(&[
        "yaml",
        "set",
        dir.to_str().unwrap(),
        "--key",
        "keyboard.qwerty.keys.q.text_color",
        "--value",
        "\"#FF0000\"",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let out = run(&[
        "yaml",
        "set",
        dir.to_str().unwrap(),
        "--key",
        "metadata.app_version",
        "--value",
        "\"\u{3e}=3.7\"",
    ]);
    assert!(out.status.success());

    // 仅 --apply-app-version：目标 3.5.0 → 建议 ">=3.5" 应用；不 prune 则字段保留
    let out_yaml = root.join("out-appver.yaml");
    let out = run(&[
        "--json",
        "export",
        dir.to_str().unwrap(),
        "--target",
        "3.5.0",
        "--apply-app-version",
        "-o",
        out_yaml.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["target"], "3.5.0");
    assert_eq!(data["appVersion"]["satisfied"], false);
    assert_eq!(data["appVersion"]["suggested"], ">=3.5");
    assert_eq!(data["appVersion"]["applied"], true);
    assert_eq!(data["prune"]["requested"], false);
    let yaml = std::fs::read_to_string(&out_yaml).unwrap();
    let value = parse_yaml(&yaml);
    assert_eq!(
        value["metadata"]["app_version"], ">=3.5",
        "导出值应带建议: {yaml}"
    );
    assert!(
        value["keyboard"]["qwerty"]["keys"]["q"]
            .get("text_color")
            .is_some(),
        "未 prune 应保留: {yaml}"
    );

    // --prune：text_color（key.text-color-override @ 3.7.0）被清理
    let out = run(&[
        "--json",
        "export",
        dir.to_str().unwrap(),
        "--target",
        "3.5.0",
        "--prune",
        "--apply-app-version",
        "-o",
        out_yaml.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["prune"]["requested"], true);
    assert!(data["prune"]["count"].as_u64().unwrap() >= 1, "{data}");
    let removed = data["prune"]["removed"].as_array().unwrap();
    assert!(
        removed
            .iter()
            .any(|u| u["path"] == "/keyboard/qwerty/keys/q/text_color"),
        "{removed:?}"
    );
    assert!(
        data["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["kind"] == "unsupported"),
        "{data}"
    );
    let yaml = std::fs::read_to_string(&out_yaml).unwrap();
    let value = parse_yaml(&yaml);
    assert!(
        value["keyboard"]["qwerty"]["keys"]["q"]
            .get("text_color")
            .is_none(),
        "prune 后应清理: {yaml}"
    );
    assert_eq!(value["metadata"]["app_version"], ">=3.5");
    // 工程本体仍保留 text_color（导出不回写）
    let check = run(&[
        "--json",
        "yaml",
        "get",
        dir.to_str().unwrap(),
        "--key",
        "keyboard.qwerty.keys.q.text_color",
    ]);
    assert!(check.status.success());
    let got = json_of(&check);
    assert!(
        got.to_string().contains("FF0000") || got.to_string().contains("16711680"),
        "{got}"
    );
}
