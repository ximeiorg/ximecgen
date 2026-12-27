//! 远端模板索引（`index.ximei.me/layouts/index.yaml` 兼容；计划 §3.3.1）。
//!
//! 索引由上游 CI 生成：`index_version` / `updated_at` / `layouts[]`，每条目
//! 含版本历史与 Release 附件（`xime.custom.yaml` 单文件或 `.zip` 布局包，
//! 带 sha256/sizeBytes）。模型解析 + 索引拉取（URL / 本地路径），离线可用。

use serde::{Deserialize, Serialize};

/// 远端索引根。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteIndex {
    #[serde(default, rename = "index_version")]
    pub index_version: u32,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub layouts: Vec<RemoteLayout>,
}

/// 远端模板条目。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteLayout {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub repo: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    /// `appVersion` 约束（如 `">=3.5.0"`）。
    #[serde(default, rename = "appVersion")]
    pub app_version: Option<String>,
    #[serde(default)]
    pub requires_schemes: Vec<String>,
    #[serde(default)]
    pub screenshots: Vec<String>,
    /// 使用警告（索引可选字段）。
    #[serde(default)]
    pub warning: Option<String>,
    #[serde(default, rename = "currentVersion")]
    pub current_version: Option<String>,
    #[serde(default)]
    pub versions: Vec<RemoteVersion>,
}

impl RemoteLayout {
    /// 当前版本条目（`currentVersion` 命中，否则首个）。
    pub fn current(&self) -> Option<&RemoteVersion> {
        self.versions
            .iter()
            .find(|v| Some(v.version.as_str()) == self.current_version.as_deref())
            .or(self.versions.first())
    }
}

/// 版本条目。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteVersion {
    pub version: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub changelog: String,
    #[serde(default, rename = "downloadUrl")]
    pub downloads: Vec<RemoteDownload>,
}

/// Release 附件下载项。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteDownload {
    pub url: String,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default, rename = "sizeBytes")]
    pub size_bytes: Option<u64>,
    #[serde(default)]
    #[allow(dead_code)]
    pub size: Option<String>,
}

/// 解析远端索引（YAML Value → 结构）。
pub fn parse_remote_index(value: &serde_json::Value) -> Result<RemoteIndex, String> {
    serde_json::from_value(value.clone()).map_err(|e| format!("索引解析失败: {e}"))
}

/// 从 YAML 文本解析。
pub fn parse_remote_index_yaml(text: &str) -> Result<RemoteIndex, String> {
    let value =
        xime_config_core::parser::yaml_to_value(text).map_err(|e| format!("YAML 解析失败: {e}"))?;
    parse_remote_index(&value)
}

/// 默认远端索引地址。
pub const DEFAULT_INDEX_URL: &str = "https://index.ximei.me/layouts/index.yaml";

/// 读取索引文本：`http(s)://` 走网络（ureq），否则按本地文件路径读取。
pub fn load_index_text(source: &str) -> Result<String, String> {
    if source.starts_with("http://") || source.starts_with("https://") {
        ureq::get(source)
            .call()
            .map_err(|e| format!("{source}: {e}"))?
            .into_string()
            .map_err(|e| format!("{source}: {e}"))
    } else {
        std::fs::read_to_string(source).map_err(|e| format!("{source}: {e}"))
    }
}
