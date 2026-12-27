//! 模板索引缓存与同步编排（parity plan §3.3/§4.3）+ 本地模板存取。
//!
//! `$XIMECGEN_HOME/template_index.yaml` 为桌面设置对话框「同步模板索引」与
//! `xcg template sync` 共用的缓存文件。源解析顺序：显式 `--index`
//! ?: `settings.template_source` ?: 内置默认 URL（[`DEFAULT_INDEX_URL`]）。
//!
//! 模式：缺省拉取源并刷新缓存（拉取失败回落缓存并带 warning）；
//! `--offline` 只读缓存；`--refresh` 强制拉取（失败即错，不回落）。
//!
//! 本地模板：[`save_as_template`]（工程 → store，CLI `template save-as` 与
//! 桌面菜单同源）与 [`reset_from_template`]（工程 → 恢复模板派生原样，
//! CLI `project reset-template` 与桌面菜单同源）。

use std::path::{Path, PathBuf};

use crate::paths::XimeHome;
use crate::session::ProjectMeta;
use crate::settings;
use xime_config_core::parser;
use xime_layouts::{
    builtin::builtin_library,
    local::{self, LocalMeta},
};

/// 同步模式（`--offline` / `--refresh`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SyncMode {
    /// 拉取源 → 刷新缓存；失败回落缓存（带 warning）。
    #[default]
    Fetch,
    /// 只读缓存（不碰网络）。
    Offline,
    /// 强制拉取（失败即错，不回落缓存）。
    Refresh,
}

/// 同步结果。
#[derive(Debug, Clone)]
pub struct SyncedIndex {
    /// 索引 YAML 文本。
    pub text: String,
    /// 解析后的源（URL 或本地路径）。
    pub source: String,
    /// 是否来自本地缓存（`--offline` 或拉取失败回落）。
    pub from_cache: bool,
    /// 缓存文件路径（无 [`XimeHome`] 时 None）。
    pub cache: Option<String>,
    /// 拉取失败回落缓存时的警告（仅 `from_cache` 且非 offline）。
    pub warning: Option<String>,
}

/// 同步错误（CLI 映射退出码/错误码；桌面映射 String）。
#[derive(Debug, Clone)]
pub enum TemplatesError {
    /// `--offline` 且无缓存文件。
    NoCache,
    /// 源拉取失败（message 含来源）。
    Fetch { source: String, message: String },
    /// 缓存读写失败。
    Io { path: String, message: String },
    /// 本地模板 store 操作失败（另存/重置/解析）。
    Store(String),
}

impl TemplatesError {
    /// 单行描述。
    pub fn message(&self) -> String {
        match self {
            Self::NoCache => "无模板索引缓存（--offline；先不带 --offline 同步一次）".into(),
            Self::Fetch { message, .. } => message.clone(),
            Self::Io { path, message } => format!("{path}: {message}"),
            Self::Store(m) => m.clone(),
        }
    }
}

impl std::fmt::Display for TemplatesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

/// 缓存文件路径（`$XIMECGEN_HOME/template_index.yaml`）。
pub fn cache_path() -> Option<PathBuf> {
    XimeHome::detect().map(|h| h.template_index())
}

/// 读缓存（缺失/不可读 → None）。
pub fn cache_load() -> Option<String> {
    cache_path().and_then(|p| std::fs::read_to_string(p).ok())
}

/// 写缓存（父目录自动创建）。
pub fn cache_write(text: &str) -> Result<(), TemplatesError> {
    let Some(path) = cache_path() else {
        return Ok(());
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| TemplatesError::Io {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;
    }
    std::fs::write(&path, text).map_err(|e| TemplatesError::Io {
        path: path.display().to_string(),
        message: e.to_string(),
    })
}

/// 源解析：显式 ?: `settings.template_source` ?: 默认 URL。
pub fn resolve_source(explicit: Option<&str>) -> String {
    explicit
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            let s = settings::load();
            (!s.template_source.trim().is_empty()).then(|| s.template_source.clone())
        })
        .unwrap_or_else(|| xime_layouts::remote::DEFAULT_INDEX_URL.to_string())
}

