//! 模板索引缓存与同步编排（parity plan §3.3/§4.3）。
//!
//! `$XIMECGEN_HOME/template_index.yaml` 为桌面设置对话框「同步模板索引」与
//! `xcg template sync` 共用的缓存文件。源解析顺序：显式 `--index`
//! ?: `settings.template_source` ?: 内置默认 URL（[`DEFAULT_INDEX_URL`]）。
//!
//! 模式：缺省拉取源并刷新缓存（拉取失败回落缓存并带 warning）；
//! `--offline` 只读缓存；`--refresh` 强制拉取（失败即错，不回落）。

use std::path::PathBuf;

use crate::paths::XimeHome;
use crate::settings;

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
}

impl TemplatesError {
    /// 单行描述。
    pub fn message(&self) -> String {
        match self {
            Self::NoCache => "无模板索引缓存（--offline；先不带 --offline 同步一次）".into(),
            Self::Fetch { message, .. } => message.clone(),
            Self::Io { path, message } => format!("{path}: {message}"),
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
}
