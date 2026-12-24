// 骨架期（4.1）：多数项在 4.2/4.3 接入后使用
#![allow(dead_code)]

//! 应用状态模型（阶段 4.1）：工程加载、模板列表、页签/布局状态、UI 偏好。
//!
//! 工程模型与 CLI 对齐：目录 = `xime.custom.yaml` + 白名单资源目录
//! （`sounds/ themes/ fonts/`）+ `.ximecgen/project.toml`（元数据不进导出）。

use std::path::{Path, PathBuf};

use gpui_kit::SharedString;
use serde::{Deserialize, Serialize};

/// 工程元数据（`.ximecgen/project.toml`；与 CLI ProjectMeta 同构）。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectMeta {
    pub schema_version: String,
    pub target: String,
    pub custom: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created: Option<String>,
    /// 模板来源（template use / import 派生记录）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
}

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
    Yaml,
}

impl InspectorTab {
    pub const ALL: [InspectorTab; 7] = [
        InspectorTab::Preview,
        InspectorTab::General,
        InspectorTab::Theme,
        InspectorTab::Appearance,
        InspectorTab::Layout,
        InspectorTab::Validate,
        InspectorTab::Yaml,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            InspectorTab::Preview => "预览",
            InspectorTab::General => "常规",
            InspectorTab::Theme => "配色",
            InspectorTab::Appearance => "外观",
            InspectorTab::Layout => "布局",
            InspectorTab::Validate => "校验",
            InspectorTab::Yaml => "YAML",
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
    /// 警告明细
    pub notes: Vec<String>,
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
}

/// 最近工程文件（`~/.local/share/ximecgen/recent.json`，上限 12 条）。
#[derive(Debug, Default, Serialize, Deserialize)]
struct RecentFile {
    version: u32,
    entries: Vec<RecentEntry>,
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
pub fn recent_record(dir: &Path, target: &str) {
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

/// 应用设置（`~/.local/share/ximecgen/settings.json`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// 外观：`light` | `dark` | `system`（system = 跟随系统，打开时取一次窗口外观）。
    #[serde(default = "default_appearance")]
    pub appearance: String,
    /// 基础字号（px）。
    #[serde(default = "default_font_size")]
    pub font_size: u32,
    /// 等宽字号（px，YAML 视图）。
    #[serde(default = "default_mono_font_size")]
    pub mono_font_size: u32,
    /// UI 字族（空 = 系统默认）。
    #[serde(default)]
    pub ui_font: String,
    /// 默认设备档（phone-portrait / phone-landscape / tablet）。
    #[serde(default = "default_device")]
    pub default_device: String,
    /// 模板源（远端索引 URL 或本地路径）。
    #[serde(default = "default_template_source")]
    pub template_source: String,
}

fn default_template_source() -> String {
    xime_layouts::remote::DEFAULT_INDEX_URL.into()
}

fn default_device() -> String {
    "phone-portrait".into()
}

fn default_appearance() -> String {
    "light".into()
}
fn default_font_size() -> u32 {
    16
}
fn default_mono_font_size() -> u32 {
    13
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            appearance: default_appearance(),
            font_size: default_font_size(),
            mono_font_size: default_mono_font_size(),
            ui_font: String::new(),
            default_device: default_device(),
            template_source: default_template_source(),
        }
    }
}

fn settings_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| {
        PathBuf::from(h)
            .join(".local/share/ximecgen")
            .join("settings.json")
    })
}

/// 读设置（损坏/缺失 → 默认）。
pub fn settings_load() -> AppSettings {
    settings_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<AppSettings>(&t).ok())
        .unwrap_or_default()
}

fn template_index_cache_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| {
        PathBuf::from(h)
            .join(".local/share/ximecgen")
            .join("template_index.yaml")
    })
}

/// 读取本地缓存的远端模板索引文本。
pub fn template_index_cache_load() -> Option<String> {
    template_index_cache_path().and_then(|p| std::fs::read_to_string(p).ok())
}

/// 写远端模板索引缓存（失败静默）。
pub fn template_index_cache_write(text: &str) {
    if let Some(p) = template_index_cache_path() {
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(p, text);
    }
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

/// 写设置（失败静默——非关键路径）。
pub fn settings_save(s: &AppSettings) {
    if let Some(path) = settings_path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(s) {
            let _ = std::fs::write(path, text);
        }
    }
}

/// 保存工程（custom + project.toml；导出语义不含元数据）。
pub fn save_project(project: &OpenProject) -> Result<(), String> {
    let dir = project
        .dir
        .as_ref()
        .ok_or_else(|| "未命名工程（尚无目录）".to_string())?;
    std::fs::create_dir_all(dir.join(".ximecgen"))
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    let toml_text = toml::to_string_pretty(&project.meta).map_err(|e| format!("toml: {e}"))?;
    std::fs::write(dir.join(".ximecgen/project.toml"), toml_text)
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    std::fs::write(dir.join(&project.meta.custom), &project.custom_text)
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(())
}
