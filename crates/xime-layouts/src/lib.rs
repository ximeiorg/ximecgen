//! 模板库与布局包（计划 §3.3，TODO 阶段 3 实现）。
//!
//! - 内置 `Xime-layouts` 快照（15 模板，GPL-3.0，来源记录见 `fixtures/xime-layouts/SOURCE.json`）。
//! - 模板模型与索引、远端 `index.ximei.me` 兼容、GitHub Release 附件。
//! - 直接导入 `.yaml` / `.xly`（安全解包）→ 工作副本 → 导出。

use serde::{Deserialize, Serialize};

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
    #[serde(default)]
    pub primary_color: Option<u32>,
    /// 覆盖键盘范围（`qwerty` / `t9` …）。
    #[serde(default)]
    pub keyboard_scope: Vec<String>,
    pub source: TemplateSource,
    /// 预览图（资源索引内路径，不进布局包）。
    #[serde(default)]
    pub preview_image: Option<String>,
    /// 配置 yaml 路径。
    pub config_path: String,
    /// 资源目录（themes/ fonts/ sounds/）。
    #[serde(default)]
    pub assets_dir: Option<String>,
    /// 来自 `metadata.app_version` 的最低 Xime 版本（如 `3.5.0`）。
    #[serde(default)]
    pub min_app_version: Option<String>,
}

/// 内置库索引（随应用打包，离线可用）。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BuiltinLibrary {
    pub templates: Vec<Template>,
    /// 上游来源 commit（GPL-3.0 归属）。
    pub source_commit: Option<String>,
    pub license: String,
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
