//! `template` 子命令集成测试（TODO 3.1）：list/show/use 闭环 +
//! 派生工程 resolve + no-clobber + 未找到退出码。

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
    let dir = std::env::temp_dir().join(format!("ximecgen-tpl-test-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// 列表：模板库 + 来源。
#[test]
fn template_list() {
    let out = run(&["--json", "template", "list"]);
    assert!(out.status.success());
    let data = json_of(&out);
    assert_eq!(data["count"], 27);
    assert_eq!(data["source"]["license"], "GPL-3.0");
    let templates = data["templates"].as_array().unwrap();
    assert_eq!(templates.len(), 27);
    let ids: Vec<_> = templates
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    for expected in ["adcd", "piano", "liquidglass-round", "wubi_compact"] {
        assert!(ids.contains(&expected), "缺 {expected}");
    }
    // 无 --target 时不带兼容标记
    assert!(templates[0].get("compatible").is_none());
}

/// --target 兼容标记（3.2.0：liquidglass ≥3.6.1 不满足 / flypy ≥2.4.2 满足）。
#[test]
fn template_list_compatible_flags() {
    let out = run(&["--json", "template", "list", "--target", "3.2.0"]);
    let data = json_of(&out);
    let find = |id: &str| {
        data["templates"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(find("liquidglass")["compatible"], false);
    assert_eq!(find("flypy")["compatible"], true);
    assert_eq!(find("colorful")["compatible"], true, "无约束恒兼容");
    assert_eq!(find("adcd")["compatible"], false, "adcd ≥3.4.0");
}

/// 详情：piano 资源 33 / 覆盖推导 / 兼容判定。
#[test]
fn template_show() {
    let out = run(&["--json", "template", "show", "piano", "--target", "3.7.2"]);
    assert!(out.status.success());
    let data = json_of(&out);
    assert_eq!(data["template"]["id"], "piano");
    assert_eq!(data["template"]["assets"].as_array().unwrap().len(), 33);
    assert_eq!(data["target"]["resolved"], "3.7.2");
    assert_eq!(data["target"]["compatible"], true);
    assert!(data["keyPaths"].as_u64().unwrap() > 100);
    assert!(!data["template"]["preview_images"]
        .as_array()
        .unwrap()
        .is_empty());
}

/// use：派生工程（配置 + 33 音效 + project.toml 模板记录）→ resolve 闭环。
#[test]
fn template_use_derivates_project() {
    let dir = tmp_dir("use-piano");
    let out = run(&[
        "--json",
        "template",
        "use",
        "piano",
        dir.to_str().unwrap(),
        "--target",
        "3.7.2",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    assert_eq!(data["template"], "piano");
    assert_eq!(data["assetsCopied"], 33);
    assert_eq!(data["target"], "3.7.2");

    // 工程文件
    assert!(dir.join("xime.custom.yaml").is_file());
    let toml_text = std::fs::read_to_string(dir.join(".ximecgen/project.toml")).unwrap();
    assert!(toml_text.contains("template = \"piano\""));
    // 资源在工程白名单目录（无模板 id 前缀、无预览图）
    let oggs = count_ogg(&dir.join("sounds"));
    assert_eq!(oggs, 33, "音效数");
    assert!(!dir.join("piano").exists(), "不应带模板 id 前缀目录");

    // resolve 闭环：11 段（基座继承 + 模板覆盖）
    let out = run(&["--json", "yaml", "resolve", dir.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    let sections = data["keyboard"]["sections"].as_array().unwrap();
    assert!(sections.len() >= 5, "段数 {}", sections.len());
}

/// no-clobber：已有 custom 不覆盖。
#[test]
fn template_use_no_clobber() {
    let dir = tmp_dir("use-no-clobber");
    let out = run(&[
        "template",
        "use",
        "flypy",
        dir.to_str().unwrap(),
        "--target",
        "3.7.2",
    ]);
    assert!(out.status.success());
    std::fs::write(dir.join("xime.custom.yaml"), "# marker\n").unwrap();
    let out = run(&[
        "template",
        "use",
        "flypy",
        dir.to_str().unwrap(),
        "--target",
        "3.7.2",
        "--no-clobber",
    ]);
    assert!(out.status.success());
    let text = std::fs::read_to_string(dir.join("xime.custom.yaml")).unwrap();
    assert_eq!(text, "# marker\n", "no-clobber 应保留原文件");
}

/// 未找到：退出码 3 + 提示。
#[test]
fn template_show_unknown() {
    let out = run(&["template", "show", "nope"]);
    assert_eq!(out.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("nope") && stderr.contains("可用"),
        "{stderr}"
    );
}

fn count_ogg(dir: &std::path::Path) -> usize {
    let mut n = 0;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                n += count_ogg(&p);
            } else if p.extension().is_some_and(|x| x == "ogg") {
                n += 1;
            }
        }
    }
    n
}

/// --query 过滤（id/标题/描述/标签子串，大小写不敏感）。
#[test]
fn template_list_query() {
    let out = run(&["--json", "template", "list", "--query", "PIANO"]);
    assert!(out.status.success());
    let data = json_of(&out);
    let count = data["count"].as_u64().unwrap();
    assert!(count >= 1, "piano 应命中: {data}");
    assert_eq!(data["query"], "PIANO");
    assert!(data["total"].as_u64().unwrap() >= count);
    let templates = data["templates"].as_array().unwrap();
    assert!(templates.iter().any(|t| t["id"] == "piano"));
    // 全部命中项至少一个字段含关键词
    for t in templates {
        let blob = format!(
            "{} {} {} {}",
            t["id"].as_str().unwrap_or(""),
            t["title"].as_str().unwrap_or(""),
            t["description"].as_str().unwrap_or(""),
            serde_json::to_string(&t["tags"]).unwrap_or_default()
        )
        .to_lowercase();
        assert!(blob.contains("piano"), "{t} 不含 piano");
    }
    // 无命中 → count 0
    let out = run(&["--json", "template", "list", "--query", "zzz-nope"]);
    assert!(out.status.success());
    let data = json_of(&out);
    assert_eq!(data["count"], 0);
    assert_eq!(data["templates"].as_array().unwrap().len(), 0);
}
