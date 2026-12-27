//! `project` 子命令：init / import / info / save / format / set-version /
//! save-as / rename / duplicate / delete / reset-template。
//!
//! 工程模型：`<dir>/.ximecgen/project.toml`（schemaVersion/target/custom）+
//! `<dir>/xime.custom.yaml`（增量配置，与基座合并）。生命周期操作走
//! `xime-workspace::session`（与桌面共用）。

use std::path::{Path, PathBuf};

use clap::Subcommand;
use serde_json::json;
use xime_config_core::parser;
use xime_versions::Catalog;
use xime_workspace::session::{ProjectSession, SaveMode, SessionError};

use crate::{CliError, Output};

/// 工程元数据（`.ximecgen/project.toml`；与桌面共享类型，序列化键
/// `schemaVersion`，读时兼容旧文件小写 `schema_version`）。
pub use xime_workspace::session::ProjectMeta;

/// [`SessionError`] → [`CliError`]（code/path/hint 映射；各命令族共用）。
pub(crate) fn session_err(e: SessionError) -> CliError {
    match e {
        SessionError::Io { path, message } => {
            if Path::new(&path).exists() {
                CliError::new("io", format!("{path}: {message}")).with_path(path)
            } else {
                // 路径不存在（如 open 非工程目录）→ not-found（退出码 3）
                CliError::not_found(format!("{path}: {message}")).with_path(path)
            }
        }
        SessionError::Meta(m) => CliError::new("project", m),
        SessionError::Parse(m) => CliError::new("parse", m),
        SessionError::Validate { errors, warnings } => {
            CliError::new("validate", format!("校验失败（errors {}）", errors.len()))
                .with_hint("修正后再 save；errors 明细见 yaml validate --json")
                .with_data(json!({
                    "valid": false,
                    "errors": errors,
                    "warnings": warnings,
                }))
        }
        SessionError::NotFound(m) => CliError::not_found(m),
    }
}

/// 已加载工程。
pub struct Project {
    pub dir: PathBuf,
    pub meta: ProjectMeta,
    pub custom_path: PathBuf,
}

impl Project {
    pub fn custom_text(&self) -> Result<String, CliError> {
        std::fs::read_to_string(&self.custom_path)
            .map_err(|e| CliError::not_found(format!("{}: {e}", self.custom_path.display())))
    }
    pub fn custom_value(&self) -> Result<serde_json::Value, CliError> {
        let text = self.custom_text()?;
        parser::yaml_to_value(&text)
            .map_err(|e| CliError::new("parse", format!("{}: {e}", self.custom_path.display())))
    }
}

/// 从参数解析工程（目录含 `.ximecgen/project.toml`）。
pub fn load_project(dir: &str) -> Result<Project, CliError> {
    let base = Path::new(dir);
    let meta_path = base.join(".ximecgen/project.toml");
    let text = std::fs::read_to_string(&meta_path).map_err(|e| {
        CliError::not_found(format!("{}: {e}", meta_path.display())).with_hint(
            "目录需含 .ximecgen/project.toml（project init 创建），或直接传 yaml 文件路径",
        )
    })?;
    let meta: ProjectMeta = toml::from_str(&text)
        .map_err(|e| CliError::new("project", format!("project.toml: {e}")))?;
    Ok(Project {
        dir: base.to_path_buf(),
        custom_path: base.join(&meta.custom),
        meta,
    })
}

/// 工程解析目标：目录（工程）或文件（独立 custom）。
#[allow(dead_code)]
pub enum Target {
    Project(Project),
    File {
        path: PathBuf,
        target_version: Option<String>,
    },
    Stdin {
        target_version: Option<String>,
    },
}

impl Target {
    pub fn custom_value(&self) -> Result<serde_json::Value, CliError> {
        match self {
            Target::Project(p) => p.custom_value(),
            Target::File { path, .. } => {
                let text = std::fs::read_to_string(path)
                    .map_err(|e| CliError::not_found(format!("{}: {e}", path.display())))?;
                parser::yaml_to_value(&text)
                    .map_err(|e| CliError::new("parse", format!("{}: {e}", path.display())))
            }
            Target::Stdin { .. } => {
                let text = crate::read_source("-")?;
                parser::yaml_to_value(&text).map_err(|e| CliError::new("parse", format!("{e}")))
            }
        }
    }
    /// 目标版本（工程 meta ?: 显式覆盖）。
    pub fn target_version(&self, override_: Option<&str>) -> Option<String> {
        override_.map(str::to_string).or_else(|| match self {
            Target::Project(p) => Some(p.meta.target.clone()),
            _ => None,
        })
    }
}

