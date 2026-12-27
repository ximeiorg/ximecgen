//! `template` 子命令：list / show / use（内置 Xime-layouts 快照，TODO 3.1）。
//!
//! `use` = 派生工作副本：`.ximecgen/project.toml`（记录 template 来源）+
//! 模板 `xime.custom.yaml` 原样拷入 + 白名单资源（`sounds/ themes/ fonts/`；
//! `images/` 预览图只进索引不拷入）。

use std::io::Read;
use std::path::Path;

use clap::Subcommand;
use serde_json::json;
use xime_layouts::{builtin::builtin_library, Template};
use xime_versions::Catalog;

use crate::collect_project_assets;
use crate::project_cmds::{load_project, ProjectMeta};
use crate::{CliError, Output};

#[derive(Subcommand)]
pub enum TemplateCommand {
    /// 模板列表（--target 时附兼容标记；含本地 store）
    List {
        /// 目标版本（标记每个模板的兼容性）
        #[arg(long)]
        target: Option<String>,
        /// 关键词过滤（id/标题/描述/标签，大小写不敏感子串）
        #[arg(long)]
        query: Option<String>,
    },
    /// 模板详情（兼容版本 / 覆盖范围 / 资源清单）
    Show {
        /// 模板 id
        id: String,
        /// 兼容判定目标版本（缺省目录 latest）
        #[arg(long)]
        target: Option<String>,
    },
    /// 从模板派生工作副本（工程 init + 配置 + 资源）
    /// 从模板派生工作副本；`--all` 批量派生全部模板到 <dir>/<id>/
    Use {
        /// 模板 id + 工程目录（--all 时仅根目录）
        args: Vec<String>,
        /// 目标版本（缺省目录 latest）
        #[arg(long)]
        target: Option<String>,
        /// 已有 xime.custom.yaml 时不覆盖
        #[arg(long)]
        no_clobber: bool,
        /// 全部模板批量派生（批量准备 fixtures）
        #[arg(long)]
        all: bool,
    },
    /// 工程另存为本地模板（本地 store）
    SaveAs {
        /// 新模板 id
        id: String,
        /// 工程目录
        dir: String,
        /// 标题（缺省 id）
        #[arg(long)]
        title: Option<String>,
        /// 描述
        #[arg(long)]
        description: Option<String>,
    },
    /// 远端索引同步（$XIMECGEN_HOME/template_index.yaml 缓存；--download 拉附件入工程）
    Sync {
        /// 索引 URL 或本地路径（缺省 settings.template_source ?: 默认 URL）
        #[arg(long)]
        index: Option<String>,
        /// 兼容判定目标版本
        #[arg(long)]
        target: Option<String>,
        /// 只读本地缓存（不碰网络）
        #[arg(long, conflicts_with = "refresh")]
        offline: bool,
        /// 强制拉取源（失败即错，不回落缓存）
        #[arg(long)]
        refresh: bool,
        /// 下载模板 id（当前版本附件，sha256 校验）
        #[arg(long)]
        download: Option<String>,
        /// 下载导入的工程目录（--download 必填）
        #[arg(long, requires = "download")]
        dir: Option<String>,
        /// 下载覆盖已有工程
        #[arg(long)]
        force: bool,
    },
}

