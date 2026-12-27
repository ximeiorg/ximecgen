//! Resolved 强类型模型与解析管线（计划 §3.1/§3.7）。
//!
//! 输入：基座 + custom 文档（或任意合并文档）+ 版本目录 → [`ResolvedConfig`]：
//! 合并文档 → 段类型/布局/手势/颜色/几何的强类型视图 + `unsupported_fields`
//! （CapabilitySet 门控）+ 告警。导出/预览/编辑器共用。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use xime_versions::Catalog;

use crate::color::parse_hex_string;
use crate::gesture::{self, parse_key_bindings, parse_presets, KeyAction, KeyBinding};
use crate::merge::merge_document;
use crate::rows::{parse_rows, ResolvedRow, RowAlign};
use crate::warning::{code, ParseWarning};

/// 解析选项。
#[derive(Debug, Clone, Default)]
pub struct ResolveOptions {
    /// 目标版本（None = 目录 latest）。
    pub target_version: Option<String>,
    /// 平板设备档（`*_tablet` 段替换）。
    pub is_tablet: bool,
}

/// 版本信息（解析时回填）。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VersionInfo {
    /// 规范化后的请求版本。
    pub requested: String,
    /// 命中的目录条目版本。
    pub resolved_entry: Option<String>,
    /// 近似来源（非精确命中）。
    pub approximated_from: Option<String>,
    /// 基座快照版本（拥有快照文件的条目）。
    pub base_snapshot_version: Option<String>,
    /// 基座快照 sha256。
    pub base_sha256: Option<String>,
    /// schema 代际（v2/v3）。
    pub schema_generation: String,
}

/// 不支持字段（目标版本门控）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnsupportedField {
    /// 配置路径（JSON Pointer）。
    pub path: String,
    /// 所需特性 id。
    pub feature_id: String,
    /// 特性引入版本。
    pub introduced_in: String,
}

/// metadata 段。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MetadataInfo {
    #[serde(default)]
    pub app_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_version: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified_time: Option<String>,
}

/// `style.color_scheme` 引用。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SchemeRef {
    #[serde(default)]
    pub light: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark: Option<String>,
}

/// style 段。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StyleInfo {
    pub color_scheme: SchemeRef,
    /// 0 浅 / 1 深 / 2 跟随系统。
    #[serde(default = "default_dark_mode")]
    pub dark_mode: i64,
    /// custom 声明 color_schemes 时主题列表是否并回内置默认（Q-36；null = 未配置，
    /// Xime 主题设置语义：默认只显示布局自带配色）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inherit_default_color_schemes: Option<bool>,
}

fn default_dark_mode() -> i64 {
    2
}

/// 背景配置（solid/gradient/image 共用）。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BackgroundInfo {
    #[serde(default = "default_bg_type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_dark: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colors_dark: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src_dark: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlay_alpha: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlay_alpha_dark: Option<f64>,
}

fn default_bg_type() -> String {
    "solid".into()
}

/// 配色方案。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ColorSchemeInfo {
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_color: Option<u32>,
    #[serde(default)]
    pub dynamic_color: bool,
    /// 其余颜色字段（含 `_dark` 变体）。
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyboard_background: Option<Box<BackgroundInfo>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_background: Option<Box<BackgroundInfo>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate_bar_background: Option<Box<BackgroundInfo>>,
}

/// 顶层 `candidate_bar_icons` 段（候选栏 logo/工具栏图标，Q-34）。
/// 路径规则同主题图片（相对 rime/）；加载失败回退内置图标；
/// `logo_background`/`toolbar_icon_tint` null = 未配置，渲染层按 false 处理。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CandidateBarIcons {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo_dark: Option<String>,
    /// 自定义 logo 是否套圆形按钮底（默认 false）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo_background: Option<bool>,
    /// 工具栏图标是否随主题色着色（默认 false = 原图）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toolbar_icon_tint: Option<bool>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub toolbar_icons: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub toolbar_icons_dark: BTreeMap<String, String>,
}

/// `keyboard.colors` 全局后备。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KeyboardColors {
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, u32>,
}

/// 按键盘覆盖（`keyboard.key.<名>`）。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KeyOverrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing_x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing_y: Option<f64>,
}

/// `keyboard.key` 全局几何 + 玻璃键帽。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KeyGeometry {
    #[serde(default = "default_corner_radius")]
    pub corner_radius: f64,
    #[serde(default = "default_spacing_x")]
    pub spacing_x: f64,
    #[serde(default = "default_spacing_y")]
    pub spacing_y: f64,
    /// 键帽不透明度上限（%，默认 100）。
    #[serde(default = "default_hundred")]
    pub alpha: f64,
    #[serde(default = "default_hundred")]
    pub alpha_dark: f64,
    /// 高光边强度（0..1，默认 0）。
    #[serde(default)]
    pub rim: f64,
    /// 键帽背景图（.9.png 九宫格 / 普通图，相对 rime/；null = 纯色键帽，Q-37）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_image_dark: Option<String>,
    /// 功能键专用键帽图（未配置回退 background_image）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_image_special: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_image_special_dark: Option<String>,
    #[serde(default)]
    pub overrides: BTreeMap<String, KeyOverrides>,
}

