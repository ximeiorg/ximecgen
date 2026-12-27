//! `yaml` 子命令：get / set / remove / apply / replace / format / resolve / validate /
//! compat / diff / describe / schema / actions。
//!
//! key/value 编辑（parity plan §3.1/§4.2，M2）：`--key` YAML 键路径（与 `--pointer`
//! 互斥）；set 值按 YAML/JSON 解析并过共享字段提交 [`fieldcommit::commit_value`]（与桌面
//! formui 写回同源）；写入类 `--dry-run` 按 §3.4 冻结格式输出 diff；可选
//! `--expect-sha256` 乐观锁。

use std::path::PathBuf;

use clap::Subcommand;
use serde_json::{json, Value};
use xime_config_core::keypath::KeySeg;
use xime_config_core::{
    bases, compat, fieldcommit, gesture, keypath, ops, parser, resolved, validator,
};
use xime_versions::Catalog as VersionsCatalog;

use crate::project_cmds::{resolve_target, Target};
use crate::{CliError, Output};

#[derive(Subcommand)]
pub enum DocCommand {
    /// 读取文档（整体、JSON Pointer 或 `--key` YAML 键路径）
    Get {
        /// 工程目录 / yaml 文件 / `-`
        target: String,
        /// JSON Pointer（与 --key 互斥；缺省整体）
        #[arg(long)]
        pointer: Option<String>,
        /// YAML 键路径（如 keyboard.rows[0][2]、metadata["app.version"]）
        #[arg(long)]
        key: Option<String>,
        /// 输出格式
        #[arg(long, default_value = "yaml")]
        format: String,
    },
    /// 设置字段（值过共享字段提交：hex/标量/平台/剪枝，与桌面表单同源）
    Set {
        target: String,
        /// JSON Pointer（与 --key 互斥）
        #[arg(long)]
        pointer: Option<String>,
        /// YAML 键路径（与 --pointer 互斥）
        #[arg(long)]
        key: Option<String>,
        /// 值（JSON/YAML 文本、@file 或 `-` stdin）
        #[arg(long)]
        value: String,
        /// 值类型（auto/json/yaml）
        #[arg(long, default_value = "auto")]
        r#type: String,
        /// 输出文件（缺省写回 custom / stdin 时打印）
        #[arg(short, long)]
        output: Option<String>,
        /// 原子写
        #[arg(long)]
        atomic: bool,
        /// 只输出 diff 不落盘（§3.4 冻结格式）
        #[arg(long)]
        dry_run: bool,
        /// 写前比对文件 sha256（乐观锁）
        #[arg(long)]
        expect_sha256: Option<String>,
    },
    /// 删除字段
    Remove {
        target: String,
        /// JSON Pointer（与 --key 互斥）
        #[arg(long)]
        pointer: Option<String>,
        /// YAML 键路径（与 --pointer 互斥）
        #[arg(long)]
        key: Option<String>,
        #[arg(short, long)]
        output: Option<String>,
        #[arg(long)]
        atomic: bool,
        /// 只输出 diff 不落盘（§3.4 冻结格式）
        #[arg(long)]
        dry_run: bool,
        /// 写前比对文件 sha256（乐观锁）
        #[arg(long)]
        expect_sha256: Option<String>,
    },
    /// 批量应用 ops（set/add/remove/insert/replace/rename）
    Apply {
        target: String,
        /// ops JSON 文件 / @file / `-`
        #[arg(long)]
        ops: Option<String>,
        /// 只输出 diff 不落盘（§3.4 冻结格式）
        #[arg(long)]
        dry_run: bool,
        #[arg(short, long)]
        output: Option<String>,
        #[arg(long)]
        atomic: bool,
        /// 写前比对文件 sha256（乐观锁）
        #[arg(long)]
        expect_sha256: Option<String>,
    },
    /// 整篇 YAML 替换（先解析 + validate 通过才落盘）
    Replace {
        target: String,
        /// YAML 文件 / @file / `-` stdin
        #[arg(long)]
        file: String,
        /// 只输出 diff 不落盘（§3.4 冻结格式）
        #[arg(long)]
        dry_run: bool,
        #[arg(short, long)]
        output: Option<String>,
        #[arg(long)]
        atomic: bool,
        /// 写前比对文件 sha256（乐观锁）
        #[arg(long)]
        expect_sha256: Option<String>,
    },
    /// 规范化写回（与 GUI「格式化」同源；幂等，不丢资源）
    Format {
        target: String,
        #[arg(short, long)]
        output: Option<String>,
        #[arg(long)]
        atomic: bool,
        /// 写前比对文件 sha256（乐观锁）
        #[arg(long)]
        expect_sha256: Option<String>,
    },
    /// 基座 + custom 合并 → Resolved 强类型
    Resolve {
        target: String,
        /// 基座快照版本（缺省按目标版本解析）
        #[arg(long)]
        base: Option<String>,
        /// 平板设备档（*_tablet 段替换）
        #[arg(long)]
        tablet: bool,
        #[arg(long, default_value = "json")]
        format: String,
    },
    /// 校验（validator + 版本告警）
    Validate {
        target: String,
        /// 警告视为失败
        #[arg(long)]
        strict: bool,
    },
    /// 兼容报告（不支持字段 / 资源 / app_version 建议 / xly 建议）
    Compat {
        target: String,
        /// 目标版本（缺省工程 meta / 目录 latest）
        #[arg(long)]
        target_version: Option<String>,
        /// 按目标版本清理不支持字段并写出
        #[arg(long)]
        prune: Option<String>,
        /// 原子写
        #[arg(long)]
        atomic: bool,
        /// 有不支持字段或不满足 app_version 时退出码 4
        #[arg(long)]
        strict: bool,
    },
    /// 两份文档键路径差分
    Diff { a: String, b: String },
    /// 字段描述（descriptor + 特性 + 版本门控）
    Describe {
        target: String,
        /// JSON Pointer
        pointer: String,
    },
    /// 字段 schema（按目标版本门控）
    Schema {
        /// 目标版本（缺省目录 latest）
        #[arg(long)]
        target: Option<String>,
        /// 只列某个分区（metadata/style/keyboard_key/color_scheme/...）
        #[arg(long)]
        section: Option<String>,
        /// 输出格式（json/tsv）
        #[arg(long, default_value = "json")]
        format: String,
    },
    /// 动作/命令/槽位注册表
    Actions,
}

