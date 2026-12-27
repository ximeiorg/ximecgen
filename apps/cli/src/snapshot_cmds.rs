//! `snapshot` 子命令：fixtures 快照与上游仓库的差异检查/同步
//! （计划 §3.11「snapshot、基座同步差异检查」）。
//!
//! 两种快照（SOURCE.json 的 `source.repo_local` 为默认上游）：
//! - `layouts`：`fixtures/xime-layouts/` ↔ xime-layouts 模板仓库
//!   （模板目录级 diff；`--sync` 拷贝 + 重生成 MANIFEST.json，
//!   排除 previews/、scripts/ 等开发工具）。
//! - `xime`：`fixtures/xime/` ↔ Xime 应用仓库
//!   （`base/xime.yaml` + `config_examples/` diff；`--sync` 拷贝 +
//!   更新 SOURCE.json 的 sha256/commit/synced_at）。
//!
//! 差异按 sha256 文件级比对；报告 added/removed/changed/unchanged。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use clap::Subcommand;
use serde_json::{json, Value};

use crate::{CliError, Output};

/// 模板快照排除项（开发工具/生成物，不随快照）。
const LAYOUTS_EXCLUDE_TOP: &[&str] = &["scripts", "previews", ".git", "__pycache__", ".github"];

#[derive(Subcommand)]
pub enum SnapshotCommand {
    /// 模板库快照差异/同步（fixtures/xime-layouts ↔ xime-layouts 仓库）
    Layouts {
        /// 上游仓库路径（缺省 SOURCE.json source.repo_local）
        #[arg(long)]
        source: Option<String>,
        /// 快照目录（缺省 fixtures/xime-layouts；测试覆盖用）
        #[arg(long)]
        dest: Option<String>,
        /// 同步：上游 → fixtures 并重生成 MANIFEST.json
        #[arg(long)]
        sync: bool,
    },
    /// 基座快照差异/同步（fixtures/xime ↔ Xime 应用仓库）
    Xime {
        /// 上游仓库路径（缺省 SOURCE.json source.repo_local）
        #[arg(long)]
        source: Option<String>,
        /// 快照目录（缺省 fixtures/xime；测试覆盖用）
        #[arg(long)]
        dest: Option<String>,
        /// 同步：上游 → fixtures 并更新 SOURCE.json 元数据
        #[arg(long)]
        sync: bool,
    },
}

pub fn run(command: SnapshotCommand) -> Result<Output, CliError> {
    match command {
        SnapshotCommand::Layouts { source, dest, sync } => run_layouts(source, dest, sync),
        SnapshotCommand::Xime { source, dest, sync } => run_xime(source, dest, sync),
    }
}

fn fixtures_root() -> PathBuf {
    // cargo 运行：CARGO_MANIFEST_DIR(apps/cli)/../../fixtures；安装后：./.
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let cand = manifest.join("../../fixtures");
    if cand.is_dir() {
        return cand.canonicalize().unwrap_or(cand);
    }
    PathBuf::from("fixtures")
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from("fixtures"))
}

/// --dest 覆盖（相对 fixtures 或绝对路径）。
fn resolve_dest(override_: Option<String>, sub: &str) -> PathBuf {
    match override_ {
        Some(d) => {
            let p = PathBuf::from(&d);
            if p.is_absolute() {
                p
            } else {
                fixtures_root().join(d)
            }
        }
        None => fixtures_root().join(sub),
    }
}

/// SOURCE.json → source.repo_local（~ 展开）。
fn repo_local(source_json: &Path) -> Result<PathBuf, CliError> {
    let text = std::fs::read_to_string(source_json)
        .map_err(|e| CliError::not_found(format!("{}: {e}", source_json.display())))?;
    let v: Value = serde_json::from_str(&text)
        .map_err(|e| CliError::new("parse", format!("SOURCE.json: {e}")))?;
    let raw = v["source"]["repo_local"]
        .as_str()
        .ok_or_else(|| CliError::new("parse", "SOURCE.json 缺 source.repo_local"))?;
    let expanded = if let Some(rest) = raw.strip_prefix("~/") {
        let home = std::env::var_os("HOME").ok_or_else(|| CliError::not_found("HOME 缺失"))?;
        PathBuf::from(home).join(rest)
    } else {
        PathBuf::from(raw)
    };
    if !expanded.is_dir() {
        return Err(CliError::not_found(format!(
            "上游仓库不存在: {}",
            expanded.display()
        )));
    }
    Ok(expanded)
}