fn default_corner_radius() -> f64 {
    8.0
}
fn default_spacing_x() -> f64 {
    2.0
}
fn default_spacing_y() -> f64 {
    4.25
}
fn default_hundred() -> f64 {
    100.0
}

/// `keyboard.shadow`。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShadowInfo {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_elevation")]
    pub elevation: f64,
    #[serde(default = "default_shape_radius")]
    pub shape_radius: f64,
}

impl Default for ShadowInfo {
    fn default() -> Self {
        Self {
            enabled: true,
            elevation: 1.0,
            shape_radius: 8.0,
        }
    }
}

fn default_true() -> bool {
    true
}
fn default_elevation() -> f64 {
    1.0
}
fn default_shape_radius() -> f64 {
    8.0
}

/// `keyboard.background`（玻璃底板）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GlassInfo {
    #[serde(default = "default_hundred")]
    pub alpha: f64,
    #[serde(default = "default_hundred")]
    pub alpha_dark: f64,
    #[serde(default)]
    pub blur_radius: f64,
    #[serde(default)]
    pub corner_radius: f64,
}

impl Default for GlassInfo {
    fn default() -> Self {
        Self {
            alpha: 100.0,
            alpha_dark: 100.0,
            blur_radius: 0.0,
            corner_radius: 0.0,
        }
    }
}

/// `keyboard.fonts`。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FontsInfo {
    #[serde(default)]
    pub key_font: String,
    #[serde(default)]
    pub key_label_font: String,
    #[serde(default)]
    pub candidate_font: String,
    #[serde(default)]
    pub comment_font: String,
}

/// section 类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SectionKind {
    Full,
    T9,
    Stroke,
    Handwriting,
    Columns,
}

/// 显式 `type` → `SectionKind`；未知 = `None`（调用方警告 + 段名推断）。
pub fn parse_section_type(t: &str) -> Option<SectionKind> {
    match t {
        "full" => Some(SectionKind::Full),
        "t9" => Some(SectionKind::T9),
        "stroke" => Some(SectionKind::Stroke),
        "handwriting" => Some(SectionKind::Handwriting),
        "columns" => Some(SectionKind::Columns),
        _ => None,
    }
}

/// 段名推断（多 T9/笔画/手写变体按前缀；其余 Full）。
/// 解析器与桌面检查器共用（side_symbols 行门控等）。
pub fn infer_section_kind(id: &str) -> SectionKind {
    if id == "t9" || id.starts_with("t9_") || id.starts_with("t9-") {
        SectionKind::T9
    } else if id == "stroke" || id.starts_with("stroke_") || id.starts_with("stroke-") {
        SectionKind::Stroke
    } else if id == "handwriting" || id.starts_with("handwriting_") {
        SectionKind::Handwriting
    } else {
        SectionKind::Full
    }
}

/// 按键布局模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ButtonLayout {
    Standard,
    Compact,
}

/// section 布局（按类型）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SectionLayout {
    /// 全键盘行布局。
    Rows {
        rows: Vec<ResolvedRow>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        columns: Option<u32>,
        #[serde(default)]
        row_align: RowAlign,
    },
    /// 面板三列（columns）。
    Panel {
        #[serde(default)]
        left: Vec<ResolvedRow>,
        #[serde(default)]
        rows: Vec<ResolvedRow>,
        #[serde(default)]
        right: Vec<ResolvedRow>,
    },
    /// T9 三列。
    T9 {
        #[serde(default)]
        left: Vec<ResolvedRow>,
        #[serde(default)]
        rows: Vec<ResolvedRow>,
        #[serde(default)]
        right: Vec<ResolvedRow>,
    },
    /// 无布局（stroke/handwriting）。
    Simple,
}

/// 一个键盘 section。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedSection {
    pub id: String,
    pub kind: SectionKind,
    #[serde(default)]
    pub schemas: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button_layout: Option<ButtonLayout>,
    pub layout: SectionLayout,
    #[serde(default)]
    pub keys: BTreeMap<String, KeyBinding>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub side_symbols: Vec<String>,
}

/// `keyboard` 段。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedKeyboard {
    pub colors: KeyboardColors,
    pub key: KeyGeometry,
    pub shadow: ShadowInfo,
    pub background: GlassInfo,
    pub fonts: FontsInfo,
    #[serde(default)]
    pub presets: BTreeMap<String, KeyAction>,
    pub sections: Vec<ResolvedSection>,
}

/// 完整 Resolved 配置。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedConfig {
    pub metadata: MetadataInfo,
    #[serde(default)]
    pub base_urls: Vec<String>,
    pub style: StyleInfo,
    #[serde(default)]
    pub color_schemes: BTreeMap<String, ColorSchemeInfo>,
    pub keyboard: ResolvedKeyboard,
    /// 顶层 `candidate_bar_icons` 段（Q-34；None = 未声明）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate_bar_icons: Option<CandidateBarIcons>,
    pub version: VersionInfo,
    /// 目标版本支持的特性 id（空 = 版本未知不门控；`capabilities` 快照）。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supported_features: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsupported_fields: Vec<UnsupportedField>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<ParseWarning>,
}