/// 同步索引（[`SyncMode`] 语义见模块头）。
pub fn sync(explicit: Option<&str>, mode: SyncMode) -> Result<SyncedIndex, TemplatesError> {
    let source = resolve_source(explicit);
    let cache = cache_path().map(|p| p.display().to_string());
    if mode == SyncMode::Offline {
        let text = cache_load().ok_or(TemplatesError::NoCache)?;
        return Ok(SyncedIndex {
            text,
            source,
            from_cache: true,
            cache,
            warning: None,
        });
    }
    match xime_layouts::remote::load_index_text(&source) {
        Ok(text) => {
            // 缓存写失败不拦主流程（非关键路径），但报告出来
            let warning = cache_write(&text).err().map(|e| e.message());
            Ok(SyncedIndex {
                text,
                source,
                from_cache: false,
                cache,
                warning,
            })
        }
        Err(e) => {
            if mode == SyncMode::Refresh {
                return Err(TemplatesError::Fetch { source, message: e });
            }
            match cache_load() {
                Some(text) => Ok(SyncedIndex {
                    text,
                    source,
                    from_cache: true,
                    cache,
                    warning: Some(format!("拉取失败，使用本地缓存：{e}")),
                }),
                None => Err(TemplatesError::Fetch { source, message: e }),
            }
        }
    }
}

/// 另存为本地模板的报告。
#[derive(Debug, Clone, PartialEq)]
pub struct SaveAsTemplateReport {
    /// store 根目录。
    pub store: PathBuf,
    /// 新模板 id。
    pub id: String,
    /// 落盘资源数。
    pub assets: usize,
}

/// 重置为模板的报告。
#[derive(Debug, Clone, PartialEq)]
pub struct ResetTemplateReport {
    /// 模板 id（`project.toml.template`）。
    pub template: String,
    /// 恢复的资源数。
    pub assets: usize,
}

/// 工程 → 本地 store 另存为模板：custom 原样 + 白名单资源 + 元数据
/// （`derived_from` 记录派生链、`app_version` 从 custom 提取）。
pub fn save_as_template(
    dir: &Path,
    id: &str,
    title: Option<&str>,
    description: Option<&str>,
) -> Result<SaveAsTemplateReport, TemplatesError> {
    let store = local::store_dir()
        .ok_or_else(|| TemplatesError::Store("模板 store 目录未知（HOME/XDG 均缺失）".into()))?;
    let meta = read_project_meta(dir)?;
    let custom_text =
        std::fs::read_to_string(dir.join(&meta.custom)).map_err(|e| TemplatesError::Io {
            path: dir.join(&meta.custom).display().to_string(),
            message: e.to_string(),
        })?;
    let assets = crate::device::collect_project_assets(dir).map_err(|e| TemplatesError::Io {
        path: dir.display().to_string(),
        message: e.message(),
    })?;
    let app_version = parser::yaml_to_value(&custom_text).ok().and_then(|v| {
        v.pointer("/metadata/app_version")
            .and_then(|x| x.as_str())
            .map(str::to_string)
    });
    let lmeta = LocalMeta {
        id: id.to_string(),
        title: title.unwrap_or(id).to_string(),
        description: description.unwrap_or_default().to_string(),
        derived_from: meta.template.clone(),
        app_version,
    };
    let refs: Vec<(&str, &[u8])> = assets
        .iter()
        .map(|(p, b)| (p.as_str(), b.as_slice()))
        .collect();
    local::save_local(&store, &lmeta, &custom_text, &refs).map_err(TemplatesError::Store)?;
    Ok(SaveAsTemplateReport {
        store,
        id: id.to_string(),
        assets: refs.len(),
    })
}