/// 目录树文件清单（相对路径 → (sha256, bytes)，排除过滤）。
fn tree_files(root: &Path, exclude: &[&str]) -> Result<BTreeMap<String, (String, u64)>, CliError> {
    let mut out = BTreeMap::new();
    walk_tree(root, root, exclude, &mut out)?;
    Ok(out)
}

fn walk_tree(
    root: &Path,
    dir: &Path,
    exclude: &[&str],
    out: &mut BTreeMap<String, (String, u64)>,
) -> Result<(), CliError> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| CliError::new("io", format!("{}: {e}", dir.display())))?;
    let mut names: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    names.sort();
    for path in names {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if exclude.contains(&name.as_str()) {
            continue;
        }
        if path.is_dir() {
            walk_tree(root, &path, exclude, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let bytes = std::fs::read(&path)
                .map_err(|e| CliError::new("io", format!("{}: {e}", path.display())))?;
            out.insert(rel, (xime_layouts::sha256_hex(&bytes), bytes.len() as u64));
        }
    }
    Ok(())
}

/// 文件级 diff（旧 → 新）。
fn diff_files(
    old: &BTreeMap<String, (String, u64)>,
    new: &BTreeMap<String, (String, u64)>,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let added: Vec<String> = new
        .keys()
        .filter(|k| !old.contains_key(*k))
        .cloned()
        .collect();
    let removed: Vec<String> = old
        .keys()
        .filter(|k| !new.contains_key(*k))
        .cloned()
        .collect();
    let changed: Vec<String> = new
        .iter()
        .filter(|(k, v)| old.get(k.as_str()).is_some_and(|o| o != *v))
        .map(|(k, _)| k.clone())
        .collect();
    (added, removed, changed)
}