pub fn run(command: DocCommand) -> Result<Output, CliError> {
    match command {
        DocCommand::Get {
            target,
            pointer,
            key,
            format,
        } => {
            let tgt = resolve_target(&target, None)?;
            let value = tgt.custom_value()?;
            let out = match (key.as_deref(), pointer.as_deref()) {
                (Some(k), None) => {
                    let segs = parse_key_arg(k)?;
                    let ptr = keypath::segs_to_pointer(&segs);
                    keypath::get_value(&value, &segs).cloned().ok_or_else(|| {
                        CliError::not_found(format!("路径不存在: {k}")).with_path(ptr)
                    })?
                }
                (None, Some(p)) => ops::get_by_pointer(&value, p)
                    .cloned()
                    .ok_or_else(|| CliError::not_found(format!("路径不存在: {p}")).with_path(p))?,
                (Some(_), Some(_)) => {
                    return Err(CliError::new(
                        "usage",
                        "--key 与 --pointer 互斥（任选其一）",
                    ));
                }
                (None, None) => value,
            };
            let text = crate::value_text(&out, &format)?;
            Ok(Output { data: out, text })
        }
        DocCommand::Set {
            target,
            pointer,
            key,
            value,
            r#type,
            output,
            atomic,
            dry_run,
            expect_sha256,
        } => {
            let tgt = resolve_target(&target, None)?;
            let (path, segs) = resolve_key_pointer(key.as_deref(), pointer.as_deref())?;
            check_expect_sha256(&tgt, expect_sha256.as_deref())?;
            let before = tgt.custom_value()?;
            let raw = if value == "-" {
                crate::read_source("-")?
            } else if let Some(file) = value.strip_prefix('@') {
                std::fs::read_to_string(file)
                    .map_err(|e| CliError::not_found(format!("{}: {e}", file)))?
            } else {
                value.clone()
            };
            let parsed = fieldcommit::parse_commit_value(raw.trim_end(), &r#type)
                .map_err(|e| CliError::new("bad-value", e).with_path(path.clone()))?;
            // 共享字段提交（parity plan §3.1）：与桌面 formui 写回同一函数
            let descriptors = parser::get_field_descriptors();
            let ctx = fieldcommit::FieldCtx::from_descriptor(
                &path,
                parser::descriptor_for_path(&descriptors, &path),
            );
            let old = ops::get_by_pointer(&before, &path).cloned();
            let outcome = fieldcommit::commit_value(old.as_ref(), parsed, &ctx);
            let warnings = outcome.warnings.clone();
            let committed = outcome.into_value();
            let pruned = committed.is_none();
            let mut doc = before.clone();
            // 剪枝但键本就不存在 → 无操作（keypath remove 是严格语义）
            if !(pruned && old.is_none()) {
                write_at(&mut doc, &path, segs.as_deref(), committed)?;
            }
            if dry_run {
                return Ok(dry_run_output(&before, &doc, json!({ "path": path })));
            }
            tgt_write(&tgt, &doc, output.as_deref(), atomic)?;
            Ok(Output {
                data: json!({ "path": path, "ok": true, "warnings": warnings }),
                text: if pruned {
                    format!("{path} 已删除（空值剪枝）")
                } else {
                    format!("{path} 已设置")
                },
            })
        }
        DocCommand::Remove {
            target,
            pointer,
            key,
            output,
            atomic,
            dry_run,
            expect_sha256,
        } => {
            let tgt = resolve_target(&target, None)?;
            let (path, segs) = resolve_key_pointer(key.as_deref(), pointer.as_deref())?;
            check_expect_sha256(&tgt, expect_sha256.as_deref())?;
            let before = tgt.custom_value()?;
            let mut doc = before.clone();
            write_at(&mut doc, &path, segs.as_deref(), None)?;
            if dry_run {
                return Ok(dry_run_output(&before, &doc, json!({ "path": path })));
            }
            tgt_write(&tgt, &doc, output.as_deref(), atomic)?;
            Ok(Output {
                data: json!({ "path": path, "ok": true }),
                text: format!("{path} 已删除"),
            })
        }
        DocCommand::Apply {
            target,
            ops,
            dry_run,
            output,
            atomic,
            expect_sha256,
        } => {
            let tgt = resolve_target(&target, None)?;
            let mut doc = tgt.custom_value()?;
            let ops_arg = ops.ok_or_else(|| CliError::new("usage", "缺少 --ops"))?;
            let ops_text = crate::read_source(&ops_arg)?;
            let parsed = ops::parse_ops(&ops_text).map_err(CliError::new_parse)?;
            check_expect_sha256(&tgt, expect_sha256.as_deref())?;
            if dry_run {
                let mut draft = doc.clone();
                ops::apply_ops(&mut draft, &parsed).map_err(CliError::new_apply)?;
                let report = fieldcommit::diff_report(&doc, &draft);
                // data = 结果文档 + dryRun 报告（§3.4：data.dryRun 为冻结形态）
                let mut data = draft;
                if let Value::Object(m) = &mut data {
                    m.insert("dryRun".into(), report.to_json());
                }
                Ok(Output {
                    data,
                    text: diff_text(&report),
                })
            } else {
                ops::apply_ops(&mut doc, &parsed).map_err(CliError::new_apply)?;
                tgt_write(&tgt, &doc, output.as_deref(), atomic)?;
                Ok(Output {
                    data: doc,
                    text: format!("已应用 {} 条操作", parsed.len()),
                })
            }
        }
        DocCommand::Replace {
            target,
            file,
            dry_run,
            output,
            atomic,
            expect_sha256,
        } => {
            let tgt = resolve_target(&target, None)?;
            check_expect_sha256(&tgt, expect_sha256.as_deref())?;
            let before = tgt.custom_value()?;
            let text = crate::read_source(&file)?;
            let value =
                parser::yaml_to_value(&text).map_err(|e| CliError::new("parse", format!("{e}")))?;
            // 先校验后写（§3.1）：解析 + validate 通过才落盘
            let result = validator::validate(&value);
            if !result.valid {
                let first = result
                    .errors
                    .first()
                    .map(|e| format!("{}: {}", e.path, e.message))
                    .unwrap_or_default();
                return Err(
                    CliError::new("validate", format!("替换校验失败，未落盘：{first}"))
                        .with_data(json!({ "errors": result.errors, "warnings": result.warnings }))
                        .with_hint("修正 YAML 后重试；--dry-run 可先预览 diff"),
                );
            }
            if dry_run {
                return Ok(dry_run_output(&before, &value, json!({})));
            }
            tgt_write(&tgt, &value, output.as_deref(), atomic)?;
            Ok(Output {
                data: json!({ "ok": true }),
                text: format!("{target} 已替换（校验通过）"),
            })
        }
        DocCommand::Format {
            target,
            output,
            atomic,
            expect_sha256,
        } => {
            let tgt = resolve_target(&target, None)?;
            check_expect_sha256(&tgt, expect_sha256.as_deref())?;
            let value = tgt.custom_value()?;
            tgt_write(&tgt, &value, output.as_deref(), atomic)?;
            Ok(Output {
                data: json!({ "ok": true }),
                text: format!("{target} 已规范化写回"),
            })
        }
        DocCommand::Resolve {
            target,
            base,
            tablet,
            format,
        } => {
            let tgt = resolve_target(&target, None)?;
            let custom = tgt.custom_value()?;
            let catalog = VersionsCatalog::builtin();
            let target_version = tgt.target_version(None);
            // 基座：显式 --base ?: 目标版本解析；无根目录时内嵌兜底
            let base_ref = base.as_deref().or(target_version.as_deref());
            let loaded = bases::load_base(&catalog, base_ref, None)?;
            let base_value = loaded
                .to_value()
                .map_err(|e| CliError::new("parse", format!("基座解析: {e}")))?;
            let cfg = resolved::resolve(
                &base_value,
                &custom,
                &catalog,
                &resolved::ResolveOptions {
                    target_version: target_version.clone(),
                    is_tablet: tablet,
                },
            )
            .with_base_info(
                Some(loaded.snapshot_version.clone()),
                Some(loaded.sha256.clone()),
            );
            let data =
                serde_json::to_value(&cfg).map_err(|e| CliError::new("resolve", format!("{e}")))?;
            let sections: Vec<&str> = cfg
                .keyboard
                .sections
                .iter()
                .map(|s| s.id.as_str())
                .collect();
            let text = match format.as_str() {
                "yaml" => parser::value_to_yaml(&data)
                    .map_err(|e| CliError::new("resolve", format!("{e}")))?,
                "json" => serde_json::to_string_pretty(&data)
                    .map_err(|e| CliError::new("resolve", format!("{e}")))?,
                _ => format!(
                    "Resolved：{} 段 [{}]，unsupported {}，warnings {}",
                    sections.len(),
                    sections.join(", "),
                    cfg.unsupported_fields.len(),
                    cfg.warnings.len()
                ),
            };
            Ok(Output { data, text })
        }
        DocCommand::Validate { target, strict } => {
            let tgt = resolve_target(&target, None)?;
            let value = tgt.custom_value()?;
            let result = validator::validate(&value);
            // 资源引用报告（仅工程目录可扫资源）
            let resources = match &tgt {
                Target::Project(p) => {
                    let rep = xime_layouts::check_resources(&p.dir, &value);
                    json!({
                        "assets": rep.assets.len(),
                        "refs": rep.refs.len(),
                        "totalBytes": rep.total_bytes,
                        "missing": rep.missing,
                        "unreferenced": rep.unreferenced,
                        "invalid": rep.invalid,
                    })
                }
                _ => Value::Null,
            };
            // 版本兼容（目标版本来自工程 meta / 目录 latest）
            let catalog = VersionsCatalog::builtin();
            let target_version = tgt
                .target_version(None)
                .or_else(|| catalog.latest_version().map(|v| v.version.clone()));
            let compat = target_version.as_deref().map(|t| {
                let rep = compat::compat_report(&value, &catalog, t);
                json!({
                    "target": rep.target,
                    "unsupported": rep.unsupported.len(),
                    "unsupportedFields": rep.unsupported,
                    "needsXly": rep.needs_xly,
                    "appVersion": rep.app_version,
                    "resources": rep.resources,
                })
            });
            let data = json!({
                "valid": result.valid,
                "errors": result.errors,
                "warnings": result.warnings,
                "hints": result.hints,
                "resources": resources,
                "compat": compat,
            });
            let hints_note = if result.hints.is_empty() {
                String::new()
            } else {
                format!("，hints {}", result.hints.len())
            };
            let text = format!(
                "{}：{}（errors {}，warnings {}{}）",
                if result.valid { "OK" } else { "INVALID" },
                target,
                result.errors.len(),
                result.warnings.len(),
                hints_note
            );
            if result.valid && !(strict && !result.warnings.is_empty()) {
                Ok(Output { data, text })
            } else {
                // 失败也带 data（errors/warnings 明细，AI 按 path 修正）
                Err(CliError::new("validate", text)
                    .with_data(data)
                    .with_hint("errors/warnings 明细见 data；按 path 定位字段"))
            }
        }
        DocCommand::Compat {
            target,
            target_version,
            prune,
            atomic,
            strict,
        } => {
            let tgt = resolve_target(&target, target_version.as_deref())?;
            let custom = tgt.custom_value()?;
            let catalog = VersionsCatalog::builtin();
            let target_norm = target_version
                .or_else(|| tgt.target_version(None))
                .or_else(|| catalog.latest_version().map(|v| v.version.clone()))
                .ok_or_else(|| CliError::new("version", "无法确定目标版本"))?;
            let report = compat::compat_report(&custom, &catalog, &target_norm);
            let data = serde_json::to_value(&report)
                .map_err(|e| CliError::new("compat", format!("{e}")))?;
            let mut lines = vec![format!(
                "兼容报告 → {}：unsupported {}，resources {}，needs_xly {}，app_version {}",
                report.target,
                report.unsupported.len(),
                report.resources.len(),
                report.needs_xly,
                if report.app_version.satisfied {
                    "满足"
                } else {
                    "不满足"
                }
            )];
            for u in &report.unsupported {
                lines.push(format!(
                    "  unsupported {}（{} @ {}）",
                    u.path, u.feature_id, u.introduced_in
                ));
            }
            if let Some(out) = &prune {
                let (cleaned, removed) = compat::prune_for_target(&custom, &catalog, &target_norm);
                tgt_write(&tgt, &cleaned, Some(out), atomic)?;
                lines.push(format!("  清理 {} 个字段 → {out}", removed.len()));
            }
            let strict_fail =
                strict && (!report.unsupported.is_empty() || !report.app_version.satisfied);
            if strict_fail {
                Err(CliError::incompatible(format!(
                    "{} 个不支持字段 / app_version 不满足（strict）",
                    report.unsupported.len()
                )))
            } else {
                Ok(Output {
                    data,
                    text: lines.join("\n"),
                })
            }
        }
        DocCommand::Diff { a, b } => {
            let va = resolve_target(&a, None)?.custom_value()?;
            let vb = resolve_target(&b, None)?.custom_value()?;
            let mut pa = Vec::new();
            let mut pb = Vec::new();
            xime_versions::collect_key_paths(&va, "", &mut pa);
            xime_versions::collect_key_paths(&vb, "", &mut pb);
            let set_a: std::collections::BTreeSet<&str> = pa.iter().map(|s| s.as_str()).collect();
            let set_b: std::collections::BTreeSet<&str> = pb.iter().map(|s| s.as_str()).collect();
            let added: Vec<&str> = set_b.difference(&set_a).copied().collect();
            let removed: Vec<&str> = set_a.difference(&set_b).copied().collect();
            let mut changed = Vec::new();
            for path in set_a.intersection(&set_b) {
                let (av, bv) = (
                    ops::get_by_pointer(&va, path),
                    ops::get_by_pointer(&vb, path),
                );
                if av != bv {
                    changed.push(json!({ "path": path, "a": av, "b": bv }));
                }
            }
            let data =
                json!({ "a": a, "b": b, "added": added, "removed": removed, "changed": changed });
            let text = format!(
                "diff {a} → {b}：+{} -{} ~{}",
                added.len(),
                removed.len(),
                changed.len()
            );
            Ok(Output { data, text })
        }
        DocCommand::Describe { target, pointer } => {
            let tgt = resolve_target(&target, None)?;
            let target_version = tgt.target_version(None);
            let catalog = VersionsCatalog::builtin();
            let descriptors = parser::get_field_descriptors();
            let descriptor = parser::descriptor_for_path(&descriptors, &pointer).cloned();
            let features = catalog.features_for_path(&pointer);
            let gated: Vec<&xime_versions::Feature> = features
                .iter()
                .copied()
                .filter(|f| {
                    target_version
                        .as_deref()
                        .map(|t| {
                            xime_versions::compare_versions(
                                &f.introduced_in,
                                &xime_versions::normalize_version(t),
                            ) != std::cmp::Ordering::Greater
                        })
                        .unwrap_or(true)
                })
                .collect();
            let data = json!({
                "pointer": pointer,
                "descriptor": descriptor,
                "features": features,
                "supported_at_target": gated.iter().map(|f| f.id.clone()).collect::<Vec<_>>(),
                "target_version": target_version,
            });
            let text = match &descriptor {
                Some(d) => format!("{}（{}）{}：{}", d.path, d.label, d.section, d.description),
                None => format!("{pointer}：无描述符（{} 个特性命中）", features.len()),
            };
            Ok(Output { data, text })
        }
        DocCommand::Schema {
            target,
            section,
            format,
        } => {
            let catalog = VersionsCatalog::builtin();
            let target_norm = target
                .map(|t| xime_versions::normalize_version(&t))
                .or_else(|| catalog.latest_version().map(|v| v.version.clone()));
            let descriptors: Vec<_> = parser::get_field_descriptors()
                .into_iter()
                .filter(|d| section.as_deref().is_none_or(|s| d.section == s))
                .collect();
            let mut rows = Vec::new();
            for d in &descriptors {
                let features = catalog.features_for_path(&d.path);
                let supported = target_norm
                    .as_deref()
                    .map(|t| {
                        features.iter().all(|f| {
                            xime_versions::compare_versions(&f.introduced_in, t)
                                != std::cmp::Ordering::Greater
                        })
                    })
                    .unwrap_or(true);
                rows.push(json!({
                    "path": d.path,
                    "label": d.label,
                    "section": d.section,
                    "fieldType": d.field_type,
                    "description": d.description,
                    "default": d.default,
                    "introduced": features.iter().map(|f| f.introduced_in.clone()).min(),
                    "supported": supported,
                }));
            }
            if format == "tsv" {
                let mut text = String::from("section\tpath\tlabel\ttype\tdefault\n");
                for d in &descriptors {
                    text.push_str(&format!(
                        "{}\t{}\t{}\t{}\t{}\n",
                        d.section, d.path, d.label, d.field_type, d.default
                    ));
                }
                Ok(Output {
                    data: json!({ "fields": rows }),
                    text,
                })
            } else {
                Ok(Output {
                    data: json!({ "target": target_norm, "fields": rows }),
                    text: format!("{} 个字段描述符", rows.len()),
                })
            }
        }
        DocCommand::Actions => {
            let data = json!({
                "actions": gesture::GESTURE_ACTIONS,
                "commands": gesture::COMMAND_VALUES,
                "switch_routes": gesture::SWITCH_ROUTE_VALUES,
                "slots": gesture::GESTURE_SLOTS,
                "style_fields": gesture::STYLE_FIELDS,
                "max_long_press": gesture::MAX_LONG_PRESS_VALUES,
            });
            Ok(Output {
                data,
                text: format!(
                    "动作 {}，命令 {}，槽位 {}（见 docs/action-registry.md）",
                    gesture::GESTURE_ACTIONS.len(),
                    gesture::COMMAND_VALUES.len(),
                    gesture::GESTURE_SLOTS.len()
                ),
            })
        }
    }
}

/// `--key` YAML 键路径解析（语法错误 → usage 错误码）。
fn parse_key_arg(k: &str) -> Result<Vec<KeySeg>, CliError> {
    keypath::parse_key_path(k).map_err(|e| {
        CliError::new("usage", format!("--key 非法: {e}"))
            .with_hint("点分 / [n] 下标 / [\"q\"] 引号键语法；含 `.`/`[` 的键用方括号引号形态")
    })
}

/// key/pointer 互斥解析 →（JSON Pointer，`--key` 来源的 segs）。
fn resolve_key_pointer(
    key: Option<&str>,
    pointer: Option<&str>,
) -> Result<(String, Option<Vec<KeySeg>>), CliError> {
    match (key, pointer) {
        (Some(k), None) => {
            let segs = parse_key_arg(k)?;
            Ok((keypath::segs_to_pointer(&segs), Some(segs)))
        }
        (None, Some(p)) => Ok((p.to_string(), None)),
        (Some(_), Some(_)) => Err(CliError::new(
            "usage",
            "--key 与 --pointer 互斥（任选其一）",
        )),
        (None, None) => Err(CliError::new(
            "usage",
            "缺少 --key 或 --pointer（任选其一）",
        )),
    }
}

/// 按路径写/删值：`--key` 来源走 keypath（严格语义），`--pointer` 走 ops。
fn write_at(
    root: &mut Value,
    pointer: &str,
    segs: Option<&[KeySeg]>,
    value: Option<Value>,
) -> Result<(), CliError> {
    match (segs, value) {
        (Some(segs), Some(v)) => keypath::set_value(root, segs, v)
            .map_err(|e| CliError::new("apply", e.to_string()).with_path(pointer.to_string())),
        (Some(segs), None) => keypath::remove_value(root, segs)
            .map_err(|e| CliError::new("apply", e.to_string()).with_path(pointer.to_string())),
        (None, Some(v)) => ops::apply_ops(
            root,
            &[ops::Op {
                op: "set".into(),
                path: pointer.to_string(),
                value: Some(v),
            }],
        )
        .map_err(|e| CliError::new("apply", e).with_path(pointer.to_string())),
        (None, None) => ops::apply_ops(
            root,
            &[ops::Op {
                op: "remove".into(),
                path: pointer.to_string(),
                value: None,
            }],
        )
        .map_err(|e| CliError::new("apply", e).with_path(pointer.to_string())),
    }
}

/// `--dry-run` 输出（§3.4 冻结）：不落盘；`data.dryRun = {changes,added,removed,changed}`，
/// text 为规范化 YAML 的 unified diff（无变化时提示）。
fn dry_run_output(before: &Value, after: &Value, mut data: Value) -> Output {
    let report = fieldcommit::diff_report(before, after);
    if let Value::Object(m) = &mut data {
        m.insert("dryRun".into(), report.to_json());
    }
    Output {
        data,
        text: diff_text(&report),
    }
}

/// diff 报告 → 人类可读 text（无变化时提示）。
fn diff_text(report: &fieldcommit::DiffReport) -> String {
    if report.text.is_empty() {
        "无变化".to_string()
    } else {
        report.text.clone()
    }
}

/// 乐观锁：写前比对目标文件 sha256（Stdin 目标无源文件 → 跳过）。
fn check_expect_sha256(tgt: &Target, expected: Option<&str>) -> Result<(), CliError> {
    let Some(expected) = expected else {
        return Ok(());
    };
    let path = match tgt {
        Target::Project(p) => p.custom_path.clone(),
        Target::File { path, .. } => path.clone(),
        Target::Stdin { .. } => return Ok(()),
    };
    let bytes = std::fs::read(&path)
        .map_err(|e| CliError::new("io", format!("{}: {e}", path.display())))?;
    let actual = xime_layouts::sha256_hex(&bytes);
    if !actual.eq_ignore_ascii_case(expected.trim()) {
        return Err(CliError::new(
            "sha256-mismatch",
            format!("{}: 期望 {expected}，实际 {actual}", path.display()),
        )
        .with_path(path.display().to_string())
        .with_hint("文件已被修改（乐观锁冲突）；重算哈希后再写入"));
    }
    Ok(())
}

/// 写回目标（-o 覆盖；工程写 custom；文件写文件；stdin 打印）。
fn tgt_write(tgt: &Target, value: &Value, out: Option<&str>, atomic: bool) -> Result<(), CliError> {
    let yaml = parser::value_to_yaml(value).map_err(|e| CliError::new("parse", format!("{e}")))?;
    match (out, tgt) {
        (Some(out), _) => crate::write_output(Some(out), &yaml, atomic),
        (None, Target::Stdin { .. }) => crate::write_output(Some("-"), &yaml, atomic),
        (None, _) => {
            // 写回原路径（Project/File 内部）
            let path = match tgt {
                Target::Project(p) => p.custom_path.clone(),
                Target::File { path, .. } => path.clone(),
                Target::Stdin { .. } => PathBuf::from("-"),
            };
            crate::write_output(Some(path.to_str().unwrap_or("-")), &yaml, atomic)
        }
    }
}

impl CliError {
    fn new_parse(e: String) -> Self {
        CliError::new("ops", e)
    }
    fn new_apply(e: String) -> Self {
        CliError::new("apply", e).with_hint("ops 失败时保留原值")
    }
}

// 未使用导入兜底（Catalog re-export）
