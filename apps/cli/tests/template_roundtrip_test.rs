//! 15 模板全遍历往返测试（阶段 3 验收）：
//! 每个模板 use → export yaml（规范化）→ import 再导入 → resolve 语义等价；
//! 含资源模板另走 `.xly` 往返核对资源清单。
//!
//! 单进程串行遍历（15 模板 × 子进程调用），断言逐模板报告。

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xcg"))
        .args(args)
        .output()
        .expect("spawn")
}

fn json_of(out: &Output) -> Value {
    serde_json::from_slice::<Value>(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "JSON 解析失败: {e}\n{}stdout: {}",
            e,
            String::from_utf8_lossy(&out.stdout)
        )
    })["data"]
        .clone()
}

/// 模板列表（id + 资源数）。
fn template_ids() -> Vec<(String, usize)> {
    let out = run(&["--json", "template", "list"]);
    assert!(out.status.success());
    let data = json_of(&out);
    data["templates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            (
                t["id"].as_str().unwrap().to_string(),
                t["assets"].as_u64().unwrap() as usize,
            )
        })
        .collect()
}

fn tmp_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ximecgen-roundtrip-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// resolve 输出（merge 后配置 Value）。
fn resolve_value(dir: &Path) -> Value {
    let out = run(&["--json", "doc", "resolve", dir.to_str().unwrap()]);
    assert!(
        out.status.success(),
        "resolve {}: {}",
        dir.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    json_of(&out)
}

/// 全遍历：15 模板 use → yaml export → import → resolve 等价。
#[test]
fn all_templates_yaml_roundtrip() {
    let root = tmp_root("yaml");
    let templates = template_ids();
    assert!(templates.len() >= 15, "{} 模板", templates.len());

    let mut failures = Vec::new();
    for (id, _assets) in &templates {
        let work = root.join(format!("{id}-work"));
        let reimport = root.join(format!("{id}-re"));

        // use → 工程
        let out = run(&["template", "use", id, work.to_str().unwrap()]);
        if !out.status.success() {
            failures.push(format!("{id}: use 失败"));
            continue;
        }

        // export yaml（规范化；工程含资源会被 needs-xly 拦截 → --force 放行单文件导出）
        let yaml_out = root.join(format!("{id}.yaml"));
        let out = run(&[
            "export",
            work.to_str().unwrap(),
            "--format",
            "yaml",
            "-o",
            yaml_out.to_str().unwrap(),
            "--force",
        ]);
        if !out.status.success() {
            failures.push(format!("{id}: export 失败"));
            continue;
        }

        // import 再导入
        let out = run(&[
            "import",
            yaml_out.to_str().unwrap(),
            reimport.to_str().unwrap(),
        ]);
        if !out.status.success() {
            failures.push(format!("{id}: import 失败"));
            continue;
        }

        // resolve 语义等价（模板工程 vs 再导入工程；同目标版本基座）
        let a = resolve_value(&work);
        let b = resolve_value(&reimport);
        if a != b {
            failures.push(format!("{id}: resolve 不一致"));
        }
    }
    assert!(
        failures.is_empty(),
        "往返失败 {} 项:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// 含资源模板 `.xly` 往返：资源清单与字节一致（全资源模板抽样：piano 33 项）。
#[test]
fn asset_templates_xly_roundtrip() {
    let root = tmp_root("xly");
    let templates = template_ids();
    let with_assets: Vec<(String, usize)> = templates.into_iter().filter(|(_, n)| *n > 0).collect();
    assert!(!with_assets.is_empty(), "应含资源模板");

    let mut failures = Vec::new();
    let mut checked = 0usize;
    for (id, asset_count) in &with_assets {
        let work = root.join(format!("{id}-work"));
        let reimport = root.join(format!("{id}-re"));

        run(&["template", "use", id, work.to_str().unwrap()]);
        let xly_path = root.join(format!("{id}.xly"));
        let out = run(&[
            "export",
            work.to_str().unwrap(),
            "--format",
            "xly",
            "-o",
            xly_path.to_str().unwrap(),
        ]);
        if !out.status.success() {
            failures.push(format!("{id}: export xly 失败"));
            continue;
        }
        let out = run(&[
            "import",
            xly_path.to_str().unwrap(),
            reimport.to_str().unwrap(),
        ]);
        if !out.status.success() {
            failures.push(format!("{id}: import 失败"));
            continue;
        }

        // 资源清单一致（数量 + 逐文件 sha256）
        let a = asset_hashes(&work);
        let b = asset_hashes(&reimport);
        if a != b {
            failures.push(format!(
                "{id}: 资源不一致（{} vs {} 文件）",
                a.len(),
                b.len()
            ));
            continue;
        }
        if a.len() != *asset_count {
            failures.push(format!("{id}: 资源数 {} != 清单 {asset_count}", a.len()));
            continue;
        }
        // resolve 等价
        if resolve_value(&work) != resolve_value(&reimport) {
            failures.push(format!("{id}: resolve 不一致"));
            continue;
        }
        checked += 1;
    }
    assert!(
        failures.is_empty(),
        "xly 往返失败（查 {checked}）:\n{}",
        failures.join("\n")
    );
    // 至少 piano（33 资源）被覆盖
    assert!(checked >= 1);
}

/// 工程白名单资源 → (相对路径, sha256)。
fn asset_hashes(root: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for sub in ["sounds", "themes", "fonts"] {
        let base = root.join(sub);
        if base.is_dir() {
            walk_hashes(&base, root, &mut out);
        }
    }
    out.sort();
    out
}

fn walk_hashes(dir: &Path, root: &Path, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_hashes(&path, root, out);
        } else {
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .to_string();
            let bytes = std::fs::read(&path).unwrap();
            let digest = format!("{:x}", {
                use sha2::{Digest, Sha256};
                let mut h = Sha256::new();
                h.update(&bytes);
                h.finalize()
            });
            out.push((rel, digest));
        }
    }
}
