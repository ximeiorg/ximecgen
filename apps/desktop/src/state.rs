// 骨架期（4.1）：多数项在 4.2/4.3 接入后使用
#![allow(dead_code)]

//! 应用状态模型（阶段 4.1）：工程加载、模板列表、页签/布局状态、UI 偏好。
//!
//! 工程模型与 CLI 对齐：目录 = `xime.custom.yaml` + 白名单资源目录
//! （`sounds/ themes/ fonts/`）+ `.ximecgen/project.toml`（元数据不进导出）。

use std::path::{Path, PathBuf};

use gpui_kit::SharedString;
use serde::{Deserialize, Serialize};
use xime_workspace::session::{ProjectSession, SaveMode};

/// 工程元数据（`.ximecgen/project.toml`；与 CLI 共享 `xime-workspace::session`
/// 类型，序列化键 `schemaVersion`，读时兼容旧文件小写 `schema_version`）。
pub use xime_workspace::session::ProjectMeta;

/// 已打开工程（目录 + 元数据 + custom 文本）。
#[derive(Debug, Clone, Default)]
pub struct OpenProject {
    pub dir: Option<PathBuf>,
    pub meta: ProjectMeta,
    pub custom_text: String,
    /// 未保存标记
    pub dirty: bool,
}

impl OpenProject {
    pub fn name(&self) -> String {
        self.dir
            .as_ref()
            .and_then(|d| d.file_name().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_else(|| "未命名工程".into())
    }
}

/// 左栏页签（模板库在启动屏，不在左栏）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LeftTab {
    #[default]
    Projects,
    Resources,
}

impl LeftTab {
    pub const ALL: [LeftTab; 2] = [LeftTab::Projects, LeftTab::Resources];

    pub fn label(&self) -> &'static str {
        match self {
            LeftTab::Projects => "文件",
            LeftTab::Resources => "资源",
        }
    }
}

/// 右栏检查器页签。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InspectorTab {
    #[default]
    General,
    Preview,
    Theme,
    Appearance,
    Layout,
    Validate,
}

impl InspectorTab {
    pub const ALL: [InspectorTab; 6] = [
        InspectorTab::Preview,
        InspectorTab::General,
        InspectorTab::Theme,
        InspectorTab::Appearance,
        InspectorTab::Layout,
        InspectorTab::Validate,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            InspectorTab::Preview => "预览",
            InspectorTab::General => "常规",
            InspectorTab::Theme => "配色",
            InspectorTab::Appearance => "外观",
            InspectorTab::Layout => "布局",
            InspectorTab::Validate => "校验",
        }
    }
}

/// 校验摘要（状态栏 / 版本校验页签用）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ValidationSummary {
    pub errors: usize,
    pub warnings: usize,
    /// 错误明细（点击定位；4.3 校验面板）
    pub issues: Vec<ConfigIssue>,
    /// 警告明细（点击定位；validator severity "warning"）
    pub warn_items: Vec<ConfigIssue>,
    /// 旧 schema 迁移提示数（validator legacy，Q-18/Q-22）
    pub hints: usize,
    /// 旧 schema 提示明细（点击定位）
    pub hint_items: Vec<ConfigIssue>,
}

/// 校验错误明细（path = JSON Pointer）。
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigIssue {
    pub path: String,
    pub message: String,
    pub severity: String,
}

/// 模板卡片数据（启动屏模板网格项；来源 xime-layouts）。
#[derive(Clone)]
pub struct TemplateCard {
    pub id: SharedString,
    pub title: SharedString,
    pub description: SharedString,
    pub tags: Vec<SharedString>,
    pub min_app_version: Option<SharedString>,
    pub assets: usize,
    /// 模板配置命中的特性 id + 引入版本（模板详情展示）。
    pub required_features: Vec<(SharedString, SharedString)>,
    /// 首张预览图（内嵌快照解码 → 裁底部键区 → `RenderImage` 纹理）。
    pub preview: Option<std::sync::Arc<gpui_kit::RenderImage>>,
}

/// 打开工程目录：读 project.toml + custom。
pub fn load_project(dir: &Path) -> Result<OpenProject, String> {
    let meta_path = dir.join(".ximecgen/project.toml");
    let meta_text =
        std::fs::read_to_string(&meta_path).map_err(|e| format!("{}: {e}", meta_path.display()))?;
    let meta: ProjectMeta = toml::from_str(&meta_text).map_err(|e| format!("project.toml: {e}"))?;
    let custom_path = dir.join(&meta.custom);
    let custom_text = std::fs::read_to_string(&custom_path)
        .map_err(|e| format!("{}: {e}", custom_path.display()))?;
    Ok(OpenProject {
        dir: Some(dir.to_path_buf()),
        meta,
        custom_text,
        dirty: false,
    })
}

// ―― 最近工程 ――

/// 最近工程条目（左栏「我的工程」列表）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecentEntry {
    pub dir: String,
    pub name: String,
    pub target: String,
    /// 模板派生来源（有则显示）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// 打开时间（ISO；旧记录缺省不显示时间）。
    #[serde(default)]
    pub opened: String,
}

/// 最近工程文件（`~/.local/share/ximecgen/recent.json`，上限 12 条）。
#[derive(Debug, Default, Serialize, Deserialize)]
struct RecentFile {
    version: u32,
    entries: Vec<RecentEntry>,
}