/// 解析目标参数：`-` / 目录 / 文件。
pub fn resolve_target(arg: &str, override_version: Option<&str>) -> Result<Target, CliError> {
    if arg == "-" {
        return Ok(Target::Stdin {
            target_version: override_version.map(str::to_string),
        });
    }
    let path = Path::new(arg);
    if path.is_dir() {
        return Ok(Target::Project(load_project(arg)?));
    }
    if path.is_file() {
        return Ok(Target::File {
            path: path.to_path_buf(),
            target_version: override_version.map(str::to_string),
        });
    }
    // 目录存在性未知：按工程试，失败按文件试
    if load_project(arg).is_ok() {
        return Ok(Target::Project(load_project(arg)?));
    }
    Err(CliError::not_found(format!(
        "{arg} 不存在（既非工程目录也非文件）"
    )))
}

/// 初始 custom 骨架。
fn skeleton_custom(target: &str) -> serde_json::Value {
    json!({
        "metadata": {
            "app_name": "Xime",
            "app_version": format!(">={}", target.split('.').take(2).collect::<Vec<_>>().join(".")),
            "generator": "ximecgen",
        },
    })
}

#[derive(Subcommand)]
pub enum ProjectCommand {
    /// 初始化工程（.ximecgen/project.toml + xime.custom.yaml）
    Init {
        /// 工程目录（缺省当前目录）
        #[arg(default_value = ".")]
        dir: String,
        /// 目标版本（缺省目录 latest）
        #[arg(long)]
        target: Option<String>,
        /// 已存在 xime.custom.yaml 时不覆盖
        #[arg(long)]
        no_clobber: bool,
    },
    /// 导入已有 custom yaml 到工程
    Import {
        /// 工程目录
        dir: String,
        /// custom yaml 文件（或 `-` stdin）
        file: String,
        /// 原子写
        #[arg(long)]
        atomic: bool,
    },
    /// 工程信息
    Info {
        /// 工程目录
        #[arg(default_value = ".")]
        dir: String,
    },
    /// 设置目标版本
    SetVersion {
        /// 工程目录
        #[arg(default_value = ".")]
        dir: String,
        /// 目标版本
        version: String,
    },
    /// 规范化 custom（去注释、规范缩进）并写回
    Format {
        /// 工程目录
        #[arg(default_value = ".")]
        dir: String,
    },
    /// 校验并写回 custom（规范化输出；校验失败不写）
    Save {
        /// 工程目录
        #[arg(default_value = ".")]
        dir: String,
    },
    /// 重置为模板（丢弃编辑，恢复 project.toml 记录的模板）
    ResetTemplate {
        /// 工程目录
        #[arg(default_value = ".")]
        dir: String,
        /// 确认重置（非交互必带）
        #[arg(long)]
        yes: bool,
    },
    /// 另存为（配置 + 白名单资源 + 元数据拷贝到新目录）
    SaveAs {
        /// 源工程目录
        from: String,
        /// 目标目录
        to: String,
    },
    /// 重命名工程（目录改名；同父目录下）
    Rename {
        /// 工程目录
        dir: String,
        /// 新名称
        #[arg(long)]
        name: String,
    },
    /// 复制工程（配置 + 资源 + 元数据；排除 .ximecgen/history）
    Duplicate {
        /// 源工程目录
        from: String,
        /// 目标目录
        to: String,
    },
    /// 删除工程（破坏性需 --yes）
    Delete {
        /// 工程目录
        dir: String,
        /// 确认删除（非交互必带）
        #[arg(long)]
        yes: bool,
    },
}

