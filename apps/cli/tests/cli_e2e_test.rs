//! 无 GUI CLI 闭环测试（阶段 3 验收 / Linux CI）：
//! 模板 use → doc apply 修改 → validate → preview render PNG →
//! export xly → import → resolve 等价。全链路无显示/交互依赖。

use std::path::Path;
use std::process::{Command, Output};

use serde_json::{json, Value};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xcg"))
        .args(args)
        .output()
        .expect("spawn")
}

fn json_of(out: &Output) -> Value {
    serde_json::from_slice::<Value>(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "JSON 解析失败: {e}\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })["data"]
        .clone()
}

fn tmp_root(name: &str) -> std::path::PathBuf {
    // pid 后缀：同一二进制多测试并行/多进程并发跑时不互删（曾因此偶发失败）
    let dir = std::env::temp_dir().join(format!("ximecgen-e2e-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// 全链路：模板 → 修改 → 校验 → 渲染 → 导出 → 再导入。
#[test]
fn template_to_xly_e2e() {
    let root = tmp_root("main");
    let work = root.join("work");

    // 1. 模板 use
    let out = run(&[
        "template",
        "use",
        "piano",
        work.to_str().unwrap(),
        "--target",
        "3.7.2",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(work.join("xime.custom.yaml").is_file());

    // 2. doc apply 修改（候选栏数量 + 单键 sound）
    let ops = root.join("ops.json");
    std::fs::write(
        &ops,
        serde_json::to_string(&json!([
            { "op": "set", "path": "/keyboard/qwerty/candidate_count", "value": 7 },
            { "op": "set", "path": "/keyboard/qwerty/keys/q/sound", "value": "sounds/piano/c4.ogg" }
        ]))
        .unwrap(),
    )
    .unwrap();
    let out = run(&[
        "--json",
        "yaml",
        "apply",
        work.to_str().unwrap(),
        "--ops",
        ops.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "apply: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // apply 返回应用后的工程 custom
    let data = json_of(&out);
    assert_eq!(data["keyboard"]["qwerty"]["candidate_count"], 7, "{data}");
    assert_eq!(
        data["keyboard"]["qwerty"]["keys"]["q"]["sound"],
        "sounds/piano/c4.ogg"
    );

    // 3. validate（修改后仍无 error）
    let out = run(&["--json", "yaml", "validate", work.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "validate: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = json_of(&out);
    let errors = data["errors"].as_array().map(|a| a.len()).unwrap_or(0);
    assert_eq!(errors, 0, "validate errors: {}", data["errors"]);

    // 4. preview render PNG（共享渲染器；meta 校验尺寸）
    let png = root.join("preview.png");
    let out = run(&[
        "preview",
        "render",
        work.to_str().unwrap(),
        "-o",
        png.to_str().unwrap(),
        "--dark",
        "light",
        "--meta",
    ]);
    assert!(
        out.status.success(),
        "render: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bytes = std::fs::read(&png).unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "PNG 魔数");
    assert!(
        bytes.len() > 10_000,
        "PNG 体积 {} (meta stdout: {})",
        bytes.len(),
        String::from_utf8_lossy(&out.stdout)
    );
    // meta JSON（stdout）含尺寸
    let meta: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    assert!(meta["width"].as_f64().is_some() || meta.is_null(), "{meta}");

    // 5. export xly（工程含资源）
    let xly = root.join("layout.xly");
    let out = run(&[
        "export",
        work.to_str().unwrap(),
        "--format",
        "xly",
        "-o",
        xly.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "export: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(xly.is_file());

    // 6. import 再导入（同目标版本）→ resolve 与工程一致
    let reimport = root.join("re");
    let out = run(&[
        "import",
        xly.to_str().unwrap(),
        reimport.to_str().unwrap(),
        "--target",
        "3.7.2",
    ]);
    assert!(
        out.status.success(),
        "import: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let resolve = |dir: &Path| -> Value {
        let out = run(&["--json", "yaml", "resolve", dir.to_str().unwrap()]);
        assert!(out.status.success());
        json_of(&out)
    };
    let resolved_work = resolve(&work);
    let resolved_re = resolve(&reimport);
    assert_eq!(
        resolved_work, resolved_re,
        "resolve 应语义一致（apply 修改保留）\nwork version: {:?}\nre version: {:?}",
        resolved_work["version"], resolved_re["version"]
    );

    // 修改生效：单键 sound 在再导入工程资源中存在
    assert!(reimport.join("sounds/piano/c4.ogg").is_file());
    // Resolved 为 sections 数组：qwerty 段的 q 键 sound 保留修改
    let resolved = resolve(&reimport);
    let sections = resolved["keyboard"]["sections"].as_array().unwrap();
    let qwerty = sections
        .iter()
        .find(|s| s["id"] == "qwerty")
        .expect("qwerty 段");
    let sound = qwerty["keys"]["q"]["sound"].as_str().unwrap_or_default();
    assert!(sound.contains("c4.ogg"), "sound 修改应保留: {sound}");
}

/// `--font` 显式传字体**文件**：直接载入（曾按目录 `read_dir` 静默丢弃）。
/// 空库渲染（无文字）vs 载入 JellyPop 后渲染 → PNG 必不同。
#[test]
fn preview_font_file_arg_loads() {
    let root = tmp_root("fontarg");
    let proj = root.join("proj");
    std::fs::create_dir_all(proj.join(".ximecgen")).unwrap();
    std::fs::write(proj.join("xime.custom.yaml"), "metadata:\n  app_name: T\n").unwrap();
    std::fs::write(
        proj.join(".ximecgen/project.toml"),
        "schemaVersion = \"ximecgen.project/1\"\ntarget = \"latest\"\ncustom = \"xime.custom.yaml\"\n",
    )
    .unwrap();
    let font = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/xime-layouts/jelly/fonts/JellyPop.ttf");
    assert!(font.is_file(), "fixture 字体缺失: {}", font.display());

    // A：库空（工程无 fonts 目录；cwd `assets/fonts` 不存在）→ 文本全跳过
    let a = root.join("a.png");
    let out = run(&[
        "preview",
        "render",
        proj.to_str().unwrap(),
        "-o",
        a.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // B：--font 文件参数载入 JellyPop → 键帽文字出现
    let b = root.join("b.png");
    let out = run(&[
        "preview",
        "render",
        proj.to_str().unwrap(),
        "--font",
        font.to_str().unwrap(),
        "-o",
        b.to_str().unwrap(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    assert_ne!(
        std::fs::read(&a).unwrap(),
        std::fs::read(&b).unwrap(),
        "--font 文件应载入（否则两图一致）"
    );
}

/// validate 资源引用报告：piano 工程缺一个 sound 文件 → missing 提示。
#[test]
fn validate_resource_refs() {
    let root = tmp_root("res");
    let dir = root.join("res");
    let out = run(&["template", "use", "piano", dir.to_str().unwrap()]);
    assert!(out.status.success());
    // 删除一个被引用资源
    std::fs::remove_file(dir.join("sounds/piano/c4.ogg")).unwrap();

    let out = run(&["--json", "resource", "list", dir.to_str().unwrap()]);
    assert!(out.status.success());
    let data = json_of(&out);
    let missing = data["missing"].as_array().unwrap();
    assert!(!missing.is_empty(), "应报告缺失");
    assert!(missing.iter().any(|m| m["path"] == "sounds/piano/c4.ogg"));
}
