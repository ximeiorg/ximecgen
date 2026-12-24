//! 模板库与布局包（计划 §3.3，TODO 阶段 3 实现）。
//!
//! - 内置 `Xime-layouts` 快照（15 模板，GPL-3.0，来源记录见
//!   `fixtures/xime-layouts/SOURCE.json`）—— [`builtin`] 内嵌索引；
//! - 模板模型与索引、远端 `index.ximei.me` 兼容、GitHub Release 附件；
//! - 直接导入 `.yaml` / `.xly`（安全解包）→ 工作副本 → 导出。

use serde::{Deserialize, Serialize};

pub mod assets;
pub mod builtin;
pub mod local;
pub mod remote;
pub mod xly;

pub use assets::{
    check_resources, collect_refs, scan_assets, AssetEntry, AssetKind, ResourceRef, ResourceReport,
};
pub use builtin::{builtin_library, sha256_hex, BuiltinLibrary};
pub use local::{load_local, local_asset, local_config_text, save_local, LocalMeta};
pub use remote::{
    parse_remote_index, parse_remote_index_yaml, RemoteDownload, RemoteIndex, RemoteLayout,
    RemoteVersion,
};
pub use xly::{
    asset_ext_allowed, export_bundle, export_xly, looks_like_xly, unpack_xly, XlyAsset,
    XlyContents, XlyLimits,
};

/// 内置快照许可（GPL-3.0，上游 ximeiorg/xime-layouts）。
pub const BUILTIN_LICENSE: &str = "GPL-3.0";
/// 内置快照默认来源 commit（SOURCE.json 缺失时兜底）。
pub const DEFAULT_SOURCE_COMMIT: &str = "2e7b31cb4297c9acf1fd43ceba28af4d795341c6";

/// 模板来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TemplateSource {
    /// 随应用内置的 Xime-layouts 快照。
    Builtin,
    /// 远端索引/Release 下载。
    Remote,
    /// 用户本地导入。
    Local,
}

/// 模板条目（计划 §3.3.1）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Template {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// 风格标签。
    #[serde(default)]
    pub tags: Vec<String>,
    /// 主色（0xRRGGBB，卡片展示）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_color: Option<u32>,
    /// 覆盖键盘范围（从配置 `keyboard.*` 段推导：qwerty / t9 …）。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keyboard_scope: Vec<String>,
    pub source: TemplateSource,
    /// 首张预览图（卡片缩略；快照相对路径，不进布局包）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_image: Option<String>,
    /// 全部预览图。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preview_images: Vec<String>,
    /// 配置 yaml 路径（快照相对路径）。
    pub config_path: String,
    /// 资源清单（`sounds/ themes/ fonts/` 白名单，快照相对路径）。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assets: Vec<String>,
    /// `metadata.app_version` 原始约束（如 `">=3.6.1"`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_version_raw: Option<String>,
    /// 最低 Xime 版本（约束解析后，如 `3.6.1`）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_app_version: Option<String>,
    /// 目录内第三方 LICENSE（number_rows / wubi_compact）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
}

impl Template {
    /// 兼容性判定：目标版本满足 `metadata.app_version` 约束。
    /// `target` 为目录解析后的版本；无约束恒兼容。
    pub fn compatible_with(&self, target: &str) -> bool {
        match &self.min_app_version {
            Some(min) => xime_versions::check_version_constraint(
                &format!(">={min}"),
                &xime_versions::normalize_version(target),
            ),
            None => true,
        }
    }
}

/// 布局包载荷（`.xly` = zip：根级 `xime.custom.yaml` + 白名单资源目录）。
#[derive(Debug, Clone, PartialEq)]
pub struct XlyPackage {
    /// 资源清单（相对路径）。
    pub entries: Vec<String>,
    pub yaml: Vec<u8>,
}

/// `.xly` 白名单（计划 §3.3.4）。
pub const XLY_ASSET_DIRS: &[&str] = &["sounds", "themes", "fonts"];

/// 安全校验入口（阶段 3.3 实现：拒绝绝对路径、`..`、符号链接、超限、压缩炸弹）。
pub fn validate_xly_entry(path: &str, size: u64) -> Result<(), String> {
    if path.starts_with('/') || path.contains("\\") {
        return Err(format!("绝对路径: {path}"));
    }
    if path.split('/').any(|seg| seg == "..") {
        return Err(format!("路径穿越: {path}"));
    }
    let top = path.split('/').next().unwrap_or("");
    let allowed = top == "xime.custom.yaml" || XLY_ASSET_DIRS.contains(&top);
    if !allowed {
        return Err(format!("非白名单目录/文件: {path}"));
    }
    const MAX_ENTRY: u64 = 64 * 1024 * 1024; // 单资源 64MiB 上限
    if size > MAX_ENTRY {
        return Err(format!("资源超限: {path} ({size} bytes)"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xly_entry_whitelist() {
        assert!(validate_xly_entry("xime.custom.yaml", 100).is_ok());
        assert!(validate_xly_entry("sounds/piano/a.ogg", 100).is_ok());
        assert!(validate_xly_entry("themes/bg.png", 100).is_ok());
        assert!(validate_xly_entry("fonts/Key.ttf", 100).is_ok());
        assert!(validate_xly_entry("images/preview.png", 100).is_err());
        assert!(validate_xly_entry("../evil.yaml", 100).is_err());
        assert!(validate_xly_entry("/etc/passwd", 100).is_err());
        assert!(validate_xly_entry("themes/../../evil", 100).is_err());
        assert!(validate_xly_entry("sounds/big.ogg", 70 * 1024 * 1024).is_err());
    }
}