impl ResolvedConfig {
    /// 目标版本特性门控：`feature_id` 是否受支持。
    /// 空快照（目录无该版本条目）视为不门控——按最新能力工作。
    pub fn supports(&self, feature_id: &str) -> bool {
        self.supported_features.is_empty()
            || self.supported_features.iter().any(|f| f == feature_id)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into())
    }

    /// 回填基座快照信息（调用方先 [`xime_versions::Catalog::resolve_base`]）。
    pub fn with_base_info(
        mut self,
        snapshot_version: Option<String>,
        sha256: Option<String>,
    ) -> Self {
        self.version.base_snapshot_version = snapshot_version;
        self.version.base_sha256 = sha256;
        self
    }
}

/// 解析管线：合并 → 强类型 + 版本门控。
pub fn resolve(
    base: &Value,
    custom: &Value,
    catalog: &Catalog,
    opts: &ResolveOptions,
) -> ResolvedConfig {
    let document = merge_document(base, custom);
    resolve_document(&document, custom, catalog, opts)
}

/// 从（已合并）文档解析；`custom` 仅用于 unsupported_fields 路径归属。
pub fn resolve_document(
    document: &Value,
    custom: &Value,
    catalog: &Catalog,
    opts: &ResolveOptions,
) -> ResolvedConfig {
    let mut warnings: Vec<ParseWarning> = Vec::new();

    // 版本信息
    let target = opts
        .target_version
        .clone()
        .or_else(|| catalog.latest_version().map(|v| v.version.clone()))
        .unwrap_or_else(|| "latest".into());
    let resolve = catalog.resolve(&target);
    let version = VersionInfo {
        requested: resolve.requested.clone(),
        resolved_entry: resolve.entry.as_ref().map(|v| v.version.clone()),
        approximated_from: resolve.approximated_from.clone(),
        base_snapshot_version: None,
        base_sha256: None,
        schema_generation: resolve
            .entry
            .as_ref()
            .map(|v| {
                if v.schema_generation == xime_versions::SchemaGeneration::V2 {
                    "v2"
                } else {
                    "v3"
                }
            })
            .unwrap_or("v3")
            .into(),
    };

    let metadata = parse_metadata(document.get("metadata"));
    let base_urls = parse_base_urls(document.get("xime_index"));
    let style = parse_style(document.get("style"));
    let color_schemes = parse_color_schemes(document.get("color_schemes"));

    // app_version 约束校验（仅告警）
    if let (Some(constraint), Some(entry_ver)) = (
        metadata.app_version.as_deref(),
        version.resolved_entry.as_deref(),
    ) {
        if !xime_versions::check_version_constraint(constraint, entry_ver) {
            warnings.push(
                ParseWarning::new(
                    code::VERSION_CONSTRAINT,
                    "/metadata/app_version",
                    format!("metadata.app_version `{constraint}` 不满足目标版本 `{entry_ver}`"),
                )
                .with_hint("仅警告不阻塞（config-quirks Q-26）；导出时可改为建议值"),
            );
        }
    }

    let keyboard = parse_keyboard(document.get("keyboard"), opts, &mut warnings);
    let candidate_bar_icons = parse_candidate_bar_icons(document.get("candidate_bar_icons"));

    // unsupported_fields：custom 文档路径 × CapabilitySet
    let unsupported_fields = collect_unsupported_pub(custom, catalog, &version.requested);

    // 能力快照（布局层版本门控消费；空 = 目录无条目不门控）
    let supported_features = catalog.capabilities(&version.requested).supported_features;

    ResolvedConfig {
        metadata,
        base_urls,
        style,
        color_schemes,
        keyboard,
        candidate_bar_icons,
        version,
        supported_features,
        unsupported_fields,
        warnings,
    }
}

// ── 各段解析 ──

fn parse_metadata(v: Option<&Value>) -> MetadataInfo {
    let Some(Value::Object(m)) = v else {
        return MetadataInfo::default();
    };
    MetadataInfo {
        app_name: m
            .get("app_name")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .into(),
        app_version: m
            .get("app_version")
            .and_then(|x| x.as_str())
            .map(str::to_string),
        platform: m
            .get("platform")
            .and_then(|x| x.as_str())
            .map(str::to_string),
        config_version: m.get("config_version").and_then(|x| x.as_i64()),
        generator: m
            .get("generator")
            .and_then(|x| x.as_str())
            .map(str::to_string),
        modified_time: m
            .get("modified_time")
            .and_then(|x| x.as_str())
            .map(str::to_string),
    }
}

const DEFAULT_BASE_URL: &str = "https://index.ximei.me/";

fn parse_base_urls(v: Option<&Value>) -> Vec<String> {
    let Some(items) = v
        .and_then(|x| x.get("base_urls"))
        .and_then(|x| x.as_array())
    else {
        return vec![DEFAULT_BASE_URL.into()];
    };
    let urls: Vec<String> = items
        .iter()
        .filter_map(|x| x.as_str())
        .map(str::to_string)
        .collect();
    if urls.is_empty() {
        vec![DEFAULT_BASE_URL.into()]
    } else {
        urls
    }
}

fn parse_style(v: Option<&Value>) -> StyleInfo {
    let mut out = StyleInfo::default();
    let Some(Value::Object(m)) = v else {
        return out;
    };
    match m.get("color_scheme") {
        Some(Value::String(s)) => {
            out.color_scheme.light = s.clone();
        }
        Some(Value::Object(cs)) => {
            out.color_scheme.light = cs
                .get("light")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .into();
            out.color_scheme.dark = cs.get("dark").and_then(|x| x.as_str()).map(str::to_string);
        }
        _ => {}
    }
    if let Some(dm) = m.get("dark_mode").and_then(|x| x.as_i64()) {
        out.dark_mode = dm;
    }
    out.inherit_default_color_schemes = m
        .get("inherit_default_color_schemes")
        .and_then(|x| x.as_bool());
    out
}

