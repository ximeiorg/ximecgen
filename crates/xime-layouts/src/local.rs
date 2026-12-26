//! 本地模板库（另存为新模板 / 重置为模板；计划 §3.3.5）。
//!
//! store 目录：`$XIMECGEN_TEMPLATES` > `$XDG_DATA_HOME/ximecgen/templates` >
//! `~/.local/share/ximecgen/templates`。每模板一子目录：
//! `xime.custom.yaml` + 白名单资源 + `template.json`（标题/描述/来源 id）。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Template;

/// 模板附档（`template.json`）。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LocalMeta {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// 派生来源模板（内置 id）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived_from: Option<String>,
    /// `metadata.app_version` 原值。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
}

/// store 根目录（缺省推断）。
pub fn store_dir() -> Option<PathBuf> {
    if let Some(v) = std::env::var_os("XIMECGEN_TEMPLATES") {
        return Some(PathBuf::from(v));
    }
    if let Some(v) = std::env::var_os("XDG_DATA_HOME") {
        return Some(PathBuf::from(v).join("ximecgen/templates"));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share/ximecgen/templates"))
}

/// 扫描本地 store → Template 列表（目录名 = id；无 xime.custom.yaml 跳过）。
pub fn load_local(store_root: &Path) -> Vec<Template> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(store_root) else {
        return out;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let config = dir.join("xime.custom.yaml");
        if !config.is_file() {
            continue;
        }
        let id = entry.file_name().to_string_lossy().to_string();
        let meta: LocalMeta = std::fs::read_to_string(dir.join("template.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| LocalMeta {
                id: id.clone(),
                title: id.clone(),
                ..Default::default()
            });
        // 资源清单（store 根相对路径）
        let mut assets = Vec::new();
        for sub in ["sounds", "themes", "fonts"] {
            let base = dir.join(sub);
            if base.is_dir() {
                collect(&base, &dir, &mut assets);
            }
        }
        assets.sort();
        let config_text = std::fs::read_to_string(&config).ok();
        let app_version_raw = config_text.as_deref().and_then(|text| {
            xime_config_core::parser::yaml_to_value(text)
                .ok()
                .and_then(|v| {
                    v.pointer("/metadata/app_version")
                        .and_then(|x| x.as_str())
                        .map(str::to_string)
                })
        });
        let min_app_version = app_version_raw.as_deref().map(|c| {
            c.trim()
                .trim_start_matches(">=")
                .trim_start_matches('>')
                .trim()
                .to_string()
        });
        out.push(Template {
            id: id.clone(),
            title: if meta.title.is_empty() {
                id.clone()
            } else {
                meta.title
            },
            description: meta.description.clone(),
            tags: vec!["本地".into()],
            primary_color: None,
            keyboard_scope: vec![],
            source: crate::TemplateSource::Local,
            preview_image: None,
            preview_images: vec![],
            config_path: format!("{id}/xime.custom.yaml"),
            assets,
            app_version_raw,
            min_app_version,
            license: None,
        });
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

fn collect(dir: &Path, root: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, root, out);
        } else if let Ok(rel) = path.strip_prefix(root) {
            // 模板目录相对路径（如 sounds/piano/c4.ogg）
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// 模板 id 安全校验（单段目录名；禁止路径分隔/穿越/隐藏空名）。
pub fn valid_template_id(id: &str) -> bool {
    !id.is_empty()
        && id != "."
        && id != ".."
        && !id.starts_with('.')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// 保存本地模板：custom + 资源 + template.json。
pub fn save_local(
    store_root: &Path,
    meta: &LocalMeta,
    config_text: &str,
    assets: &[(&str, &[u8])],
) -> Result<(), String> {
    if !valid_template_id(&meta.id) {
        return Err(format!("非法模板 id：{}", meta.id));
    }
    for (rel, _) in assets {
        if rel.is_empty()
            || rel.starts_with('/')
            || rel.contains('\\')
            || rel
                .split('/')
                .any(|s| s.is_empty() || s == "." || s == "..")
        {
            return Err(format!("非法资源路径：{rel}"));
        }
    }
    let dir = store_root.join(&meta.id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    std::fs::write(dir.join("xime.custom.yaml"), config_text)
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    let json = serde_json::to_string_pretty(meta).map_err(|e| format!("{e}"))?;
    std::fs::write(dir.join("template.json"), json)
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    for (rel, bytes) in assets {
        let dst = dir.join(rel);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&dst, bytes).map_err(|e| format!("{}: {e}", dst.display()))?;
    }
    Ok(())
}

/// 本地模板资源字节读取（`<store>/<id>/<rel>`）。
pub fn local_asset(store_root: &Path, id: &str, rel: &str) -> Option<Vec<u8>> {
    if !valid_template_id(id)
        || rel.is_empty()
        || rel.starts_with('/')
        || rel.contains('\\')
        || rel
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == "..")
    {
        return None;
    }
    std::fs::read(store_root.join(id).join(rel)).ok()
}

/// 本地模板配置文本。
pub fn local_config_text(store_root: &Path, id: &str) -> Option<String> {
    if !valid_template_id(id) {
        return None;
    }
    std::fs::read_to_string(store_root.join(id).join("xime.custom.yaml")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal_ids_and_asset_paths() {
        assert!(valid_template_id("my-theme_1"));
        assert!(!valid_template_id("../evil"));
        assert!(!valid_template_id("a/b"));
        assert!(!valid_template_id(".."));
        assert!(!valid_template_id(""));
        let root = std::env::temp_dir().join(format!("xime-local-test-{}", std::process::id()));
        let meta = LocalMeta {
            id: "../evil".into(),
            ..Default::default()
        };
        assert!(save_local(
            &root,
            &meta,
            "metadata: {}
",
            &[]
        )
        .is_err());
        let meta = LocalMeta {
            id: "ok".into(),
            ..Default::default()
        };
        assert!(save_local(
            &root,
            &meta,
            "metadata: {}
",
            &[("../x", b"x")]
        )
        .is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
