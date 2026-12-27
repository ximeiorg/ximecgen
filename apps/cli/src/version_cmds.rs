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
        /// 特性 id/名称/描述子串过滤（大小写不敏感）
        #[arg(long)]
        query: Option<String>,
        /// 分类过滤（theme/background/key-style/layout/gesture/action/panel/
        /// t9/stroke/handwriting/tablet/glass/font/sound/package/other）
        #[arg(long)]
        category: Option<String>,
    },
    /// 两版本对比（新增/变更/移除特性 + 基座差异）
    Compare {
        /// 版本 a（基线）
        a: String,
        /// 版本 b（对照）
        b: String,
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
        VersionCommand::Matrix {
            features,
            query,
            category,
        } => {
            let versions = catalog.versions_sorted();
            // 特性过滤谓词：--features 白名单 ∧ --category 分类 ∧ --query 子串
            let cat_norm = category
                .as_deref()
                .map(|c| c.trim().to_lowercase().replace('_', "-"));
            if let Some(c) = &cat_norm {
                let known = catalog
                    .features
                    .iter()
                    .any(|f| category_serde(f.category) == *c);
                if !known {
                    return Err(CliError::new(
                        "usage",
                        format!(
                            "未知分类 {c}（可用：theme/background/key-style/layout/gesture/action/\
                             panel/t9/stroke/handwriting/tablet/glass/font/sound/package/other）"
                        ),
                    ));
                }
            }
            let needle = query
                .as_deref()
                .map(str::trim)
                .filter(|q| !q.is_empty())
                .map(str::to_lowercase);
            let matched: Vec<&xime_versions::Feature> = catalog
                .features
                .iter()
                .filter(|f| {
                    (features.is_empty() || features.contains(&f.id))
                        && cat_norm
                            .as_deref()
                            .is_none_or(|c| category_serde(f.category) == c)
                        && needle.as_deref().is_none_or(|q| {
                            f.id.to_lowercase().contains(q)
                                || f.name.to_lowercase().contains(q)
                                || f.description.to_lowercase().contains(q)
                        })
                })
                .collect();
            let matched_ids: Vec<&str> = matched.iter().map(|f| f.id.as_str()).collect();
            let mut rows = Vec::new();
            for v in &versions {
                let caps = catalog.capabilities(&v.version);
                let supported: Vec<String> = caps
                    .supported_features
                    .into_iter()
                    .filter(|f| matched_ids.contains(&f.as_str()))
                    .collect();
                rows.push(json!({ "version": v.version, "features": supported }));
            }
            let feature_meta: Vec<_> = matched
                .iter()
                .map(|f| {
                    json!({
                        "id": f.id,
                        "name": f.name,
                        "category": category_serde(f.category),
                        "introducedIn": f.introduced_in,
                    })
                })
                .collect();
            let text = format!(
                "{} 版本 × 特性矩阵（{} 行，命中特性 {}{}）",
                versions.len(),
                rows.len(),
                feature_meta.len(),
                match (&query, &cat_norm) {
                    (Some(q), _) | (_, Some(q)) => format!("（过滤 {q}）"),
                    _ => String::new(),
                }
            );
            Ok(Output {
                data: json!({
                    "matrix": rows,
                    "features": feature_meta,
                    "query": query,
                    "category": category,
                }),
                text,
            })
        }
        VersionCommand::Compare { a, b } => {
            let na = xime_versions::normalize_version(a.trim());
            let nb = xime_versions::normalize_version(b.trim());
            let ra = catalog.resolve(&na);
            let rb = catalog.resolve(&nb);
            let caps_a = catalog.capabilities(&na);
            let caps_b = catalog.capabilities(&nb);

            // 新增（b 有 a 无）/ 移除（a 有 b 无）
            let added: Vec<String> = caps_b
                .supported_features
                .iter()
                .filter(|f| !caps_a.supported_features.contains(f))
                .cloned()
                .collect();
            let removed: Vec<String> = caps_a
                .supported_features
                .iter()
                .filter(|f| !caps_b.supported_features.contains(f))
                .cloned()
                .collect();

            // 变更：changed_in 落在 (min, max] 区间的特性
            let lo = if xime_versions::compare_versions(&na, &nb).is_le() {
                na.clone()
            } else {
                nb.clone()
            };
            let hi = if xime_versions::compare_versions(&na, &nb).is_le() {
                nb.clone()
            } else {
                na.clone()
            };
            let mut changed = Vec::new();
            for f in &catalog.features {
                let hits: Vec<_> = f
                    .changed_in
                    .iter()
                    .filter(|c| {
                        xime_versions::compare_versions(&c.version, &lo).is_gt()
                            && xime_versions::compare_versions(&c.version, &hi).is_le()
                    })
                    .collect();
                if !hits.is_empty() {
                    changed.push(json!({
                        "id": f.id,
                        "name": f.name,
                        "changes": hits.iter().map(|c| json!({ "version": c.version, "note": c.note })).collect::<Vec<_>>(),
                    }));
                }
            }

            // 基座差异（快照引用）
            let base_of = |r: &xime_versions::ResolveResult| {
                r.entry
                    .as_ref()
                    .and_then(|v| v.base_snapshot.as_ref())
                    .map(|s| {
                        json!({
                            "snapshotVersion": v_entry_version(r),
                            "path": s.path,
                            "sha256": s.sha256,
                            "sourceCommit": s.source_commit,
                            "bytes": s.bytes,
                        })
                    })
            };

            let entry_info = |r: &xime_versions::ResolveResult| {
                json!({
                    "requested": r.requested,
                    "resolved": r.entry.as_ref().map(|e| e.version.clone()),
                    "approximatedFrom": r.approximated_from,
                })
            };
            let base_same = base_of(&ra).is_some()
                && base_of(&rb).is_some()
                && base_of(&ra).map(|x| x["sha256"].clone())
                    == base_of(&rb).map(|x| x["sha256"].clone());

            let text = format!(
                "{na} → {nb}：新增 {}，移除 {}，变更 {}；基座 {}",
                added.len(),
                removed.len(),
                changed.len(),
                match (&ra.entry, &rb.entry) {
                    (Some(x), Some(y))
                        if x.base_snapshot.is_none() && y.base_snapshot.is_none() =>
                    {
                        "均无快照"
                    }
                    (Some(x), Some(y))
                        if x.base_snapshot.as_ref().map(|s| &s.sha256)
                            == y.base_snapshot.as_ref().map(|s| &s.sha256) =>
                    {
                        "相同"
                    }
                    _ => "不同/缺失",
                }
            );
            Ok(Output {
                data: json!({
                    "a": entry_info(&ra),
                    "b": entry_info(&rb),
                    "range": { "lo": lo, "hi": hi },
                    "added": added,
                    "removed": removed,
                    "changed": changed,
                    "base": { "a": base_of(&ra), "b": base_of(&rb), "same": base_same },
                }),
                text,
            })
        }
    }
}

/// 特性分类 serde 形态（kebab-case，如 `key-style`）。
fn category_serde(c: xime_versions::FeatureCategory) -> String {
    serde_json::to_value(c)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "other".into())
}

/// resolve 结果命中的目录条目版本号（基座报告用）。
fn v_entry_version(r: &xime_versions::ResolveResult) -> Option<String> {
    r.entry.as_ref().map(|e| e.version.clone())
}
