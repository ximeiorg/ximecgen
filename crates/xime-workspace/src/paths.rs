//! 共享用户状态目录（计划 §3.3）：`XIMECGEN_HOME` 环境变量覆盖，
//! 缺省 `$HOME/.local/share/ximecgen`。工程外写入仅限本目录 + 工程内
//! `.ximecgen/` 元数据 + 显式输出路径。测试用临时 `XIMECGEN_HOME` 隔离。

use std::path::{Path, PathBuf};

/// 用户状态根（settings/模板索引/本地模板库）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XimeHome {
    pub root: PathBuf,
}

impl XimeHome {
    /// `XIMECGEN_HOME` ?: `$HOME/.local/share/ximecgen`（无 HOME → None）。
    pub fn detect() -> Option<Self> {
        if let Some(h) = std::env::var_os("XIMECGEN_HOME") {
            return Some(Self {
                root: PathBuf::from(h),
            });
        }
        std::env::var_os("HOME").map(|h| Self {
            root: PathBuf::from(h).join(".local/share/ximecgen"),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// 共享应用设置（默认设备、模板源等）。
    pub fn settings(&self) -> PathBuf {
        self.root.join("settings.json")
    }

    /// 模板索引缓存（桌面与 `template sync` 共用）。
    pub fn template_index(&self) -> PathBuf {
        self.root.join("template_index.yaml")
    }

    /// 本地模板库（`XIMECGEN_TEMPLATES` 覆盖优先）。
    pub fn templates(&self) -> PathBuf {
        std::env::var_os("XIMECGEN_TEMPLATES")
            .map(PathBuf::from)
            .unwrap_or_else(|| self.root.join("templates"))
    }
}

/// 工程元数据目录（`.ximecgen/`）。
pub fn project_meta_dir(project: &Path) -> PathBuf {
    project.join(".ximecgen")
}
