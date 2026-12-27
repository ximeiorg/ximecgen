//! `resource` 子命令：list / add / remove / replace（TODO 3.3 资源管理）。
//!
//! 模型：工程白名单目录（`sounds/ themes/ fonts/`）+ 配置引用校验
//! （`xime-layouts::assets`）。`add` 接受文件/目录/zip 资源包（扩展名推断
//! 目标目录，`--as` 显式；目标已存在需 `--overwrite`）；`remove` 按工程相对
//! 路径删（`--yes` 确认）；`replace` = 目标覆盖/清空 + 来源落位（共用收集实现）。

use std::path::Path;

use clap::Subcommand;
use serde_json::{json, Value};
use xime_layouts::{asset_ext_allowed, check_resources, looks_like_xly, unpack_xly, XlyLimits};

use crate::project_cmds::load_project;
use crate::{CliError, Output};

#[derive(Subcommand)]
pub enum ResourceCommand {
    /// 资源清单 + 引用校验（缺失/未引用/越界）
    List {
        /// 工程目录
        #[arg(default_value = ".")]
        dir: String,
    },
    /// 添加资源（文件/目录/zip 资源包；扩展名推断目标目录）
    Add {
        /// 工程目录
        dir: String,
        /// 资源来源（文件/目录/zip/xly，可多个）
        sources: Vec<String>,
        /// 显式目标目录（缺省按扩展名推断）
        #[arg(long)]
        r#as: Option<String>,
        /// 目标已存在时覆盖（缺省拒绝并报告）
        #[arg(long)]
        overwrite: bool,
        /// 只报告不落盘
        #[arg(long)]
        dry_run: bool,
    },
    /// 删除资源（工程相对路径或顶层目录名；--yes 确认）
    Remove {
        /// 工程目录
        dir: String,
        /// 资源路径（sounds/a.ogg）或目录名（themes）
        names: Vec<String>,
        /// 确认删除
        #[arg(long)]
        yes: bool,
    },
    /// 替换资源（目标 = 现有工程相对路径；文件目标要求来源恰一个文件，
    /// 目录目标先清目录再按来源相对路径落位；zip/xly 条目剥白名单前缀）
    Replace {
        /// 工程目录
        dir: String,
        /// 目标资源路径（sounds/a.ogg 文件或 themes/x 目录）
        target: String,
        /// 来源（文件/目录/zip/xly）
        source: String,
        /// 只报告不落盘
        #[arg(long)]
        dry_run: bool,
        /// 确认替换（目标会被覆盖/清空）
        #[arg(long)]
        yes: bool,
    },
}