/// 工程恢复为模板派生原样：`project.toml.template` → 模板文件
/// （内置库优先，本地 store 兜底）→ custom 原样写 + 资源白名单覆盖写
/// （模板没有的资源不删，多余走 resource remove）。
pub fn reset_from_template(dir: &Path) -> Result<ResetTemplateReport, TemplatesError> {
    let meta = read_project_meta(dir)?;
    let template_id = meta.template.clone().ok_or_else(|| {
        TemplatesError::Store("非模板派生工程（无 project.toml.template 记录）".into())
    })?;
    let files = resolve_template_files(&template_id)?;
    let custom_path = dir.join(&meta.custom);
    std::fs::write(&custom_path, &files.config_text).map_err(|e| TemplatesError::Io {
        path: custom_path.display().to_string(),
        message: e.to_string(),
    })?;
    let prefix = format!("{template_id}/");
    let mut restored = 0usize;
    for (rel, bytes) in &files.assets {
        let rel_dst = rel.strip_prefix(&prefix).unwrap_or(rel);
        let dst = dir.join(rel_dst);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent).map_err(|e| TemplatesError::Io {
                path: parent.display().to_string(),
                message: e.to_string(),
            })?;
        }
        std::fs::write(&dst, bytes).map_err(|e| TemplatesError::Io {
            path: dst.display().to_string(),
            message: e.to_string(),
        })?;
        restored += 1;
    }
    Ok(ResetTemplateReport {
        template: template_id,
        assets: restored,
    })
}

/// 模板文件（custom + 资源；资源 rel 带 `<id>/` 前缀，调用方自 strip）。
struct TemplateFiles {
    config_text: String,
    assets: Vec<(String, Vec<u8>)>,
}

/// 模板文件解析：内置库优先 → 本地 store 兜底。
fn resolve_template_files(id: &str) -> Result<TemplateFiles, TemplatesError> {
    let lib = builtin_library();
    if let Some(t) = lib.get(id) {
        let config_text = lib
            .config_text(t)
            .map(str::to_string)
            .ok_or_else(|| TemplatesError::Store(format!("快照缺 {}", t.config_path)))?;
        let assets = t
            .assets
            .iter()
            .filter_map(|rel| lib.file_bytes(rel).map(|b| (rel.clone(), b.to_vec())))
            .collect();
        return Ok(TemplateFiles {
            config_text,
            assets,
        });
    }
    let store = local::store_dir()
        .ok_or_else(|| TemplatesError::Store("模板 store 目录未知（HOME/XDG 均缺失）".into()))?;
    if let Some(t) = local::load_local(&store).iter().find(|t| t.id == id) {
        let config_text = local::local_config_text(&store, id)
            .ok_or_else(|| TemplatesError::Store(format!("本地模板 {id} 配置缺失")))?;
        let assets: Vec<(String, Vec<u8>)> = t
            .assets
            .iter()
            .filter_map(|rel| local::local_asset(&store, id, rel).map(|b| (rel.clone(), b)))
            .collect();
        return Ok(TemplateFiles {
            config_text,
            assets,
        });
    }
    Err(TemplatesError::Store(format!(
        "模板 `{id}` 不存在（内置库与本地 store 均无）"
    )))
}