fn run_layouts(
    source: Option<String>,
    dest_override: Option<String>,
    sync: bool,
) -> Result<Output, CliError> {
    let dest = match dest_override {
        Some(d) => resolve_dest(Some(d), "xime-layouts"),
        None => fixtures_root().join("xime-layouts"),
    };
    let src = match source {
        Some(s) => {
            let p = PathBuf::from(s);
            if !p.is_dir() {
                return Err(CliError::not_found(format!(
                    "上游仓库不存在: {}",
                    p.display()
                )));
            }
            p
        }
        None => repo_local(&dest.join("SOURCE.json"))?,
    };

    // 上游模板目录（含 xime.custom.yaml 的顶层目录）
    let is_tpl = |p: &Path| p.join("xime.custom.yaml").is_file();
    let src_templates: Vec<String> = std::fs::read_dir(&src)
        .map_err(|e| CliError::new("io", format!("{}: {e}", src.display())))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && is_tpl(p))
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        .collect();
    let dst_templates: Vec<String> = std::fs::read_dir(&dest)
        .map_err(|e| CliError::new("io", format!("{}: {e}", dest.display())))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && is_tpl(p))
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        .collect();

    // 逐模板 diff（模板内排除 previews/ 与 .DS_Store；id 并集去重）
    let tpl_exclude = ["previews", ".DS_Store"];
    let mut per_template = Vec::new();
    let mut all_added = Vec::new();
    let mut all_removed = Vec::new();
    let mut all_changed = Vec::new();
    let mut ids: Vec<String> = src_templates.clone();
    let dst_new: Vec<String> = dst_templates
        .iter()
        .filter(|t| !ids.contains(t))
        .cloned()
        .collect();
    ids.extend(dst_new);
    for id in &ids {
        let src_dir = src.join(id);
        let dst_dir = dest.join(id);
        let new_files = if src_dir.is_dir() {
            tree_files(&src_dir, &tpl_exclude)?
        } else {
            BTreeMap::new()
        };
        let old_files = if dst_dir.is_dir() {
            tree_files(&dst_dir, &tpl_exclude)?
        } else {
            BTreeMap::new()
        };
        let (added, removed, changed) = diff_files(&old_files, &new_files);
        let status = if !src_dir.is_dir() {
            "removed"
        } else if !dst_dir.is_dir() {
            "added"
        } else if added.is_empty() && removed.is_empty() && changed.is_empty() {
            "unchanged"
        } else {
            "changed"
        };
        for f in &added {
            all_added.push(format!("{id}/{f}"));
        }
        for f in &removed {
            all_removed.push(format!("{id}/{f}"));
        }
        for f in &changed {
            all_changed.push(format!("{id}/{f}"));
        }
        per_template.push(json!({
            "id": id, "status": status,
            "files": new_files.len(),
            "added": added, "removed": removed, "changed": changed,
        }));
    }

    if sync && !all_added.is_empty()
        || sync && !all_removed.is_empty()
        || sync && !all_changed.is_empty()
    {
        // 同步：模板目录整体重拷（模板内排除 previews/）+ 重生成 MANIFEST
        for id in &src_templates {
            let src_dir = src.join(id);
            let dst_dir = dest.join(id);
            if dst_dir.exists() {
                std::fs::remove_dir_all(&dst_dir)
                    .map_err(|e| CliError::new("io", format!("{}: {e}", dst_dir.display())))?;
            }
            copy_tree(&src_dir, &dst_dir, &tpl_exclude)?;
        }
        // 上游移除的模板
        for entry in per_template.iter().filter(|t| t["status"] == "removed") {
            let id = entry["id"].as_str().unwrap();
            let _ = std::fs::remove_dir_all(dest.join(id));
        }
        // SOURCE.json 来源元数据随同步（先于 MANIFEST 写入，清单才能记到最终态）
        let sp = dest.join("SOURCE.json");
        if sp.is_file() {
            let mut sv: Value = serde_json::from_str(
                &std::fs::read_to_string(&sp)
                    .map_err(|e| CliError::new("io", format!("SOURCE.json: {e}")))?,
            )
            .map_err(|e| CliError::new("parse", format!("SOURCE.json: {e}")))?;
            if let Some(source_meta) = sv.get_mut("source").and_then(|s| s.as_object_mut()) {
                if let Some(commit) = git_head(&src) {
                    source_meta.insert("commit".into(), json!(commit));
                    if let Some(date) = git_commit_date(&src) {
                        source_meta.insert("commit_date".into(), json!(date));
                    }
                }
            }
            sv["templates"] = json!(src_templates);
            sv["synced_at"] = json!(today());
            std::fs::write(
                &sp,
                serde_json::to_string_pretty(&sv)
                    .map_err(|e| CliError::new("io", format!("{e}")))?,
            )
            .map_err(|e| CliError::new("io", format!("SOURCE.json: {e}")))?;
        }
        // 重生成 MANIFEST.json（模板目录全文件）；MANIFEST 不自记——
        // 否则自记条目永远落后一代，builtin::verify_manifest 会误报尺寸不符
        let manifest_files = tree_files(&dest, LAYOUTS_EXCLUDE_TOP)?
            .into_iter()
            .filter(|(rel, _)| rel != "MANIFEST.json")
            .collect::<BTreeMap<_, _>>();
        // 现有 MANIFEST 文件项格式为对象 {bytes, sha256}（builtin::verify_manifest 依赖）
        let files_json: serde_json::Map<String, Value> = manifest_files
            .into_iter()
            .map(|(rel, (sha, bytes))| (rel, json!({ "bytes": bytes, "sha256": sha })))
            .collect();
        let manifest = json!({
            "description": "Xime-layouts 模板快照；上游 README/LICENSE 与 previews/scripts 开发工具不随快照",
            "generated_at": today(),
            "upstream": "https://github.com/ximeiorg/xime-layouts",
            "templates": src_templates,
            "files": files_json,
        });
        std::fs::write(
            dest.join("MANIFEST.json"),
            serde_json::to_string_pretty(&manifest)
                .map_err(|e| CliError::new("io", format!("{e}")))?,
        )
        .map_err(|e| CliError::new("io", format!("MANIFEST.json: {e}")))?;
    }

    let dirty = !all_added.is_empty() || !all_removed.is_empty() || !all_changed.is_empty();
    Ok(Output {
        data: json!({
            "kind": "layouts",
            "source": src.display().to_string(),
            "dest": dest.display().to_string(),
            "templates": src_templates.len(),
            "inSync": !dirty,
            "synced": sync && dirty,
            "added": all_added,
            "removed": all_removed,
            "changed": all_changed,
            "perTemplate": per_template,
        }),
        text: if dirty {
            format!(
                "模板快照差异（{}）：+{} -{} ~{}{}",
                src.display(),
                all_added.len(),
                all_removed.len(),
                all_changed.len(),
                if sync && dirty {
                    "；已同步"
                } else {
                    "（--sync 同步）"
                }
            )
        } else {
            format!(
                "模板快照一致（{}，{} 模板）",
                src.display(),
                per_template.len()
            )
        },
    })
}

fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = secs / 86400;
    // 天数 → 公历日期（civil from days，Howard Hinnant 算法）
    let z = days + 719468;
    let era = z / 146097;
    let doe = z % 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// 目录树拷贝（排除过滤）。
fn copy_tree(src: &Path, dst: &Path, exclude: &[&str]) -> Result<(), CliError> {
    std::fs::create_dir_all(dst)
        .map_err(|e| CliError::new("io", format!("{}: {e}", dst.display())))?;
    let entries = std::fs::read_dir(src)
        .map_err(|e| CliError::new("io", format!("{}: {e}", src.display())))?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if exclude.contains(&name.as_str()) {
            continue;
        }
        let to = dst.join(&name);
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &to, exclude)?;
        } else {
            std::fs::copy(entry.path(), &to)
                .map_err(|e| CliError::new("io", format!("{}: {e}", to.display())))?;
        }
    }
    Ok(())
}

fn run_xime(
    source: Option<String>,
    dest_override: Option<String>,
    sync: bool,
) -> Result<Output, CliError> {
    let dest = match dest_override {
        Some(d) => resolve_dest(Some(d), "xime"),
        None => fixtures_root().join("xime"),
    };
    let src = match source {
        Some(s) => {
            let p = PathBuf::from(s);
            if !p.is_dir() {
                return Err(CliError::not_found(format!(
                    "上游仓库不存在: {}",
                    p.display()
                )));
            }
            p
        }
        None => repo_local(&dest.join("SOURCE.json"))?,
    };

    // base：upstream app/src/main/assets/xime.yaml ↔ base/xime.yaml
    let base_up = src.join("app/src/main/assets/xime.yaml");
    let base_local = dest.join("base/xime.yaml");
    let hash = |p: &Path| -> Option<(String, u64)> {
        std::fs::read(p)
            .ok()
            .map(|b| (xime_layouts::sha256_hex(&b), b.len() as u64))
    };
    let base_new = hash(&base_up)
        .ok_or_else(|| CliError::not_found(format!("上游基座缺失: {}", base_up.display())))?;
    let base_old = hash(&base_local);
    let base_in_sync = base_old.as_ref().is_some_and(|o| *o == base_new);

    // config_examples：docs/config_examples ↔ config_examples/
    let ex_up = src.join("docs/config_examples");
    let ex_local = dest.join("config_examples");
    let ex_exclude: &[&str] = &[".git", "__pycache__"];
    let ex_new = if ex_up.is_dir() {
        tree_files(&ex_up, ex_exclude)?
    } else {
        BTreeMap::new()
    };
    let ex_old = if ex_local.is_dir() {
        tree_files(&ex_local, ex_exclude)?
    } else {
        BTreeMap::new()
    };
    let (ex_added, ex_removed, ex_changed) = diff_files(&ex_old, &ex_new);

    if sync {
        // base 拷贝
        if !base_in_sync {
            std::fs::create_dir_all(dest.join("base"))
                .map_err(|e| CliError::new("io", format!("{e}")))?;
            std::fs::copy(&base_up, &base_local)
                .map_err(|e| CliError::new("io", format!("{e}")))?;
        }
        // config_examples 重拷
        if !ex_added.is_empty() || !ex_removed.is_empty() || !ex_changed.is_empty() {
            if ex_local.exists() {
                std::fs::remove_dir_all(&ex_local)
                    .map_err(|e| CliError::new("io", format!("{e}")))?;
            }
            copy_tree(&ex_up, &ex_local, ex_exclude)?;
        }
        // SOURCE.json 元数据更新（保留其余字段）
        if !base_in_sync || !ex_added.is_empty() || !ex_removed.is_empty() || !ex_changed.is_empty()
        {
            let mut sv: Value = serde_json::from_str(
                &std::fs::read_to_string(dest.join("SOURCE.json"))
                    .map_err(|e| CliError::new("io", format!("{e}")))?,
            )
            .map_err(|e| CliError::new("parse", format!("{e}")))?;
            if let Some(base) = sv.get_mut("base").and_then(|b| b.as_object_mut()) {
                base.insert("sha256".into(), json!(base_new.0));
                base.insert("synced_at".into(), json!(today()));
            }
            if let Some(source_meta) = sv.get_mut("source").and_then(|s| s.as_object_mut()) {
                if let Some(commit) = git_head(&src) {
                    source_meta.insert("commit".into(), json!(commit));
                }
            }
            std::fs::write(
                dest.join("SOURCE.json"),
                serde_json::to_string_pretty(&sv)
                    .map_err(|e| CliError::new("io", format!("{e}")))?,
            )
            .map_err(|e| CliError::new("io", format!("{e}")))?;
        }
    }

    let ex_dirty = !ex_added.is_empty() || !ex_removed.is_empty() || !ex_changed.is_empty();
    let dirty = !base_in_sync || ex_dirty;
    Ok(Output {
        data: json!({
            "kind": "xime",
            "source": src.display().to_string(),
            "dest": dest.display().to_string(),
            "base": {
                "inSync": base_in_sync,
                "upstream": base_up.display().to_string(),
                "sha256": base_new.0,
                "bytes": base_new.1,
                "localSha256": base_old.as_ref().map(|o| o.0.clone()),
            },
            "configExamples": {
                "inSync": !ex_dirty,
                "added": ex_added, "removed": ex_removed, "changed": ex_changed,
            },
            "inSync": !dirty,
            "synced": sync && dirty,
        }),
        text: if dirty {
            format!(
                "基座快照差异：base {}；config_examples +{} -{} ~{}{}",
                if base_in_sync { "一致" } else { "已变更" },
                ex_added.len(),
                ex_removed.len(),
                ex_changed.len(),
                if sync {
                    "；已同步"
                } else {
                    "（--sync 同步）"
                }
            )
        } else {
            format!("基座快照一致（{}）", src.display())
        },
    })
}

/// git HEAD commit（上游仓库为 git checkout 时）。
fn git_head(repo: &Path) -> Option<String> {
    let out = std::process::Command::new("git")
        .args(["-C", repo.to_str()?, "rev-parse", "HEAD"])
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        None
    }
}

/// git HEAD 提交日期（ISO 8601）。
fn git_commit_date(repo: &Path) -> Option<String> {
    let out = std::process::Command::new("git")
        .args(["-C", repo.to_str()?, "show", "-s", "--format=%cI", "HEAD"])
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        None
    }
}
