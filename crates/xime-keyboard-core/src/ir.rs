//! 场景 IR（计划 §3.2 输出、`docs/scene-ir.md`）。
//!
//! 单位统一 dp；图层 z-order 固定：background → candidateBar → keys → overlays。
//! 最小图元集合，非通用 UI 框架。阶段 2.1 补全字段并版本化。

use serde::{Deserialize, Serialize};

use crate::context::PreviewContext;

/// IR schema 版本（黄金快照带版本）。
pub const SCHEMA_VERSION: u32 = 1;

/// 逻辑矩形（dp）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GradientStop {
    /// 0.0–1.0。
    pub position: f32,
    /// 0xRRGGBB 或 0xAARRGGBB。
    pub color: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Fill {
    /// 0xRRGGBB / 0xAARRGGBB。
    Color(u32),
    /// 线性渐变：至少 2 色标；`angle` 0=左→右、90=下→上（Xime 约定，见 quirks #20）。
    Gradient {
        stops: Vec<GradientStop>,
        angle: f32,
    },
    /// 图片填充：资源路径 + fit。
    Image { src: String, fit: ImageFit },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ImageFit {
    #[default]
    Cover,
    Contain,
    Fill,
    FitWidth,
    FitHeight,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ShadowParams {
    pub elevation: f32,
    pub shape_radius: f32,
    /// 0xRRGGBB。
    pub color: u32,
    pub alpha: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupNode {
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipNode {
    pub rect: Rect,
    pub content: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoundedRectNode {
    pub rect: Rect,
    /// 每角圆角（dp），顺序：top_left, top_right, bottom_right, bottom_left。
    pub radii: [f32; 4],
    pub fill: Fill,
    /// 0–1。
    pub opacity: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<ShadowParams>,
    /// 上下高光边（`keyboard.key.rim`，0–1）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rim: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur_radius: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextNode {
    pub text: String,
    pub rect: Rect,
    /// 字体族（core 决定查找；渲染器整形）。
    pub font_family: Option<String>,
    pub font_size: f32,
    #[serde(default)]
    pub bold: bool,
    /// 0xRRGGBB / 0xAARRGGBB。
    pub color: u32,
    pub align: TextAlign,
    #[serde(default)]
    pub max_lines: u32,
    #[serde(default)]
    pub ellipsize: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TextAlign {
    #[default]
    Center,
    Left,
    Right,
}

/// 语义图标（渲染器内置矢量路径）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IconId {
    Shift,
    ShiftCaps,
    Delete,
    Enter,
    Space,
    Earth,
    Symbol,
    Emoji,
    Voice,
    CursorLeft,
    CursorRight,
    Back,
    OpenSymbols,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IconNode {
    pub icon: IconId,
    pub rect: Rect,
    pub color: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageNode {
    pub src: String,
    pub rect: Rect,
    pub fit: ImageFit,
    #[serde(default)]
    pub overlay_alpha: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BubbleNode {
    pub rect: Rect,
    /// 锚点键（越界夹取/换向由 core 计算后填入）。
    pub anchor_key: String,
    pub items: Vec<BubbleItem>,
    pub selected: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BubbleItem {
    pub rect: Rect,
    pub label: String,
    #[serde(default)]
    pub icon: Option<IconId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OverlayNode {
    /// 语义：按压高亮、滑动提示层等。
    pub kind: String,
    pub content: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Node {
    Group(GroupNode),
    Clip(ClipNode),
    RoundedRect(RoundedRectNode),
    Text(TextNode),
    Icon(IconNode),
    Image(ImageNode),
    Bubble(BubbleNode),
    Overlay(OverlayNode),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Layers {
    pub background: Vec<Node>,
    pub candidate_bar: Vec<Node>,
    pub keys: Vec<Node>,
    pub overlays: Vec<Node>,
}

/// 一个键的命中分区（dp 矩形；IR 语义元数据与交互状态机共用）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HitRegion {
    pub slot: HitSlot,
    pub rect: Rect,
}

/// 键语义元数据：命中测试、编辑定位、无障碍、测试标号。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyMeta {
    pub key_id: String,
    pub section: String,
    /// 命中矩形（dp）。
    pub hit_rect: Rect,
    /// 手势分区（未配置的槽位不出现）。
    #[serde(default)]
    pub gesture_regions: Vec<HitRegion>,
    /// 可编辑配置 JSON Pointer（如 `/keyboard/qwerty/keys/q`）。
    #[serde(default)]
    pub config_pointer: Option<String>,
}

/// 完整场景：上下文 + 固定层序 + 键语义。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyboardScene {
    pub schema_version: u32,
    pub context: PreviewContext,
    pub layers: Layers,
    #[serde(default)]
    pub keys: Vec<KeyMeta>,
}

impl KeyboardScene {
    pub fn new(context: PreviewContext) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            context,
            layers: Layers::default(),
            keys: Vec::new(),
        }
    }

    /// 确定性内容哈希：canonical JSON（preserve_order）+ blake3。
    /// 同一输入必须产出相同哈希（黄金测试与跨端一致性校验）。
    pub fn content_hash(&self) -> String {
        let json = serde_json::to_string(self).expect("scene must serialize");
        blake3::hash(json.as_bytes()).to_string()
    }
}

/// 命中分区标记（IR 与交互状态机共用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HitSlot {
    Tap,
    DoubleTap,
    LongPress,
    SwipeUp,
    SwipeDown,
    SwipeLeft,
    SwipeRight,
}