/// 工程 meta 读取（`.ximecgen/project.toml`）。
fn read_project_meta(dir: &Path) -> Result<ProjectMeta, TemplatesError> {
    let path = dir.join(".ximecgen/project.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| TemplatesError::Io {
        path: path.display().to_string(),
        message: e.to_string(),
    })?;
    toml::from_str(&text).map_err(|e| TemplatesError::Io {
        path: path.display().to_string(),
        message: format!("project.toml: {e}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil;

    /// 本地索引样本（避免测试碰网络）。
    fn sample() -> String {
        "indexVersion: 1\nupdatedAt: '2026-12-01'\nlayouts:\n  - id: demo\n    name: Demo\n    author: t\n    description: d\n    tags: []\n    requiresSchemes: []\n    screenshots: []\n    versions: []\n".into()
    }

    #[test]
    fn resolve_source_priority() {
        testutil::with_home("tpl-source", |_home| {
            // 默认 URL
            assert_eq!(
                resolve_source(None),
                xime_layouts::remote::DEFAULT_INDEX_URL
            );
            // settings.template_source 覆盖
            let mut s = settings::load();
            settings::set(&mut s, "template-source", "https://example.com/i.yaml").unwrap();
            settings::save(&s);
            assert_eq!(resolve_source(None), "https://example.com/i.yaml");
            // 显式覆盖
            assert_eq!(resolve_source(Some("/tmp/x.yaml")), "/tmp/x.yaml");
            // 空白显式 = 未给
            assert_eq!(resolve_source(Some("  ")), "https://example.com/i.yaml");
        });
    }

    #[test]
    fn fetch_writes_cache_and_offline_reads_it() {
        testutil::with_home("tpl-cache", |_home| {
            // 首次同步（本地路径源）→ 写缓存
            let src = std::env::temp_dir().join("ximecgen-ws-tpl-index.yaml");
            std::fs::write(&src, sample()).unwrap();
            let out = sync(Some(src.to_str().unwrap()), SyncMode::Fetch).unwrap();
            assert!(!out.from_cache);
            assert!(out.text.contains("demo"));
            let cached = cache_load().expect("缓存已写");
            assert!(cached.contains("demo"));
            std::fs::remove_file(&src).unwrap();

            // offline 读缓存（源已删，不碰网络）
            let out2 = sync(Some(src.to_str().unwrap()), SyncMode::Offline).unwrap();
            assert!(out2.from_cache);
            assert!(out2.text.contains("demo"));

            // 无缓存 + offline → NoCache
            cache_path().map(|p| std::fs::remove_file(p).ok());
            assert!(matches!(
                sync(Some(src.to_str().unwrap()), SyncMode::Offline),
                Err(TemplatesError::NoCache)
            ));

            // 源失效 + Fetch → 回落缓存；无缓存 → Fetch 错误
            std::fs::write(&src, sample()).unwrap();
            sync(Some(src.to_str().unwrap()), SyncMode::Fetch).unwrap();
            std::fs::remove_file(&src).unwrap();
            let back = sync(Some(src.to_str().unwrap()), SyncMode::Fetch).unwrap();
            assert!(back.from_cache && back.warning.is_some());
            let forced = sync(Some(src.to_str().unwrap()), SyncMode::Refresh);
            assert!(matches!(forced, Err(TemplatesError::Fetch { .. })));
            let _ = std::fs::remove_file(&src);
        });
    }

    /// 另存为本地模板：store 落 custom + template.json + 资源；派生链记录。
    #[test]
    fn save_as_template_writes_store() {
        testutil::with_home("tpl-saveas", |home| {
            let dir = testutil::tmp_project(
                home,
                "proj",
                "metadata:\n  app_name: T\n  app_version: '>=3.5.0'\n",
            );
            let r = save_as_template(&dir, "my_tpl", Some("我的模板"), None).unwrap();
            assert_eq!(r.id, "my_tpl");
            assert!(r.store.join("my_tpl/xime.custom.yaml").is_file());
            let meta: serde_json::Value = serde_json::from_str(
                &std::fs::read_to_string(r.store.join("my_tpl/template.json")).unwrap(),
            )
            .unwrap();
            assert_eq!(meta["title"], "我的模板");
            assert_eq!(meta["app_version"], ">=3.5.0");
            // 无派生记录 → derived_from 省略（skip_serializing_if）
            assert!(meta.get("derived_from").is_none());
        });
    }

    /// 重置为模板：内置模板原样恢复；无 template 记录 → Store 错误。
    #[test]
    fn reset_from_template_restores() {
        testutil::with_home("tpl-reset", |home| {
            // 无记录 → 错
            let dir = testutil::tmp_project(home, "plain", "keyboard: {}\n");
            let err = reset_from_template(&dir).unwrap_err();
            assert!(
                matches!(&err, TemplatesError::Store(m) if m.contains("非模板派生")),
                "{err}"
            );

            // piano 派生 + 编辑 + 重置 → 原样恢复
            let dir = testutil::tmp_project(home, "piano", "# 编辑痕迹\nkeyboard: {}\n");
            std::fs::write(
                dir.join(".ximecgen/project.toml"),
                "schemaVersion = \"ximecgen.project/1\"\ntarget = \"latest\"\ncustom = \"xime.custom.yaml\"\ntemplate = \"piano\"\n",
            )
            .unwrap();
            let r = reset_from_template(&dir).unwrap();
            assert_eq!(r.template, "piano");
            assert!(r.assets > 0, "资源恢复: {r:?}");
            let text = std::fs::read_to_string(dir.join("xime.custom.yaml")).unwrap();
            assert!(!text.contains("编辑痕迹"), "配置应恢复模板原样");
        });
    }
}