/// 顶层 `candidate_bar_icons` 段（Q-34）：字符串 trim + 空→null；
/// toolbar_icons(_dark) 按 id 映射（空值剔除）。
fn parse_candidate_bar_icons(v: Option<&Value>) -> Option<CandidateBarIcons> {
    let Value::Object(m) = v? else {
        return None;
    };
    let str_field = |k: &str| {
        m.get(k)
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    let map_field = |k: &str| -> BTreeMap<String, String> {
        m.get(k)
            .and_then(|x| x.as_object())
            .map(|o| {
                o.iter()
                    .filter_map(|(ik, iv)| {
                        iv.as_str()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(|s| (ik.clone(), s.to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    Some(CandidateBarIcons {
        logo: str_field("logo"),
        logo_dark: str_field("logo_dark"),
        logo_background: m.get("logo_background").and_then(|x| x.as_bool()),
        toolbar_icon_tint: m.get("toolbar_icon_tint").and_then(|x| x.as_bool()),
        toolbar_icons: map_field("toolbar_icons"),
        toolbar_icons_dark: map_field("toolbar_icons_dark"),
    })
}

fn parse_color_schemes(v: Option<&Value>) -> BTreeMap<String, ColorSchemeInfo> {
    let mut out = BTreeMap::new();
    let Some(Value::Object(m)) = v else {
        return out;
    };
    const COLOR_FIELDS: &[&str] = &[
        "primary_color",
        "keyboard_bg_color",
        "keyboard_bg_color_dark",
        "key_bg_color",
        "key_bg_color_dark",
        "special_key_bg_color",
        "special_key_bg_color_dark",
        "candidate_bar_bg_color",
        "candidate_bar_bg_color_dark",
        "key_text_color",
        "key_text_color_dark",
        "candidate_text_color",
        "candidate_text_color_dark",
        "candidate_selected_text_color",
        "candidate_selected_text_color_dark",
        "candidate_selected_bg_color",
        "candidate_selected_bg_color_dark",
    ];
    const BG_FIELDS: &[(&str, &str)] = &[
        ("keyboard_background", "keyboard_background"),
        ("key_background", "key_background"),
        ("candidate_bar_background", "candidate_bar_background"),
    ];
    for (id, node) in m {
        let Some(scheme) = node.as_object() else {
            continue;
        };
        let mut colors = BTreeMap::new();
        for field in COLOR_FIELDS {
            if let Some(c) = scheme.get(*field).and_then(as_color) {
                colors.insert(field.to_string(), c);
            }
        }
        let mut info = ColorSchemeInfo {
            name: scheme
                .get("name")
                .and_then(|x| x.as_str())
                .unwrap_or(id.as_str())
                .to_string(),
            primary_color: colors.get("primary_color").copied(),
            dynamic_color: scheme
                .get("dynamic_color")
                .and_then(|x| x.as_bool())
                .unwrap_or(false),
            colors,
            keyboard_background: None,
            key_background: None,
            candidate_bar_background: None,
        };
        for (field, slot) in BG_FIELDS {
            if let Some(bg) = scheme.get(*field).and_then(parse_background) {
                match *slot {
                    "keyboard_background" => info.keyboard_background = Some(Box::new(bg)),
                    "key_background" => info.key_background = Some(Box::new(bg)),
                    _ => info.candidate_bar_background = Some(Box::new(bg)),
                }
            }
        }
        out.insert(id.clone(), info);
    }
    out
}

fn parse_background(v: &Value) -> Option<BackgroundInfo> {
    let Value::Object(m) = v else {
        return None;
    };
    let colors = |key: &str| -> Vec<u32> {
        m.get(key)
            .and_then(|x| x.as_array())
            .map(|items| items.iter().filter_map(as_color).collect())
            .unwrap_or_default()
    };
    Some(BackgroundInfo {
        kind: m
            .get("type")
            .and_then(|x| x.as_str())
            .unwrap_or("solid")
            .into(),
        color: m.get("color").and_then(as_color),
        color_dark: m.get("color_dark").and_then(as_color),
        colors: colors("colors"),
        colors_dark: colors("colors_dark"),
        angle: m.get("angle").and_then(|x| x.as_i64()),
        src: m.get("src").and_then(|x| x.as_str()).map(str::to_string),
        src_dark: m
            .get("src_dark")
            .and_then(|x| x.as_str())
            .map(str::to_string),
        fit: m.get("fit").and_then(|x| x.as_str()).map(str::to_string),
        overlay_alpha: m.get("overlay_alpha").and_then(|x| x.as_f64()),
        overlay_alpha_dark: m.get("overlay_alpha_dark").and_then(|x| x.as_f64()),
    })
}

/// 颜色值 → u32（YAML 整数或 `0x` 字符串）。
fn as_color(v: &Value) -> Option<u32> {
    match v {
        Value::Number(n) => {
            let raw = n.as_u64()?;
            Some(if raw <= 0xFF_FF_FF {
                raw as u32 | 0xFF00_0000
            } else if raw <= 0xFFFF_FFFF {
                raw as u32
            } else {
                return None;
            })
        }
        Value::String(s) => parse_hex_string(s),
        _ => None,
    }
}

/// `keyboard` 段解析。
fn parse_keyboard(
    v: Option<&Value>,
    opts: &ResolveOptions,
    warnings: &mut Vec<ParseWarning>,
) -> ResolvedKeyboard {
    let Some(Value::Object(kb)) = v else {
        return ResolvedKeyboard {
            colors: KeyboardColors::default(),
            key: KeyGeometry::default(),
            shadow: ShadowInfo::default(),
            background: GlassInfo::default(),
            fonts: FontsInfo::default(),
            presets: BTreeMap::new(),
            sections: Vec::new(),
        };
    };

    // 预设（基座+custom 已在文档层合并）
    let mut preset_warnings = Vec::new();
    let presets = parse_presets(kb.get("actions"), "/keyboard/actions", &mut preset_warnings);
    warnings.append(&mut preset_warnings);

    let colors = parse_keyboard_colors(kb.get("colors"));
    let key = parse_key_geometry(kb.get("key"), kb.get("shadow"), warnings);
    let shadow = parse_shadow(kb.get("shadow"), warnings);
    let background = parse_glass(kb.get("background"));
    let fonts = parse_fonts(kb.get("fonts"));

    // section 收集（保留字除外）
    const RESERVED: &[&str] = &["colors", "key", "shadow", "background", "fonts", "actions"];
    let mut sections: Vec<(&String, &Value)> = kb
        .iter()
        .filter(|(k, _)| !RESERVED.contains(&k.as_str()))
        .filter(|(_, v)| v.is_object())
        .collect();

    // 平板档（resolveQwertySection）：`*_tablet` 仅平板激活；激活时整段替换基础段
    if opts.is_tablet {
        for base_name in ["qwerty", "qwerty_en", "number", "common_symbols"] {
            let tablet = format!("{base_name}_tablet");
            if sections
                .iter()
                .any(|(id, _)| id.as_str() == tablet.as_str())
            {
                sections.retain(|(id, _)| *id != base_name);
            }
        }
    } else {
        sections.retain(|(id, _)| !id.ends_with("_tablet"));
    }
    sections.sort_by(|a, b| a.0.cmp(b.0));

    let mut resolved_sections = Vec::new();
    for (id, node) in sections {
        let (section, mut ws) = parse_section(id, node, &presets);
        resolved_sections.push(section);
        warnings.append(&mut ws);
    }

    ResolvedKeyboard {
        colors,
        key,
        shadow,
        background,
        fonts,
        presets,
        sections: resolved_sections,
    }
}

fn parse_keyboard_colors(v: Option<&Value>) -> KeyboardColors {
    let mut fields = BTreeMap::new();
    if let Some(Value::Object(m)) = v {
        for (k, val) in m {
            if let Some(c) = as_color(val) {
                fields.insert(k.clone(), c);
            }
        }
    }
    KeyboardColors { fields }
}

/// `keyboard.key` 全局几何 + 按键盘覆盖 + 玻璃键帽（Q-14 corner_radius 回退 shadow.shape_radius）。
fn parse_key_geometry(
    v: Option<&Value>,
    shadow: Option<&Value>,
    warnings: &mut Vec<ParseWarning>,
) -> KeyGeometry {
    let mut out = KeyGeometry::default();
    let mut overrides = BTreeMap::new();
    let Some(Value::Object(m)) = v else {
        return out;
    };
    // corner_radius 回退同层 shadow.shape_radius
    out.corner_radius = m
        .get("corner_radius")
        .and_then(|x| x.as_f64())
        .or_else(|| {
            shadow
                .and_then(|s| s.get("shape_radius"))
                .and_then(|x| x.as_f64())
        })
        .unwrap_or(8.0);
    out.spacing_x = m.get("spacing_x").and_then(|x| x.as_f64()).unwrap_or(2.0);
    out.spacing_y = m.get("spacing_y").and_then(|x| x.as_f64()).unwrap_or(4.25);
    // 玻璃键帽：alpha/alpha_dark 10..100、rim 0..1
    out.alpha = clamp(
        m.get("alpha").and_then(|x| x.as_f64()),
        10.0,
        100.0,
        100.0,
        warnings,
        "/keyboard/key/alpha",
    );
    let alpha_dark = m.get("alpha_dark").and_then(|x| x.as_f64());
    out.alpha_dark = clamp(
        alpha_dark,
        10.0,
        100.0,
        out.alpha,
        warnings,
        "/keyboard/key/alpha_dark",
    );
    out.rim = clamp(
        m.get("rim").and_then(|x| x.as_f64()),
        0.0,
        1.0,
        0.0,
        warnings,
        "/keyboard/key/rim",
    );
    // 键帽背景图（trim + 空→null，Xime parseKeyboardKeyYamlPartial 语义）
    let bg_img = |k: &str| {
        m.get(k)
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    out.background_image = bg_img("background_image");
    out.background_image_dark = bg_img("background_image_dark");
    out.background_image_special = bg_img("background_image_special");
    out.background_image_special_dark = bg_img("background_image_special_dark");
    // 按键盘覆盖
    for (k, val) in m {
        if k == "corner_radius"
            || k == "spacing_x"
            || k == "spacing_y"
            || k == "alpha"
            || k == "alpha_dark"
            || k == "rim"
        {
            continue;
        }
        let Some(o) = val.as_object() else {
            continue;
        };
        overrides.insert(
            k.clone(),
            KeyOverrides {
                corner_radius: o.get("corner_radius").and_then(|x| x.as_f64()),
                spacing_x: o.get("spacing_x").and_then(|x| x.as_f64()),
                spacing_y: o.get("spacing_y").and_then(|x| x.as_f64()),
            },
        );
    }
    out.overrides = overrides;
    out
}

fn clamp(
    v: Option<f64>,
    min: f64,
    max: f64,
    default: f64,
    warnings: &mut Vec<ParseWarning>,
    path: &str,
) -> f64 {
    match v {
        None => default,
        Some(x) => {
            let c = x.clamp(min, max);
            if c != x {
                warnings.push(ParseWarning::new(
                    code::GLASS_CLAMPED,
                    path,
                    format!("值 {x} 超出 {min}..{max}，已 clamp 为 {c}"),
                ));
            }
            c
        }
    }
}

/// `keyboard.shadow`（Q-14：elevation `toIntOrNull` 语义——0.5 解析失败回退 1）。
fn parse_shadow(v: Option<&Value>, warnings: &mut Vec<ParseWarning>) -> ShadowInfo {
    let mut out = ShadowInfo::default();
    let Some(Value::Object(m)) = v else {
        return out;
    };
    if let Some(b) = m.get("enabled").and_then(|x| x.as_bool()) {
        out.enabled = b;
    }
    if let Some(e) = m.get("elevation") {
        match e.as_i64() {
            Some(i) => out.elevation = i as f64,
            None => {
                // 浮点（如 0.5）：Kotlin toIntOrNull 失败 → 回退 1
                if e.as_f64().is_some() {
                    warnings.push(ParseWarning::new(
                        code::SHADOW_ELEVATION_FALLBACK,
                        "/keyboard/shadow/elevation",
                        "elevation 为浮点（Kotlin toIntOrNull 解析失败），回退默认 1",
                    ));
                }
            }
        }
    }
    if let Some(r) = m.get("shape_radius").and_then(|x| x.as_f64()) {
        out.shape_radius = r;
    }
    out
}

/// `keyboard.background`（玻璃底板）。
fn parse_glass(v: Option<&Value>) -> GlassInfo {
    let mut out = GlassInfo::default();
    let Some(Value::Object(m)) = v else {
        return out;
    };
    let alpha = m
        .get("alpha")
        .and_then(|x| x.as_f64())
        .map(|x| x.clamp(10.0, 100.0));
    if let Some(a) = alpha {
        out.alpha = a;
    }
    // alpha_dark 回退：custom ?: builtIn ?: alpha
    out.alpha_dark = m
        .get("alpha_dark")
        .and_then(|x| x.as_f64())
        .map(|x| x.clamp(10.0, 100.0))
        .unwrap_or(out.alpha);
    out.blur_radius = m
        .get("blur_radius")
        .and_then(|x| x.as_f64())
        .map(|x| x.clamp(0.0, 150.0))
        .unwrap_or(0.0);
    out.corner_radius = m
        .get("corner_radius")
        .and_then(|x| x.as_f64())
        .map(|x| x.clamp(0.0, 96.0))
        .unwrap_or(0.0);
    out
}

fn parse_fonts(v: Option<&Value>) -> FontsInfo {
    let mut out = FontsInfo::default();
    let Some(Value::Object(m)) = v else {
        return out;
    };
    let take = |key: &str, out: &mut String| {
        if let Some(s) = m.get(key).and_then(|x| x.as_str()) {
            *out = s.to_string();
        }
    };
    take("key_font", &mut out.key_font);
    take("key_label_font", &mut out.key_label_font);
    take("candidate_font", &mut out.candidate_font);
    take("comment_font", &mut out.comment_font);
    out
}

/// section 解析（类型/布局/keys/side_symbols）。
fn parse_section(
    id: &str,
    node: &Value,
    presets: &BTreeMap<String, KeyAction>,
) -> (ResolvedSection, Vec<ParseWarning>) {
    let mut ws: Vec<ParseWarning> = Vec::new();
    let Value::Object(m) = node else {
        return (
            ResolvedSection {
                id: id.into(),
                kind: SectionKind::Full,
                schemas: Vec::new(),
                button_layout: None,
                layout: SectionLayout::Simple,
                keys: BTreeMap::new(),
                side_symbols: Vec::new(),
            },
            ws,
        );
    };

    // 类型：显式 type ?: 段名推断
    let kind = match m.get("type").and_then(|x| x.as_str()) {
        Some(unknown) => match parse_section_type(unknown) {
            Some(k) => Some(k),
            None => {
                ws.push(
                    ParseWarning::new(
                        code::UNKNOWN_SECTION_TYPE,
                        &format!("/keyboard/{id}/type"),
                        format!("未知 section type `{unknown}`，按段名推断"),
                    )
                    .with_hint("full/t9/stroke/handwriting/columns"),
                );
                None
            }
        },
        None => None,
    };
    let kind = kind.unwrap_or_else(|| infer_section_kind(id));

    let button_layout = m
        .get("button_layout")
        .and_then(|x| x.as_str())
        .and_then(|s| match s {
            "standard" => Some(ButtonLayout::Standard),
            "compact" => Some(ButtonLayout::Compact),
            _ => None,
        });

    let schemas: Vec<String> = m
        .get("schemas")
        .and_then(|x| x.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|x| x.as_str())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();

    let layout_node = m.get("layout");
    let layout = match kind {
        SectionKind::Full => {
            let (rows, mut rw) = parse_rows(layout_node.and_then(|l| l.get("rows")));
            ws.append(&mut rw);
            let row_align = layout_node
                .and_then(|l| l.get("row_align"))
                .and_then(|x| x.as_str())
                .and_then(RowAlign::from_value)
                .unwrap_or_default();
            let columns = layout_node
                .and_then(|l| l.get("columns"))
                .and_then(|x| x.as_u64())
                .map(|x| x as u32);
            SectionLayout::Rows {
                rows,
                columns,
                row_align,
            }
        }
        SectionKind::Columns | SectionKind::T9 => {
            // 三列：每列是行数组（标量项各成一行）
            let mut col = |key: &str| -> Vec<ResolvedRow> {
                match layout_node.and_then(|l| l.get(key)) {
                    Some(Value::Array(items)) => {
                        let (rows, mut rw) = parse_rows(Some(&Value::Array(items.clone())));
                        ws.append(&mut rw);
                        rows
                    }
                    _ => Vec::new(),
                }
            };
            let left = col("left");
            let rows = col("rows");
            let right = col("right");
            if kind == SectionKind::T9 {
                SectionLayout::T9 { left, rows, right }
            } else {
                SectionLayout::Panel { left, rows, right }
            }
        }
        SectionKind::Stroke | SectionKind::Handwriting => SectionLayout::Simple,
    };

    let side_symbols: Vec<String> = m
        .get("side_symbols")
        .and_then(|x| x.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|x| x.as_str())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();

    // keys 手势解析
    let mut gctx = gesture::GestureCtx {
        presets,
        warnings: Vec::new(),
    };
    let keys = parse_key_bindings(m.get("keys"), id, &mut gctx);
    ws.append(&mut gctx.warnings);

    (
        ResolvedSection {
            id: id.into(),
            kind,
            schemas,
            button_layout,
            layout,
            keys,
            side_symbols,
        },
        ws,
    )
}

// ── 版本门控 ──

/// custom 文档叶路径 × CapabilitySet → unsupported_fields（结构节点不报）。
pub fn collect_unsupported_pub(
    custom: &Value,
    catalog: &Catalog,
    target: &str,
) -> Vec<UnsupportedField> {
    let target = catalog.resolve(target).requested;
    let mut paths = Vec::new();
    xime_versions::collect_key_paths(custom, "", &mut paths);
    let mut out = Vec::new();
    for path in paths {
        if path.is_empty() {
            continue;
        }
        // 只看叶节点（结构节点本身不是字段）
        let value = crate::ops::get_by_pointer(custom, &path);
        if value.is_some_and(|v| v.is_object()) {
            continue;
        }
        for feature in catalog.features_for_path(&path) {
            if xime_versions::compare_versions(&feature.introduced_in, &target)
                == std::cmp::Ordering::Greater
            {
                out.push(UnsupportedField {
                    path: path.clone(),
                    feature_id: feature.id.clone(),
                    introduced_in: feature.introduced_in.clone(),
                });
            }
        }
    }
    out
}

/// 按目标版本清理不支持字段（导出选项）：删除 custom 中命中 unsupported 的路径。
pub fn prune_unsupported(custom: &Value, removed: &[UnsupportedField]) -> Value {
    let pointers: std::collections::BTreeSet<&str> =
        removed.iter().map(|u| u.path.as_str()).collect();
    prune_value(custom, "", &pointers)
}

fn prune_value(value: &Value, prefix: &str, removed: &std::collections::BTreeSet<&str>) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                let path = if prefix.is_empty() {
                    format!("/{k}")
                } else {
                    format!("{prefix}/{k}")
                };
                if removed.contains(path.as_str()) {
                    continue;
                }
                out.insert(k.clone(), prune_value(v, &path, removed));
            }
            Value::Object(out)
        }
        _ => value.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> Catalog {
        Catalog::builtin()
    }

    fn base_doc() -> Value {
        crate::parser::yaml_to_value(crate::bases::BUILTIN_BASE_YAML).unwrap()
    }

    #[test]
    fn resolve_base_only() {
        let base = base_doc();
        let cfg = resolve(
            &base,
            &Value::Object(Map::new()),
            &catalog(),
            &ResolveOptions::default(),
        );
        assert_eq!(cfg.metadata.app_name, "Xime");
        assert_eq!(cfg.style.color_scheme.light, "lavender_purple");
        assert_eq!(cfg.style.color_scheme.dark.as_deref(), Some("slate_gray"));
        assert_eq!(cfg.base_urls.len(), 4);
        // 段收集
        let ids: Vec<&str> = cfg
            .keyboard
            .sections
            .iter()
            .map(|s| s.id.as_str())
            .collect();
        assert!(ids.contains(&"qwerty"));
        assert!(ids.contains(&"qwerty_en"));
        assert!(ids.contains(&"t9"));
        assert!(ids.contains(&"stroke"));
        assert!(ids.contains(&"handwriting"));
        assert!(ids.contains(&"number"));
        assert!(ids.contains(&"common_symbols"));
        assert!(ids.contains(&"numbers_pad"));
        assert!(ids.contains(&"qwerty_14"));
        // 非平板档不含 *_tablet 段
        assert!(!ids.iter().any(|id| id.ends_with("_tablet")));
        // 无 unsupported
        assert!(cfg.unsupported_fields.is_empty());
        // 几何
        assert_eq!(cfg.keyboard.key.corner_radius, 8.0);
        assert!(cfg.keyboard.shadow.enabled);
        assert_eq!(cfg.keyboard.shadow.elevation, 1.0); // 0.5 → 回退 1（Q-14）
        assert!(cfg.keyboard.shadow.shape_radius > 0.0);
        assert!(cfg
            .warnings
            .iter()
            .any(|w| w.code == code::SHADOW_ELEVATION_FALLBACK));
    }

    #[test]
    fn section_kinds() {
        let base = base_doc();
        let cfg = resolve(
            &base,
            &Value::Object(Map::new()),
            &catalog(),
            &ResolveOptions::default(),
        );
        let t9 = cfg.keyboard.sections.iter().find(|s| s.id == "t9").unwrap();
        assert_eq!(t9.kind, SectionKind::T9);
        assert!(matches!(t9.layout, SectionLayout::T9 { .. }));
        assert_eq!(t9.side_symbols.len(), 5);
        let stroke = cfg
            .keyboard
            .sections
            .iter()
            .find(|s| s.id == "stroke")
            .unwrap();
        assert_eq!(stroke.kind, SectionKind::Stroke);
        let hw = cfg
            .keyboard
            .sections
            .iter()
            .find(|s| s.id == "handwriting")
            .unwrap();
        assert_eq!(hw.kind, SectionKind::Handwriting);
        let number = cfg
            .keyboard
            .sections
            .iter()
            .find(|s| s.id == "number")
            .unwrap();
        assert_eq!(number.kind, SectionKind::Columns);
        assert!(matches!(number.layout, SectionLayout::Panel { .. }));
        let qwerty = cfg
            .keyboard
            .sections
            .iter()
            .find(|s| s.id == "qwerty")
            .unwrap();
        assert_eq!(qwerty.kind, SectionKind::Full);
        let rows = match &qwerty.layout {
            SectionLayout::Rows { rows, .. } => rows,
            _ => panic!(),
        };
        assert_eq!(rows.len(), 4);
        // 手势解析
        let q = qwerty.keys.get("q").unwrap();
        assert_eq!(q.tap.as_ref().unwrap().value, "q");
        let shift = qwerty.keys.get("shift").unwrap();
        assert_eq!(shift.double_tap.as_ref().unwrap().value, "shift_caps");
    }

    #[test]
    fn tablet_section_replacement() {
        let base = base_doc();
        let cfg = resolve(
            &base,
            &Value::Object(Map::new()),
            &catalog(),
            &ResolveOptions {
                is_tablet: true,
                ..Default::default()
            },
        );
        let ids: Vec<&str> = cfg
            .keyboard
            .sections
            .iter()
            .map(|s| s.id.as_str())
            .collect();
        assert!(ids.contains(&"qwerty_tablet"));
        assert!(ids.contains(&"number_tablet"));
        assert!(!ids.contains(&"qwerty"));
        assert!(!ids.contains(&"number"));
        assert!(ids.contains(&"qwerty_en_tablet"));
    }

    #[test]
    fn custom_overlay_unsupported() {
        let base = base_doc();
        let custom = crate::parser::yaml_to_value(
            r#"
keyboard:
  qwerty:
    keys:
      q:
        sound: standard
"#,
        )
        .unwrap();
        // 目标 3.7.2：sound 不支持（introduced 3.7.3-dev）
        let cfg = resolve(
            &base,
            &custom,
            &catalog(),
            &ResolveOptions {
                target_version: Some("3.7.2".into()),
                ..Default::default()
            },
        );
        assert_eq!(cfg.unsupported_fields.len(), 1);
        assert_eq!(cfg.unsupported_fields[0].feature_id, "key.sound");
        assert_eq!(
            cfg.unsupported_fields[0].path,
            "/keyboard/qwerty/keys/q/sound"
        );
        // 文档层合并保留了手势
        let q = cfg
            .keyboard
            .sections
            .iter()
            .find(|s| s.id == "qwerty")
            .unwrap()
            .keys
            .get("q")
            .unwrap();
        assert_eq!(q.tap.as_ref().unwrap().value, "q");
        assert_eq!(q.sound.as_deref(), Some("standard"));
    }

    #[test]
    fn prune_unsupported_fields() {
        let custom = crate::parser::yaml_to_value(
            r#"
keyboard:
  qwerty:
    keys:
      q:
        sound: standard
        tap: "q"
"#,
        )
        .unwrap();
        let removed = vec![UnsupportedField {
            path: "/keyboard/qwerty/keys/q/sound".into(),
            feature_id: "key.sound".into(),
            introduced_in: "3.7.3-dev.eca73d57".into(),
        }];
        let out = prune_unsupported(&custom, &removed);
        let q = &out["keyboard"]["qwerty"]["keys"]["q"];
        assert!(q.get("sound").is_none());
        assert_eq!(q["tap"], "q");
    }
}