/// 导入结果详情（导入成功弹窗；原状态栏单行的展开）。
#[derive(Debug, Clone, PartialEq)]
pub struct ImportReport {
    /// 导入文件名。
    pub name: String,
    /// `yaml` / `xly`。
    pub format: &'static str,
    /// 目标版本（latest 已解析为具体号）。
    pub target: String,
    pub errors: usize,
    pub warnings: usize,
    pub hints: usize,
    /// xly 落盘资源数（yaml 恒 0）。
    pub written: usize,
    /// xly 解包拒绝条目数。
    pub skipped: usize,
    /// 目标版本不支持字段（`id ≥ 引入版本`）。
    pub unsupported: Vec<String>,
}

const RECENT_MAX: usize = 12;

fn recent_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| {
        PathBuf::from(h)
            .join(".local/share/ximecgen")
            .join("recent.json")
    })
}

/// 读最近工程列表（损坏/缺失 → 空）。
pub fn recent_load() -> Vec<RecentEntry> {
    let Some(path) = recent_path() else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    serde_json::from_str::<RecentFile>(&text)
        .map(|f| f.entries)
        .unwrap_or_default()
}

/// 记录一条（存在则提升到最前；超出上限截断）。
pub fn recent_record(dir: &Path, target: &str, template: Option<&str>) {
    let Some(path) = recent_path() else {
        return;
    };
    let mut entries = recent_load();
    let dir_s = dir.to_string_lossy().to_string();
    entries.retain(|e| e.dir != dir_s);
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| dir_s.clone());
    entries.insert(
        0,
        RecentEntry {
            dir: dir_s,
            name,
            target: target.to_string(),
            template: template.map(str::to_string),
            opened: xime_workspace::time::now_iso(),
        },
    );
    entries.truncate(RECENT_MAX);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = RecentFile {
        version: 1,
        entries,
    };
    if let Ok(text) = serde_json::to_string_pretty(&file) {
        let _ = std::fs::write(&path, text);
    }
}

/// 从最近列表移除。
pub fn recent_remove(dir: &Path) {
    let dir_s = dir.to_string_lossy().to_string();
    let mut entries = recent_load();
    let before = entries.len();
    entries.retain(|e| e.dir != dir_s);
    if entries.len() != before {
        if let Some(path) = recent_path() {
            let file = RecentFile {
                version: 1,
                entries,
            };
            if let Ok(text) = serde_json::to_string_pretty(&file) {
                let _ = std::fs::write(&path, text);
            }
        }
    }
}

/// 应用设置（`$XIMECGEN_HOME/settings.json`；与 `xcg settings` 共享
/// `xime-workspace::settings` 类型与存储）。
pub use xime_workspace::settings::AppSettings;

// 模板索引缓存（`$XIMECGEN_HOME/template_index.yaml`；与 `xcg template sync`
// 共享 `xime-workspace::templates` 存储）。

/// 读取本地缓存的远端模板索引文本。
pub fn template_index_cache_load() -> Option<String> {
    xime_workspace::templates::cache_load()
}

/// 写远端模板索引缓存（失败静默）。
pub fn template_index_cache_write(text: &str) {
    let _ = xime_workspace::templates::cache_write(text);
}

/// 未保存恢复缓冲区（`recovery.json`：导入写、保存/打开清、启动恢复一次）。
#[derive(Debug, Serialize, Deserialize)]
struct RecoveryFile {
    dir: Option<PathBuf>,
    text: String,
}

fn recovery_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| {
        PathBuf::from(h)
            .join(".local/share/ximecgen")
            .join("recovery.json")
    })
}

/// 写恢复缓冲区（失败静默）。
pub fn recovery_write(dir: Option<&Path>, text: &str) {
    let Some(path) = recovery_path() else {
        return;
    };
    let file = RecoveryFile {
        dir: dir.map(|d| d.to_path_buf()),
        text: text.to_string(),
    };
    if let Ok(t) = serde_json::to_string_pretty(&file) {
        let _ = std::fs::write(path, t);
    }
}

/// 读恢复缓冲区（缺失/损坏/空 → None）。
pub fn recovery_load() -> Option<(Option<PathBuf>, String)> {
    let text = std::fs::read_to_string(recovery_path()?).ok()?;
    let file: RecoveryFile = serde_json::from_str(&text).ok()?;
    if file.text.trim().is_empty() {
        return None;
    }
    Some((file.dir, file.text))
}

/// 清恢复缓冲区（dir 匹配才删；None = 无条件删）。
pub fn recovery_remove(dir: Option<&Path>) {
    let Some(path) = recovery_path() else {
        return;
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let Ok(file) = serde_json::from_str::<RecoveryFile>(&text) else {
        return;
    };
    if dir.is_none() || file.dir.as_deref() == dir {
        let _ = std::fs::remove_file(path);
    }
}

/// 读设置（损坏/缺失 → 默认；共享 `xime-workspace::settings`）。
pub fn settings_load() -> AppSettings {
    xime_workspace::settings::load()
}

/// 写设置（失败静默——非关键路径；共享 `xime-workspace::settings`）。
pub fn settings_save(s: &AppSettings) {
    xime_workspace::settings::save(s)
}

/// 保存工程（custom + project.toml；导出语义不含元数据）。落盘走共享
/// `ProjectSession::save`（Raw 模式：原样写回，不解析不校验）。
pub fn save_project(project: &OpenProject) -> Result<(), String> {
    let session = ProjectSession {
        dir: project.dir.clone(),
        meta: project.meta.clone(),
        custom_text: project.custom_text.clone(),
    };
    session.save(SaveMode::Raw).map_err(|e| e.message())?;
    Ok(())
}