pub fn run(command: ResourceCommand) -> Result<Output, CliError> {
    match command {
        ResourceCommand::List { dir } => {
            let project = load_project(&dir)?;
            let custom = project.custom_value().unwrap_or(Value::Null);
            let report = check_resources(&project.dir, &custom);
            let missing: usize = report.missing.len();
            let unreferenced: usize = report.unreferenced.len();
            Ok(Output {
                data: json!(report),
                text: format!(
                    "资源 {}（{} bytes）；引用 {}；缺失 {missing}；未引用 {unreferenced}；越界 {}",
                    report.assets.len(),
                    report.total_bytes,
                    report.refs.len(),
                    report.invalid.len()
                ),
            })
        }
        ResourceCommand::Add {
            dir,
            sources,
            r#as,
            overwrite,
            dry_run,
        } => {
            if sources.is_empty() {
                return Err(CliError::new("usage", "至少一个资源来源"));
            }
            load_project(&dir)?; // 工程校验（目录存在 + project.toml）
            let base = Path::new(&dir);
            let mut added = Vec::new();
            let mut rejected = Vec::new();
            for source in &sources {
                collect_source(
                    Path::new(source),
                    r#as.as_deref(),
                    overwrite,
                    base,
                    dry_run,
                    &mut added,
                    &mut rejected,
                )?;
            }
            Ok(Output {
                data: json!({
                    "dir": dir,
                    "dryRun": dry_run,
                    "overwrite": overwrite,
                    "added": added,
                    "rejected": rejected,
                }),
                text: format!(
                    "{}{}（{} 项，拒绝 {}）",
                    if dry_run {
                        "将添加资源"
                    } else {
                        "已添加资源"
                    },
                    dir,
                    added.len(),
                    rejected.len()
                ),
            })
        }
        ResourceCommand::Remove { dir, names, yes } => {
            let project = load_project(&dir)?;
            if names.is_empty() {
                return Err(CliError::new("usage", "至少一个资源名"));
            }
            if !yes {
                return Err(CliError::new("usage", "删除需 --yes 确认（非交互）"));
            }
            let mut removed = Vec::new();
            let mut missing = Vec::new();
            for name in &names {
                // 路径范围：工程内白名单目录、无穿越
                if !asset_ext_allowed_or_dir(name) {
                    missing.push(json!({ "name": name, "why": "非白名单路径" }));
                    continue;
                }
                let target = project.dir.join(name);
                if target.is_dir() {
                    std::fs::remove_dir_all(&target)
                        .map_err(|e| CliError::new("io", format!("{}: {e}", target.display())))?;
                    removed.push(json!({ "name": name, "kind": "dir" }));
                } else if target.is_file() {
                    std::fs::remove_file(&target)
                        .map_err(|e| CliError::new("io", format!("{}: {e}", target.display())))?;
                    removed.push(json!({ "name": name, "kind": "file" }));
                } else {
                    missing.push(json!({ "name": name, "why": "不存在" }));
                }
            }
            Ok(Output {
                data: json!({ "dir": dir, "removed": removed, "missing": missing }),
                text: format!("已删除 {} 项，缺失 {}", removed.len(), missing.len()),
            })
        }
        ResourceCommand::Replace {
            dir,
            target,
            source,
            dry_run,
            yes,
        } => {
            let project = load_project(&dir)?;
            if !yes {
                return Err(CliError::new(
                    "usage",
                    "替换需 --yes 确认（目标会被覆盖/清空）",
                ));
            }
            if let Err(why) = asset_range(&target) {
                return Err(CliError::new(
                    "usage",
                    format!("目标路径非法（{why}）：{target}"),
                ));
            }
            let target_path = project.dir.join(&target);
            if !target_path.exists() {
                return Err(CliError::not_found(format!("目标资源不存在：{target}")));
            }
            let target_is_dir = target_path.is_dir();
            let (files, mut rejected) = source_files(Path::new(&source))?;
            if files.is_empty() {
                return Err(CliError::new("usage", format!("来源未产出文件：{source}")));
            }

            let mut replaced = Vec::new();
            if target_is_dir {
                // 目录替换：清空目标 → 来源文件按相对路径落位（剥白名单前缀）
                if !dry_run {
                    std::fs::remove_dir_all(&target_path).map_err(|e| {
                        CliError::new("io", format!("{}: {e}", target_path.display()))
                    })?;
                }
                for (rel, bytes) in &files {
                    let tail = strip_asset_top(rel);
                    let dest_rel = format!("{target}/{tail}");
                    if let Err(why) = asset_range(&dest_rel) {
                        rejected
                            .push(json!({ "path": rel, "why": format!("目标落位非法（{why}）") }));
                        continue;
                    }
                    replaced.push(json!({ "from": rel, "to": dest_rel, "bytes": bytes.len() }));
                    if dry_run {
                        continue;
                    }
                    let dst = project.dir.join(&dest_rel);
                    if let Some(parent) = dst.parent() {
                        std::fs::create_dir_all(parent).map_err(|e| {
                            CliError::new("io", format!("{}: {e}", parent.display()))
                        })?;
                    }
                    std::fs::write(&dst, bytes)
                        .map_err(|e| CliError::new("io", format!("{}: {e}", dst.display())))?;
                }
            } else {
                // 文件替换（与桌面 replace_asset 同语义）：来源恰一个文件 → 覆盖写目标
                if files.len() != 1 {
                    return Err(CliError::new(
                        "usage",
                        format!(
                            "目标 {target} 是文件，来源产出 {} 项（应恰 1 个文件或指向单文件）",
                            files.len()
                        ),
                    ));
                }
                let (rel, bytes) = &files[0];
                replaced.push(json!({ "from": rel, "to": target, "bytes": bytes.len() }));
                if !dry_run {
                    std::fs::write(&target_path, bytes).map_err(|e| {
                        CliError::new("io", format!("{}: {e}", target_path.display()))
                    })?;
                }
            }
            Ok(Output {
                data: json!({
                    "dir": dir,
                    "target": target,
                    "kind": if target_is_dir { "dir" } else { "file" },
                    "dryRun": dry_run,
                    "cleared": target_is_dir && !dry_run,
                    "replaced": replaced,
                    "rejected": rejected,
                }),
                text: format!(
                    "{}{target}（{} 项，拒绝 {}）",
                    if dry_run {
                        "将替换资源"
                    } else {
                        "已替换资源"
                    },
                    replaced.len(),
                    rejected.len()
                ),
            })
        }
    }
}