/// 单模板派生（`template use` 主体；--all 批量复用）。
fn use_into(
    id: &str,
    dir: &str,
    target: Option<&str>,
    no_clobber: bool,
) -> Result<Output, CliError> {
    let files = resolve_files(id)?;
    let t = &files.template;
    let resolved_target = resolve_target(target)?;
    let base = Path::new(dir);
    std::fs::create_dir_all(base.join(".ximecgen"))
        .map_err(|e| CliError::new("io", format!("{}: {e}", base.display())))?;

    // project.toml（记录模板来源，重置为模板用）
    let meta = ProjectMeta {
        schema_version: "ximecgen.project/1".into(),
        target: resolved_target.clone(),
        custom: "xime.custom.yaml".into(),
        created: Some(crate::project_cmds::now_iso()),
        template: Some(t.id.clone()),
    };
    let toml_text =
        toml::to_string_pretty(&meta).map_err(|e| CliError::new("project", format!("{e}")))?;
    std::fs::write(base.join(".ximecgen/project.toml"), toml_text)
        .map_err(|e| CliError::new("io", format!("{}: {e}", base.display())))?;

    // 配置原样拷入（保留注释，与模板一致）
    let custom_path = base.join(&meta.custom);
    if !(no_clobber && custom_path.exists()) {
        std::fs::write(&custom_path, &files.config_text)
            .map_err(|e| CliError::new("io", format!("{}: {e}", custom_path.display())))?;
    }

    // 白名单资源拷入（去掉内置模板 id 前缀）
    let prefix = format!("{}/", t.id);
    let mut copied = Vec::new();
    for (rel, bytes) in &files.assets {
        let rel_dst = rel.strip_prefix(&prefix).unwrap_or(rel);
        let dst = base.join(rel_dst);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| CliError::new("io", format!("{}: {e}", parent.display())))?;
        }
        std::fs::write(&dst, bytes)
            .map_err(|e| CliError::new("io", format!("{}: {e}", dst.display())))?;
        copied.push(rel_dst.to_string());
    }

    Ok(Output {
        data: json!({
            "dir": dir,
            "template": t.id,
            "target": resolved_target,
            "custom": custom_path.display().to_string(),
            "assetsCopied": copied.len(),
            "compatible": t.compatible_with(&resolved_target),
        }),
        text: format!(
            "模板 {} → 工程 {}（目标 {}，资源 {}）",
            t.id,
            dir,
            resolved_target,
            copied.len()
        ),
    })
}

/// 模板物化产物（配置文本 + 资源字节）。
pub struct TemplateFiles {
    pub template: Template,
    pub config_text: String,
    pub assets: Vec<(String, Vec<u8>)>,
}

/// 解析模板（内置优先，本地 store 回退）并物化文件。
pub fn resolve_files(id: &str) -> Result<TemplateFiles, CliError> {
    let lib = builtin_library();
    if let Some(t) = lib.get(id) {
        let config_text = lib
            .config_text(t)
            .map(str::to_string)
            .ok_or_else(|| CliError::not_found(format!("快照缺 {}", t.config_path)))?;
        let assets = t
            .assets
            .iter()
            .filter_map(|rel| lib.file_bytes(rel).map(|b| (rel.clone(), b.to_vec())))
            .collect();
        return Ok(TemplateFiles {
            template: t.clone(),
            config_text,
            assets,
        });
    }
    // 本地 store
    let store = xime_layouts::local::store_dir()
        .ok_or_else(|| CliError::not_found("模板 store 目录未知（HOME/XDG 均缺失）"))?;
    let local = xime_layouts::load_local(&store);
    if let Some(t) = local.iter().find(|t| t.id == id) {
        let config_text = xime_layouts::local_config_text(&store, id)
            .ok_or_else(|| CliError::not_found(format!("本地模板 {id} 配置缺失")))?;
        let assets: Vec<(String, Vec<u8>)> = t
            .assets
            .iter()
            .filter_map(|rel| xime_layouts::local_asset(&store, id, rel).map(|b| (rel.clone(), b)))
            .collect();
        return Ok(TemplateFiles {
            template: t.clone(),
            config_text,
            assets,
        });
    }
    // 可用 id 提示（内置 + 本地）
    let mut ids: Vec<String> = lib.templates.iter().map(|t| t.id.clone()).collect();
    if let Some(store) = xime_layouts::local::store_dir() {
        ids.extend(
            xime_layouts::load_local(&store)
                .iter()
                .map(|t| t.id.clone()),
        );
    }
    ids.sort();
    Err(CliError::not_found(format!("模板 `{id}` 不存在"))
        .with_hint(format!("可用: {}", ids.join(", "))))
}