pub fn run(command: ProjectCommand) -> Result<Output, CliError> {
    match command {
        ProjectCommand::Init {
            dir,
            target,
            no_clobber,
        } => {
            let catalog = Catalog::builtin();
            let resolved_target = target
                .or_else(|| catalog.latest_version().map(|v| v.version.clone()))
                .ok_or_else(|| CliError::new("version", "目录无版本条目"))?;
            let resolved_target = xime_versions::normalize_version(&resolved_target);
            let base = Path::new(&dir);
            let meta_dir = base.join(".ximecgen");
            std::fs::create_dir_all(&meta_dir)
                .map_err(|e| CliError::new("io", format!("{}: {e}", meta_dir.display())))?;
            let meta = ProjectMeta {
                schema_version: "ximecgen.project/1".into(),
                target: resolved_target.clone(),
                custom: "xime.custom.yaml".into(),
                template: None,
                created: Some(now_iso()),
            };
            let toml_text = toml::to_string_pretty(&meta)
                .map_err(|e| CliError::new("project", format!("{e}")))?;
            let meta_path = meta_dir.join("project.toml");
            std::fs::write(&meta_path, toml_text)
                .map_err(|e| CliError::new("io", format!("{}: {e}", meta_path.display())))?;
            let custom_path = base.join(&meta.custom);
            if !(no_clobber && custom_path.exists()) {
                let skeleton = skeleton_custom(&resolved_target);
                let yaml = parser::value_to_yaml(&skeleton)
                    .map_err(|e| CliError::new("parse", format!("{e}")))?;
                std::fs::write(&custom_path, yaml)
                    .map_err(|e| CliError::new("io", format!("{}: {e}", custom_path.display())))?;
            }
            Ok(Output {
                data: json!({
                    "dir": dir,
                    "target": resolved_target,
                    "meta": meta_path.display().to_string(),
                    "custom": custom_path.display().to_string(),
                }),
                text: format!("工程初始化于 {dir}（目标 {resolved_target}）"),
            })
        }
        ProjectCommand::Import { dir, file, atomic } => {
            let project = load_project(&dir)?;
            let text = crate::read_source(&file)?;
            // 校验可解析
            parser::yaml_to_value(&text)
                .map_err(|e| CliError::new("parse", format!("导入校验失败: {e}")))?;
            let custom_path = project.custom_path.display().to_string();
            crate::write_output(Some(&custom_path), &text, atomic)?;
            Ok(Output {
                data: json!({ "dir": dir, "custom": project.custom_path.display().to_string() }),
                text: format!("已导入 {file} → {}", project.custom_path.display()),
            })
        }
        ProjectCommand::Info { dir } => {
            let project = load_project(&dir)?;
            let catalog = Catalog::builtin();
            let base = catalog
                .resolve_base(&project.meta.target, None)
                .map_err(|e| CliError::new("version", format!("{e}")))?;
            let value = project.custom_value().unwrap_or(serde_json::Value::Null);
            let mut paths = Vec::new();
            xime_versions::collect_key_paths(&value, "", &mut paths);
            let paths: usize = paths.iter().filter(|p| !p.is_empty()).count();
            Ok(Output {
                data: json!({
                    "dir": project.dir.display().to_string(),
                    "meta": project.meta,
                    "custom_exists": project.custom_path.exists(),
                    "key_paths": paths,
                    "base": {
                        "snapshot_version": base.as_ref().map(|b| b.snapshot_version.clone()),
                        "approximated": base.as_ref().map(|b| {
                            b.snapshot_version != xime_versions::normalize_version(&project.meta.target)
                        }),
                    },
                }),
                text: format!(
                    "工程 {}（目标 {}，custom {} 键路径，基座快照 {}）",
                    project.dir.display(),
                    project.meta.target,
                    paths,
                    base.map(|b| b.snapshot_version)
                        .unwrap_or_else(|| "内置".into())
                ),
            })
        }
        ProjectCommand::SetVersion { dir, version } => {
            let mut project = load_project(&dir)?;
            let normalized = xime_versions::normalize_version(&version);
            let catalog = Catalog::builtin();
            let resolve = catalog.resolve(&normalized);
            project.meta.target = normalized.clone();
            let toml_text = toml::to_string_pretty(&project.meta)
                .map_err(|e| CliError::new("project", format!("{e}")))?;
            let meta_path = project.dir.join(".ximecgen/project.toml");
            std::fs::write(&meta_path, toml_text)
                .map_err(|e| CliError::new("io", format!("{}: {e}", meta_path.display())))?;
            let approx = resolve.approximated_from.is_some();
            Ok(Output {
                data: json!({
                    "dir": dir,
                    "target": normalized,
                    "resolved_entry": resolve.entry.map(|e| e.version),
                    "approximated_from": resolve.approximated_from,
                }),
                text: format!(
                    "目标版本 → {normalized}{}",
                    if approx { "（近似命中）" } else { "" }
                ),
            })
        }
        ProjectCommand::Format { dir } => save_or_format(&dir, SaveMode::Format),
        ProjectCommand::Save { dir } => save_or_format(&dir, SaveMode::Checked),
        ProjectCommand::ResetTemplate { dir, yes } => {
            let project = load_project(&dir)?;
            let template_id = project.meta.template.clone().ok_or_else(|| {
                CliError::new("project", format!("{dir} 非模板派生工程"))
                    .with_hint("无 project.toml.template 记录（template use / import 派生）")
            })?;
            if !yes {
                return Err(CliError::new(
                    "usage",
                    "重置为模板将丢弃编辑，需 --yes 确认（非交互）",
                ));
            }
            let files = crate::template_cmds::resolve_files(&template_id)?;
            // 配置恢复（原样）
            std::fs::write(&project.custom_path, &files.config_text).map_err(|e| {
                CliError::new("io", format!("{}: {e}", project.custom_path.display()))
            })?;
            // 资源恢复（白名单覆盖写；模板无的资源不删——多余走 resource remove）
            let prefix = format!("{}/", files.template.id);
            let mut restored = 0usize;
            for (rel, bytes) in &files.assets {
                let rel_dst = rel.strip_prefix(&prefix).unwrap_or(rel);
                let dst = project.dir.join(rel_dst);
                if let Some(parent) = dst.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| CliError::new("io", format!("{}: {e}", parent.display())))?;
                }
                std::fs::write(&dst, bytes)
                    .map_err(|e| CliError::new("io", format!("{}: {e}", dst.display())))?;
                restored += 1;
            }
            Ok(Output {
                data: json!({
                    "dir": dir,
                    "template": template_id,
                    "assetsRestored": restored,
                }),
                text: format!("已重置为模板 {template_id}（资源 {restored}）"),
            })
        }
        ProjectCommand::SaveAs { from, to } => {
            let session = ProjectSession::open(Path::new(&from)).map_err(session_err)?;
            session.save_as(Path::new(&to)).map_err(session_err)?;
            Ok(Output {
                data: json!({ "from": from, "to": to }),
                text: format!("已另存 {from} → {to}"),
            })
        }
        ProjectCommand::Rename { dir, name } => {
            let base = Path::new(&dir);
            let new = base.parent().unwrap_or_else(|| Path::new(".")).join(&name);
            let new = xime_workspace::session::rename(base, &new).map_err(session_err)?;
            Ok(Output {
                data: json!({
                    "from": dir,
                    "to": new.display().to_string(),
                }),
                text: format!("已重命名 {dir} → {}", new.display()),
            })
        }
        ProjectCommand::Duplicate { from, to } => {
            xime_workspace::session::duplicate(Path::new(&from), Path::new(&to))
                .map_err(session_err)?;
            Ok(Output {
                data: json!({ "from": from, "to": to }),
                text: format!("已复制 {from} → {to}"),
            })
        }
        ProjectCommand::Delete { dir, yes } => {
            if !yes {
                return Err(CliError::new(
                    "usage",
                    "删除工程为破坏性操作，需 --yes 确认（非交互）",
                ));
            }
            xime_workspace::session::delete(Path::new(&dir)).map_err(session_err)?;
            Ok(Output {
                data: json!({ "dir": dir, "removed": true }),
                text: format!("已删除工程 {dir}"),
            })
        }
    }
}

fn save_or_format(dir: &str, mode: SaveMode) -> Result<Output, CliError> {
    let session = ProjectSession::open(Path::new(dir)).map_err(session_err)?;
    let report = session.save(mode).map_err(session_err)?;
    Ok(Output {
        data: json!({
            "dir": dir,
            "path": report.path,
            "bytes": report.bytes,
            "mode": match mode {
                SaveMode::Checked => "save",
                SaveMode::Format => "format",
                SaveMode::Raw => "save",
            },
        }),
        text: format!(
            "已{} {}（{} 字节）",
            if mode == SaveMode::Format {
                "格式化"
            } else {
                "保存"
            },
            report.path,
            report.bytes
        ),
    })
}

pub(crate) fn now_iso() -> String {
    // 无 chrono 依赖：UTC 时间戳（秒级，Howard Hinnant civil 日期）
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// 天数 → civil 日期（Howard Hinnant 算法）。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}