/// remove 路径范围校验：白名单顶层目录下的相对路径。
fn asset_ext_allowed_or_dir(name: &str) -> bool {
    if name.starts_with('/') || name.contains('\\') {
        return false;
    }
    let mut segs = name.split('/').filter(|s| !s.is_empty());
    let top = segs.next().unwrap_or("");
    if !matches!(top, "sounds" | "themes" | "fonts") {
        return false;
    }
    !segs.any(|s| s == ".." || s == ".")
}

/// 来源收集：文件/目录/zip → (rel, bytes) 列表 + rejected（不落盘）。
/// `add`（经 `place` 落位）与 `replace`（直接落位）共用。
type SourceFiles = Vec<(String, Vec<u8>)>;

fn source_files(source: &Path) -> Result<(SourceFiles, Vec<Value>), CliError> {
    if !source.exists() {
        return Err(CliError::not_found(format!("{} 不存在", source.display())));
    }
    let mut files = Vec::new();
    let mut rejected = Vec::new();
    if source.is_file() {
        let name = source
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        // zip / xly 资源包
        let bytes = std::fs::read(source)
            .map_err(|e| CliError::new("io", format!("{}: {e}", source.display())))?;
        if looks_like_xly(&bytes) {
            let contents = unpack_xly(&bytes, &XlyLimits::default())
                .map_err(|e| CliError::new("xly", format!("{}: {e}", source.display())))?;
            for asset in contents.assets {
                files.push((asset.path, asset.bytes));
            }
            for (path, reason) in contents.skipped {
                rejected.push(json!({ "path": path, "why": format!("{reason}（已跳过）") }));
            }
        } else {
            files.push((name, bytes));
        }
    } else {
        // 目录：递归收集（保留 source 内相对路径）
        walk_files(source, source, &mut files)?;
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok((files, rejected))
}

/// 目录来源递归（保留 source 内相对路径；层级排序保证确定性）。
fn walk_files(root: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<(), CliError> {
    let entries = std::fs::read_dir(dir)
        .map_err(|e| CliError::new("io", format!("{}: {e}", dir.display())))?;
    let mut names: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    names.sort();
    for path in names {
        if path.is_dir() {
            walk_files(root, &path, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let bytes = std::fs::read(&path)
                .map_err(|e| CliError::new("io", format!("{}: {e}", path.display())))?;
            out.push((rel, bytes));
        }
    }
    Ok(())
}

/// 剥白名单顶层目录前缀（`sounds/` `themes/` `fonts/`；zip/xly 条目约定带前缀）。
fn strip_asset_top(rel: &str) -> &str {
    rel.strip_prefix("sounds/")
        .or_else(|| rel.strip_prefix("themes/"))
        .or_else(|| rel.strip_prefix("fonts/"))
        .unwrap_or(rel)
}

/// 来源收集 + 落位（`resource add` 主体）。
fn collect_source(
    source: &Path,
    r#as: Option<&str>,
    overwrite: bool,
    base: &Path,
    dry_run: bool,
    added: &mut Vec<Value>,
    rejected: &mut Vec<Value>,
) -> Result<(), CliError> {
    let (files, mut source_rejected) = source_files(source)?;
    rejected.append(&mut source_rejected);
    for (rel, bytes) in &files {
        place(base, rel, bytes, r#as, overwrite, dry_run, added, rejected)?;
    }
    Ok(())
}

/// 落位：目标目录推断 + 白名单校验 + 已存在门禁 + 写入。
#[allow(clippy::too_many_arguments)]
fn place(
    base: &Path,
    rel: &str,
    bytes: &[u8],
    r#as: Option<&str>,
    overwrite: bool,
    dry_run: bool,
    added: &mut Vec<Value>,
    rejected: &mut Vec<Value>,
) -> Result<(), CliError> {
    // 目标目录（zip 内路径已带目录前缀；--as 覆盖）
    let dest_rel = match r#as {
        Some(kind) => {
            if !matches!(kind, "sounds" | "fonts" | "themes") {
                rejected.push(json!({ "path": rel, "why": format!("--as 未知目录 {kind}") }));
                return Ok(());
            }
            // zip 内已带 sounds/ 等前缀时不重复
            let tail = strip_asset_top(rel);
            format!("{kind}/{tail}")
        }
        None => {
            // 扩展名 → 目录（zip 内路径已带前缀则保留）
            let ext = rel.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            let dir = if xime_layouts::xly::ext::THEMES.contains(&ext.as_str()) {
                "themes"
            } else if xime_layouts::xly::ext::FONTS.contains(&ext.as_str()) {
                "fonts"
            } else if xime_layouts::xly::ext::SOUNDS.contains(&ext.as_str()) {
                "sounds"
            } else {
                rejected.push(json!({ "path": rel, "why": "未知扩展名（--as 指定目标目录）" }));
                return Ok(());
            };
            let top = rel.split('/').next().unwrap_or("");
            if matches!(top, "sounds" | "themes" | "fonts") {
                rel.to_string()
            } else {
                format!("{dir}/{rel}")
            }
        }
    };
    // 白名单路径范围（两种模式都查）；扩展名校验仅推断模式（--as 是显式意图）
    if let Err(why) = asset_range(&dest_rel) {
        rejected.push(json!({ "path": rel, "why": why }));
        return Ok(());
    }
    if r#as.is_none() {
        if let Err(e) = asset_ext_allowed(&dest_rel) {
            rejected.push(json!({ "path": rel, "why": e }));
            return Ok(());
        }
    }
    // 已存在门禁：缺省拒绝（--overwrite 覆盖 / resource replace 显式替换）
    let dst = base.join(&dest_rel);
    let existed = dst.exists();
    if existed && !overwrite {
        rejected.push(json!({
            "path": rel,
            "why": "目标已存在（--overwrite 覆盖，或 resource replace 显式替换）",
        }));
        return Ok(());
    }
    added.push(json!({
        "from": rel,
        "to": dest_rel,
        "bytes": bytes.len(),
        "overwritten": existed,
    }));
    if dry_run {
        return Ok(());
    }
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| CliError::new("io", format!("{}: {e}", parent.display())))?;
    }
    std::fs::write(&dst, bytes)
        .map_err(|e| CliError::new("io", format!("{}: {e}", dst.display())))?;
    Ok(())
}

/// 目标路径范围（白名单目录、无穿越）。
fn asset_range(rel: &str) -> Result<(), String> {
    if rel.starts_with('/') || rel.contains('\\') {
        return Err("绝对路径".into());
    }
    let segs: Vec<_> = rel.split('/').collect();
    if !matches!(segs[0], "sounds" | "themes" | "fonts") {
        return Err(format!("非白名单目录 {}", segs[0]));
    }
    if segs.iter().any(|s| *s == ".." || s.is_empty()) {
        return Err(format!("路径穿越: {rel}"));
    }
    Ok(())
}
