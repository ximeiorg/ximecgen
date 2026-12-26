//! `version` 子命令：list / show / features / matrix。

use clap::Subcommand;
use serde_json::json;
use xime_versions::Catalog;

use crate::{CliError, Output};

#[derive(Subcommand)]
pub enum VersionCommand {
    /// 版本目录（含快照/通道/日期）
    List {
        /// 仅含基座快照的条目
        #[arg(long)]
        with_base: bool,
    },
    /// 单版本详情
    Show {
        /// 版本（缺省 latest）
        version: Option<String>,
    },
    /// 能力集（支持的特性/路径/不支持路径）
    Features {
        /// 版本（缺省 latest）
        #[arg(long)]
        version: Option<String>,
        /// 仅特性 id
        #[arg(long)]
        ids_only: bool,
    },
    /// 版本 × 特性矩阵
    Matrix {
        /// 仅输出列出的特性 id
        #[arg(long)]
        features: Vec<String>,
    },
}

pub fn run(command: VersionCommand) -> Result<Output, CliError> {
    let catalog = Catalog::builtin();
    match command {
        VersionCommand::List { with_base } => {
            let mut versions = catalog.versions_sorted();
            if with_base {
                versions.retain(|v| v.base_snapshot.is_some());
            }
            let data: Vec<serde_json::Value> = versions
                .iter()
                .map(|v| {
                    json!({
                        "version": v.version,
                        "tag": v.tag,
                        "channel": v.channel,
                        "tag_date": v.tag_date,
                        "config_version": v.config_version,
                        "schema_generation": if v.schema_generation == xime_versions::SchemaGeneration::V2 { "v2" } else { "v3" },
                        "base_snapshot": v.base_snapshot.as_ref().map(|b| b.path.clone()),
                        "latest": v.latest,
                        "eol": v.eol,
                        "summary": v.summary,
                    })
                })
                .collect();
            let text = versions
                .iter()
                .map(|v| {
                    format!(
                        "{}{}{}",
                        v.version,
                        if v.latest { " ← latest" } else { "" },
                        v.base_snapshot
                            .as_ref()
                            .map(|b| format!("（快照 {}）", b.path))
                            .unwrap_or_default()
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            Ok(Output {
                data: json!({ "versions": data }),
                text,
            })
        }
        VersionCommand::Show { version } => {
            let name = version
                .or_else(|| catalog.latest_version().map(|v| v.version.clone()))
                .ok_or_else(|| CliError::not_found("目录为空"))?;
            let resolve = catalog.resolve(&name);
            let Some(entry) = &resolve.entry else {
                return Err(CliError::not_found(format!("版本未收录: {name}")));
            };
            let base = catalog
                .resolve_base(&name, None)
                .map_err(|e| CliError::new("version", format!("{e}")))?;
            let data = json!({
                "entry": entry,
                "requested": resolve.requested,
                "approximated_from": resolve.approximated_from,
                "base": base.as_ref().map(|b| json!({
                    "snapshot_version": b.snapshot_version,
                    "sha256": b.sha256,
                    "license": b.license,
                    "approximated": b.snapshot_version != xime_versions::normalize_version(name.as_str()),
                })),
            });
            let channel = serde_json::to_value(entry.channel).unwrap_or(serde_json::Value::Null);
            let text = format!(
                "{}（{}，{}{}）",
                entry.version,
                channel.as_str().unwrap_or("?"),
                entry.summary.as_deref().unwrap_or(""),
                base.as_ref()
                    .map(|b| format!("，基座 {}", b.snapshot_version))
                    .unwrap_or_default()
            );
            Ok(Output { data, text })
        }
        VersionCommand::Features { version, ids_only } => {
            let name = version
                .or_else(|| catalog.latest_version().map(|v| v.version.clone()))
                .ok_or_else(|| CliError::not_found("目录为空"))?;
            let caps = catalog.capabilities(&name);
            if ids_only {
                let text = caps.supported_features.join("\n");
                Ok(Output {
                    data: json!({ "version": caps.version, "features": caps.supported_features }),
                    text,
                })
            } else {
                let data = json!({
                    "version": caps.version,
                    "approximated_from": caps.approximated_from,
                    "supported_features": caps.supported_features,
                    "supported_paths": caps.supported_paths,
                    "unsupported_paths": caps.unsupported_paths,
                    "beyond_catalog": caps.beyond_catalog,
                });
                Ok(Output {
                    data,
                    text: format!(
                        "{}：{} 个特性，{} 条路径模式",
                        caps.version,
                        caps.supported_features.len(),
                        caps.supported_paths.len()
                    ),
                })
            }
        }
        VersionCommand::Matrix { features } => {
            let versions = catalog.versions_sorted();
            let mut rows = Vec::new();
            for v in &versions {
                let caps = catalog.capabilities(&v.version);
                let supported: Vec<String> = if features.is_empty() {
                    caps.supported_features.clone()
                } else {
                    caps.supported_features
                        .into_iter()
                        .filter(|f| features.contains(f))
                        .collect()
                };
                rows.push(json!({ "version": v.version, "features": supported }));
            }
            let text = format!("{} 版本 × 特性矩阵（{} 行）", versions.len(), rows.len());
            Ok(Output {
                data: json!({ "matrix": rows }),
                text,
            })
        }
    }
}