pub fn run(command: TemplateCommand) -> Result<Output, CliError> {
    match command {
        TemplateCommand::List { target, query } => {
            let lib = builtin_library();
            let resolved_target = resolve_target(target.as_deref())?;
            // 本地 store 条目并入（source 区分；同 id 内置在前）
            let mut all: Vec<Template> = lib.templates.clone();
            if let Some(store) = xime_layouts::local::store_dir() {
                all.extend(xime_layouts::load_local(&store));
            }
            // --query：id/标题/描述/标签 子串过滤（大小写不敏感）
            let total = all.len();
            if let Some(q) = query.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
                let needle = q.to_lowercase();
                all.retain(|t| {
                    t.id.to_lowercase().contains(&needle)
                        || t.title.to_lowercase().contains(&needle)
                        || t.description.to_lowercase().contains(&needle)
                        || t.tags
                            .iter()
                            .any(|tag| tag.to_lowercase().contains(&needle))
                });
            }
            let items: Vec<_> = all
                .iter()
                .map(|t| {
                    let mut item = json!({
                        "id": t.id,
                        "title": t.title,
                        "description": t.description,
                        "tags": t.tags,
                        "source": t.source,
                        "primaryColor": t.primary_color.map(|c| format!("#{c:06X}")),
                        "scope": t.keyboard_scope,
                        "minAppVersion": t.min_app_version,
                        "assets": t.assets.len(),
                        "previewImage": t.preview_image,
                    });
                    // 显式 --target 时附兼容标记
                    if target.is_some() {
                        item["compatible"] = json!(t.compatible_with(&resolved_target));
                    }
                    item
                })
                .collect();
            let text = all
                .iter()
                .map(|t| {
                    let compat = target
                        .as_deref()
                        .map(|_| {
                            if t.compatible_with(&resolved_target) {
                                ""
                            } else {
                                " ✗ 版本不足"
                            }
                        })
                        .unwrap_or("");
                    format!(
                        "{:<18} {:<7} {}  [{}]{compat}",
                        t.id,
                        serde_json::to_value(t.source)
                            .ok()
                            .and_then(|v| v.as_str().map(str::to_string))
                            .unwrap_or_default(),
                        t.title,
                        t.tags.join("/"),
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            Ok(Output {
                data: json!({
                    "count": all.len(),
                    "total": total,
                    "query": query,
                    "builtinCount": lib.templates.len(),
                    "source": { "commit": lib.source_commit, "license": lib.license },
                    "store": xime_layouts::local::store_dir().map(|p| p.display().to_string()),
                    "target": resolved_target,
                    "templates": items,
                }),
                text,
            })
        }
        TemplateCommand::Show { id, target } => {
            let files = resolve_files(&id)?;
            let t = &files.template;
            let requested = target.clone().unwrap_or_else(|| "latest".into());
            let resolved_target = resolve_target(target.as_deref())?;
            let compatible = t.compatible_with(&resolved_target);
            let mut key_paths = Vec::new();
            let config_summary = xime_config_core::parser::yaml_to_value(&files.config_text)
                .map(|v| {
                    xime_versions::collect_key_paths(&v, "", &mut key_paths);
                    v.as_object().map(|o| o.len()).unwrap_or(0)
                })
                .map_err(|e: xime_config_core::parser::ConfigError| {
                    CliError::new("parse", format!("{e}"))
                })
                .ok();
            // 所需特性：模板配置路径命中的特性（去重排序）+ 对目标版本是否支持
            let catalog = xime_versions::Catalog::builtin();
            let mut req_map: std::collections::BTreeMap<String, String> = Default::default();
            for path in &key_paths {
                for f in catalog.features_for_path(path) {
                    req_map
                        .entry(f.id.clone())
                        .or_insert_with(|| f.introduced_in.clone());
                }
            }
            let required_features: Vec<serde_json::Value> = req_map
                .iter()
                .map(|(id, introduced)| {
                    json!({
                        "id": id,
                        "introducedIn": introduced,
                        "supported": xime_versions::compare_versions(introduced, &resolved_target)
                            != std::cmp::Ordering::Greater,
                    })
                })
                .collect();
            Ok(Output {
                data: json!({
                    "template": t,
                    "target": {
                        "requested": requested,
                        "resolved": resolved_target,
                        "compatible": compatible,
                        "note": compatibility_note(t, &resolved_target),
                    },
                    "configTopKeys": config_summary,
                    "keyPaths": key_paths.len(),
                    "requiredFeatures": required_features,
                }),
                text: format!(
                    "{} — {}（{}）\n{}\n覆盖: {} / 最低版本: {}{}\n资源: {} 预览图: {}",
                    t.id,
                    t.title,
                    t.tags.join("/"),
                    t.description,
                    if t.keyboard_scope.is_empty() {
                        "—".to_string()
                    } else {
                        t.keyboard_scope.join(", ")
                    },
                    t.min_app_version.as_deref().unwrap_or("无约束"),
                    if compatible { "" } else { "（不满足）" },
                    t.assets.len(),
                    t.preview_images.len(),
                ) + &format!(
                    "\n所需特性: {}{}",
                    required_features.len(),
                    required_features
                        .iter()
                        .filter(|f| f["supported"] == false)
                        .map(|f| format!("（目标不支持 {}）", f["id"].as_str().unwrap_or("")))
                        .collect::<Vec<_>>()
                        .join("")
                ),
            })
        }
        TemplateCommand::Use {
            args,
            target,
            no_clobber,
            all,
        } => {
            if all {
                // 批量：全部内置模板 → <dir>/<id>/（批量准备 fixtures）
                let dir = args.first().cloned().unwrap_or_else(|| ".".into());
                let lib = builtin_library();
                let resolved_target = resolve_target(target.as_deref())?;
                let mut projects = Vec::new();
                for t in &lib.templates {
                    let sub = Path::new(&dir).join(&t.id);
                    let sub_s = sub.to_string_lossy().to_string();
                    let out = use_into(&t.id, &sub_s, target.as_deref(), no_clobber)?;
                    projects.push(json!({
                        "id": t.id,
                        "dir": sub_s,
                        "assetsCopied": out.data["assetsCopied"],
                        "compatible": out.data["compatible"],
                    }));
                }
                return Ok(Output {
                    data: json!({
                        "all": true,
                        "root": dir,
                        "target": resolved_target,
                        "count": projects.len(),
                        "projects": projects,
                    }),
                    text: format!(
                        "批量派生 {} 个模板 → {}（目标 {}）",
                        projects.len(),
                        dir,
                        resolved_target
                    ),
                });
            }
            let id = args
                .first()
                .ok_or_else(|| CliError::new("usage", "缺少模板 id（或 --all 批量）"))?;
            let dir = args.get(1).cloned().unwrap_or_else(|| ".".into());
            let out = use_into(id, &dir, target.as_deref(), no_clobber)?;
            Ok(out)
        }
        TemplateCommand::SaveAs {
            id,
            dir,
            title,
            description,
        } => {
            let project = load_project(&dir)?;
            let custom_text = project.custom_text()?;
            let store = xime_layouts::local::store_dir()
                .ok_or_else(|| CliError::not_found("模板 store 目录未知（HOME/XDG 均缺失）"))?;
            let assets = collect_project_assets(&project.dir)?;
            let app_version = xime_config_core::parser::yaml_to_value(&custom_text)
                .ok()
                .and_then(|v| {
                    v.pointer("/metadata/app_version")
                        .and_then(|x| x.as_str())
                        .map(str::to_string)
                });
            let meta = xime_layouts::LocalMeta {
                id: id.clone(),
                title: title.unwrap_or_else(|| id.clone()),
                description: description.unwrap_or_default(),
                derived_from: project.meta.template.clone(),
                app_version,
            };
            let refs: Vec<(&str, &[u8])> = assets
                .iter()
                .map(|(p, b)| (p.as_str(), b.as_slice()))
                .collect();
            xime_layouts::save_local(&store, &meta, &custom_text, &refs)
                .map_err(|e| CliError::new("templates", e))?;
            Ok(Output {
                data: json!({
                    "store": store.display().to_string(),
                    "id": id,
                    "assets": refs.len(),
                }),
                text: format!("已另存为本地模板 {id} → {}", store.join(&id).display()),
            })
        }
        TemplateCommand::Sync {
            index,
            target,
            offline,
            refresh,
            download,
            dir,
            force,
        } => {
            // 索引来源：显式 --index ?: settings.template_source ?: 默认 URL；
            // 共享缓存 $XIMECGEN_HOME/template_index.yaml（桌面设置对话框同源）
            let mode = if offline {
                xime_workspace::templates::SyncMode::Offline
            } else if refresh {
                xime_workspace::templates::SyncMode::Refresh
            } else {
                xime_workspace::templates::SyncMode::Fetch
            };
            let synced = xime_workspace::templates::sync(index.as_deref(), mode).map_err(|e| {
                let (code, message) = match &e {
                    xime_workspace::templates::TemplatesError::NoCache => {
                        ("not-found", e.message())
                    }
                    xime_workspace::templates::TemplatesError::Fetch { source, message } => {
                        let code =
                            if source.starts_with("http://") || source.starts_with("https://") {
                                "net"
                            } else {
                                "io"
                            };
                        (code, message.clone())
                    }
                    xime_workspace::templates::TemplatesError::Io { .. } => ("io", e.message()),
                };
                CliError::new(code, message)
            })?;
            let value = xime_config_core::parser::yaml_to_value(&synced.text)
                .map_err(|e| CliError::new("parse", format!("索引: {e}")))?;
            let remote =
                xime_layouts::parse_remote_index(&value).map_err(|e| CliError::new("parse", e))?;

            // 下载分支：当前版本附件 → sha256 校验 → 导入工程
            if let Some(id) = download {
                let dir = dir.ok_or_else(|| CliError::new("usage", "--download 需 --dir"))?;
                let layout = remote
                    .layouts
                    .iter()
                    .find(|l| l.id == id)
                    .ok_or_else(|| CliError::not_found(format!("索引无模板 `{id}`")))?;
                let current = layout
                    .current()
                    .ok_or_else(|| CliError::new("parse", format!("{id} 无版本条目")))?;
                let dl = current
                    .downloads
                    .iter()
                    .find(|d| d.url.ends_with(".xly") || d.url.ends_with(".zip"))
                    .or_else(|| current.downloads.iter().find(|d| d.url.ends_with(".yaml")))
                    .or(current.downloads.first())
                    .ok_or_else(|| CliError::not_found(format!("{id} 无下载附件")))?;
                let mut bytes = Vec::new();
                ureq::get(&dl.url)
                    .call()
                    .map_err(|e| CliError::new("net", format!("{}: {e}", dl.url)))?
                    .into_reader()
                    .read_to_end(&mut bytes)
                    .map_err(|e| CliError::new("net", format!("{}: {e}", dl.url)))?;
                if let Some(want) = &dl.sha256 {
                    let got = xime_layouts::sha256_hex(&bytes);
                    if got != *want {
                        return Err(CliError::new(
                            "sha256",
                            format!("{id}: 校验失败\n  期望 {want}\n  实际 {got}"),
                        ));
                    }
                }
                let label = dl
                    .url
                    .rsplit('/')
                    .next()
                    .unwrap_or("layout.xly")
                    .to_string();
                return crate::import_cmds::run_bytes(&label, bytes, dir, target, force);
            }

            // 索引报告
            let lib = builtin_library();
            let resolved_target = resolve_target(target.as_deref())?;
            let entries: Vec<_> = remote
                .layouts
                .iter()
                .map(|l| {
                    let builtin = lib.get(&l.id).is_some();
                    let compatible = l.app_version.as_deref().map(|c| {
                        let min = c.trim_start_matches(">=").trim_start_matches('>').trim();
                        xime_versions::check_version_constraint(
                            &format!(">={min}"),
                            &resolved_target,
                        )
                    });
                    json!({
                        "id": l.id,
                        "name": l.name,
                        "author": l.author,
                        "currentVersion": l.current_version,
                        "appVersion": l.app_version,
                        "license": l.license,
                        "versions": l.versions.len(),
                        "builtin": builtin,
                        "remoteOnly": !builtin,
                        "compatible": compatible,
                    })
                })
                .collect();
            let remote_only: Vec<_> = entries
                .iter()
                .filter(|e| e["remoteOnly"] == true)
                .filter_map(|e| e["id"].as_str())
                .collect();
            Ok(Output {
                data: json!({
                    "source": synced.source,
                    "fromCache": synced.from_cache,
                    "cache": synced.cache,
                    "warning": synced.warning,
                    "offline": offline,
                    "indexVersion": remote.index_version,
                    "updatedAt": remote.updated_at,
                    "count": remote.layouts.len(),
                    "remoteOnly": remote_only,
                    "target": resolved_target,
                    "layouts": entries,
                }),
                text: format!(
                    "远端索引 {}{}（{} 条，v{}，{}）；内置外 {}：{}",
                    synced.source,
                    if synced.from_cache { " [缓存]" } else { "" },
                    remote.layouts.len(),
                    remote.index_version,
                    remote.updated_at,
                    resolved_target,
                    remote_only.join(", ")
                ),
            })
        }
    }
}
/// 目标版本解析（flag ?: 目录 latest，规范化）。
fn resolve_target(override_: Option<&str>) -> Result<String, CliError> {
    let catalog = Catalog::builtin();
    let raw = override_
        .map(str::to_string)
        .or_else(|| catalog.latest_version().map(|v| v.version.clone()))
        .ok_or_else(|| CliError::new("version", "目录无版本条目"))?;
    Ok(xime_versions::normalize_version(&raw))
}

/// 兼容性说明（不满足时给降级提示）。
fn compatibility_note(t: &Template, target: &str) -> Option<String> {
    if t.compatible_with(target) {
        None
    } else {
        Some(format!(
            "需 Xime ≥ {}；切换目标版本或按当前版本降级预览（未支持字段将被忽略）",
            t.min_app_version.as_deref().unwrap_or("?")
        ))
    }
}
