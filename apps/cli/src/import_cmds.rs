//! `import` 子命令：`.yaml` / `.xly` 直接导入为工程（TODO 3.2）。
//!
//! 与模板派生同一套工作副本模型：`.ximecgen/project.toml` +
//! `xime.custom.yaml` + 白名单资源目录。`.xly` 走安全解包
//! （`xime-layouts::unpack_xly`：白名单/扩展名/符号链接/压缩炸弹/总量上限），
//! 被拒条目报告不中断。

use std::path::Path;

use serde_json::json;
use xime_config_core::parser;
use xime_layouts::{looks_like_xly, unpack_xly, XlyLimits};
use xime_versions::Catalog;

use crate::project_cmds::ProjectMeta;
use crate::{CliError, Output};

pub struct ImportArgs {
    pub file: String,
    pub dir: String,
    pub target: Option<String>,
    pub force: bool,
}

pub fn run(args: ImportArgs) -> Result<Output, CliError> {
    let bytes = crate::read_bytes(&args.file)?;
    let label = args.file.clone();
    run_bytes(&label, bytes, args.dir, args.target, args.force)
}

/// 字节输入导入（`template sync --download` 复用）。
pub fn run_bytes(
    label: &str,
    bytes: Vec<u8>,
    dir: String,
    target: Option<String>,
    force: bool,
) -> Result<Output, CliError> {
    let file = label;
    let as_xly = looks_like_xly(&bytes) || file.ends_with(".xly") || file.ends_with(".zip");

    // 目标版本
    let catalog = Catalog::builtin();
    let resolved_target = target
        .or_else(|| catalog.latest_version().map(|v| v.version.clone()))
        .ok_or_else(|| CliError::new("version", "目录无版本条目"))?;
    let resolved_target = xime_versions::normalize_version(&resolved_target);

    // 解包/解析
    let (yaml_text, assets, skipped) = if as_xly {
        let contents = unpack_xly(&bytes, &XlyLimits::default())
            .map_err(|e| CliError::new("xly", format!("{file}: {e}")))?;
        let yaml = contents
            .yaml
            .ok_or_else(|| CliError::new("xly", format!("{file}: 缺根级 xime.custom.yaml")))?;
        let yaml_text = String::from_utf8(yaml)
            .map_err(|e| CliError::new("xly", format!("xime.custom.yaml 非 UTF-8: {e}")))?;
        let assets: Vec<(String, Vec<u8>)> = contents
            .assets
            .into_iter()
            .map(|a| (a.path, a.bytes))
            .collect();
        (yaml_text, assets, contents.skipped)
    } else {
        let text = String::from_utf8(bytes)
            .map_err(|e| CliError::new("parse", format!("{file} 非 UTF-8: {e}")))?;
        parser::yaml_to_value(&text)
            .map_err(|e| CliError::new("parse", format!("导入校验失败: {e}")))?;
        (text, Vec::new(), Vec::new())
    };

    // 已存在工程/custom → 需 --force
    let base = Path::new(&dir);
    if !force
        && (base.join(".ximecgen/project.toml").exists() || base.join("xime.custom.yaml").exists())
    {
        return Err(CliError::new(
            "exists",
            format!("{dir} 已有工程（.ximecgen/project.toml 或 xime.custom.yaml）"),
        )
        .with_hint("--force 覆盖导入"));
    }

    // 工程写入
    std::fs::create_dir_all(base.join(".ximecgen"))
        .map_err(|e| CliError::new("io", format!("{}: {e}", base.display())))?;
    let meta = ProjectMeta {
        schema_version: "ximecgen.project/1".into(),
        target: resolved_target.clone(),
        custom: "xime.custom.yaml".into(),
        template: None,
        created: Some(crate::project_cmds::now_iso()),
    };
    let toml_text =
        toml::to_string_pretty(&meta).map_err(|e| CliError::new("project", format!("{e}")))?;
    std::fs::write(base.join(".ximecgen/project.toml"), toml_text)
        .map_err(|e| CliError::new("io", format!("{}: {e}", base.display())))?;
    let custom_path = base.join(&meta.custom);
    std::fs::write(&custom_path, yaml_text)
        .map_err(|e| CliError::new("io", format!("{}: {e}", custom_path.display())))?;
    for (rel, data) in &assets {
        let dst = base.join(rel);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| CliError::new("io", format!("{}: {e}", parent.display())))?;
        }
        std::fs::write(&dst, data)
            .map_err(|e| CliError::new("io", format!("{}: {e}", dst.display())))?;
    }

    let format = if as_xly { "xly" } else { "yaml" };
    Ok(Output {
        data: json!({
            "dir": dir,
            "format": format,
            "target": resolved_target,
            "custom": custom_path.display().to_string(),
            "assets": assets.len(),
            "skipped": skipped.iter().map(|(p, w)| json!({"path": p, "why": w})).collect::<Vec<_>>(),
        }),
        text: format!(
            "已导入 {file}（{format}）→ 工程 {dir}（目标 {resolved_target}，资源 {}{}）",
            assets.len(),
            if skipped.is_empty() {
                String::new()
            } else {
                format!("，拒绝 {} 条目", skipped.len())
            }
        ),
    })
}
