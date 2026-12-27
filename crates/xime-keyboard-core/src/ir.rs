//! 场景 IR（计划 §3.2 输出、`docs/scene-ir.md`）。
//!
//! 单位统一 dp；图层 z-order 固定：background → candidateBar → keys → overlays。
//! 最小图元集合，非通用 UI 框架。
//!
//! 稳定节点 ID = 层名 + 索引路径（如 `keys/2/1`），由结构决定、跨构建稳定；
//! 每层/每节点内容哈希（canonical JSON + blake3）供渲染缓存与脏区失效
//! （`docs/preview-pipeline.md`）。

use serde::{Deserialize, Serialize};

use crate::context::PreviewContext;

/// IR schema 版本（黄金快照带版本；字段变化时递增）。
pub const SCHEMA_VERSION: u32 = 1;

/// 图层标识（z-order 固定顺序，变体声明序即渲染序）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerId {
    Background,
    CandidateBar,
    Keys,
    Overlays,
}

impl LayerId {
    pub const ALL: [LayerId; 4] = [
        LayerId::Background,
        LayerId::CandidateBar,
        LayerId::Keys,
        LayerId::Overlays,
    ];

    /// 序列化/稳定 ID 用名称。
    pub fn as_str(&self) -> &'static str {
        match self {
            LayerId::Background => "background",
            LayerId::CandidateBar => "candidate_bar",
            LayerId::Keys => "keys",
            LayerId::Overlays => "overlays",
        }
    }
}

/// 稳定节点路径：层 + 树内索引（如 `keys/2/1` = keys 层第 2 个节点的第 1 个子节点）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodePath {
    pub layer: LayerId,
    pub indices: Vec<usize>,
}

impl NodePath {
    /// 稳定 ID 字符串（`层名/i/j/...`）。
    pub fn as_id(&self) -> String {
        let mut s = String::from(self.layer.as_str());
        for i in &self.indices {
            s.push('/');
            s.push_str(&i.to_string());
        }
        s
    }
}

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
    Image {
        src: String,
        fit: ImageFit,
        /// 单色 tint（Compose `ColorFilter.tint` 同语义：RGB ← tint 色、
        /// A ← 原 alpha × tint alpha）；None = 原图。候选栏 `toolbar_icon_tint`
        /// 载体（Q-34）。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tint: Option<u32>,
    },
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

impl ImageFit {
    /// 配置字符串解析（未知回退 cover）。
    pub fn parse(s: &str) -> Option<ImageFit> {
        Some(match s {
            "cover" => ImageFit::Cover,
            "contain" => ImageFit::Contain,
            "fill" => ImageFit::Fill,
            "fit_width" => ImageFit::FitWidth,
            "fit_height" => ImageFit::FitHeight,
            "none" => ImageFit::None,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ShadowParams {
    pub elevation: f32,
    pub shape_radius: f32,
    /// 0xRRGGBB。
    pub color: u32,
    pub alpha: f32,
}

/// Group 变换（平移 + 缩放；按压/气泡动画由渲染器按参数执行）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub offset_x: f32,
    pub offset_y: f32,
    /// 1.0 = 原大。
    pub scale: f32,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupNode {
    pub children: Vec<Node>,
    /// 动画变换（缺省 = 单位变换）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform: Option<Transform>,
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

/// 文本纵向锚点（相对文本框）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextVAlign {
    Top,
    #[default]
    Center,
    Bottom,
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
    /// 纵向锚点（基线定位约定见 `docs/scene-ir.md` §7）。
    #[serde(default)]
    pub vertical: TextVAlign,
    /// 0 = 不限行数。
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
    Tab,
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
    /// 自定义图标（`keys.<id>.icon`，相对资源根；单色随 `color` 着色，
    /// 缺图回退内置；Q-35）。空格键宽幅插画走 `Node::Image` Fill，不在此。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
}

/// 键帽单元（Q-37 背景图变体：键 Group 内替代 RoundedRect）。
///
/// 轮廓阴影（蒙版九宫格）+ 填充区纯色底 + 九宫格图片；缺图时渲染层
/// 回退纯色键帽。对照 Xime `KeyBackground.keyFaceBackground` + `keyCapShadowModifier`。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeycapNode {
    /// 键面（内缩 spacing 后）。
    pub rect: Rect,
    /// 每角圆角（rim 用；图片自带轮廓）。
    pub radii: [f32; 4],
    /// 纯色底色（0xRRGGBB / 0xAARRGGBB，玻璃键帽含 alpha）——填充区内；无蒙版时整键面。
    pub base: u32,
    /// 背景图（相对资源根路径；`.9.png` 九宫格）。
    pub image: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<ShadowParams>,
    /// 上下高光边（0–1）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rim: Option<f32>,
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
    /// 整体透明度（0–1；淡入动画用，缺省 1）。
    #[serde(default = "default_opacity", skip_serializing_if = "is_full_opacity")]
    pub opacity: f32,
}

fn default_opacity() -> f32 {
    1.0
}

fn is_full_opacity(v: &f32) -> bool {
    *v == 1.0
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
    /// 键帽背景图键面（Q-37）。
    Keycap(KeycapNode),
    Text(TextNode),
    Icon(IconNode),
    Image(ImageNode),
    Bubble(BubbleNode),
    Overlay(OverlayNode),
}

impl Node {
    /// 子节点（容器图元）；非容器为空。差值下降与命中遍历用。
    pub fn children(&self) -> &[Node] {
        match self {
            Node::Group(g) => &g.children,
            Node::Clip(c) => &c.content,
            Node::Overlay(o) => &o.content,
            _ => &[],
        }
    }

    /// 节点内容哈希（canonical JSON + blake3）：渲染缓存 key 的节点分量。
    pub fn content_hash(&self) -> String {
        let json = serde_json::to_string(self).expect("node must serialize");
        blake3::hash(json.as_bytes()).to_string()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Layers {
    pub background: Vec<Node>,
    pub candidate_bar: Vec<Node>,
    pub keys: Vec<Node>,
    pub overlays: Vec<Node>,
}

impl Layers {
    pub fn get(&self, layer: LayerId) -> &[Node] {
        match layer {
            LayerId::Background => &self.background,
            LayerId::CandidateBar => &self.candidate_bar,
            LayerId::Keys => &self.keys,
            LayerId::Overlays => &self.overlays,
        }
    }
}

/// 四层内容哈希（渲染缓存与脏区判定；`docs/preview-pipeline.md` §4）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerHashes {
    pub background: String,
    pub candidate_bar: String,
    pub keys: String,
    pub overlays: String,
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
    /// 目标 Xime 版本（黄金快照与兼容展示用）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_version: Option<String>,
    pub layers: Layers,
    #[serde(default)]
    pub keys: Vec<KeyMeta>,
}

impl KeyboardScene {
    /// 键区裁切框（px）：全部 hit_rect 联合 + 8dp 边距，夹进画布。
    /// 舞台「键盘」取景用（候选栏并入——独立层非键，不并会被裁掉）。
    pub fn keyboard_crop_rect(&self, scale: f32) -> Option<(u32, u32, u32, u32)> {
        const PAD_DP: f32 = 8.;
        let mut x0 = f32::MAX;
        let mut y0 = f32::MAX;
        let mut x1 = f32::MIN;
        let mut y1 = f32::MIN;
        for k in &self.keys {
            x0 = x0.min(k.hit_rect.x);
            y0 = y0.min(k.hit_rect.y);
            x1 = x1.max(k.hit_rect.x + k.hit_rect.w);
            y1 = y1.max(k.hit_rect.y + k.hit_rect.h);
        }
        // 候选栏并入取景（独立层非键——否则 Keyboard fit 会把候选栏裁掉）
        fn union_nodes(nodes: &[Node], acc: &mut (f32, f32, f32, f32)) {
            for n in nodes {
                match n {
                    Node::RoundedRect(r) => {
                        acc.0 = acc.0.min(r.rect.x);
                        acc.1 = acc.1.min(r.rect.y);
                        acc.2 = acc.2.max(r.rect.x + r.rect.w);
                        acc.3 = acc.3.max(r.rect.y + r.rect.h);
                    }
                    Node::Text(t) => {
                        acc.0 = acc.0.min(t.rect.x);
                        acc.1 = acc.1.min(t.rect.y);
                        acc.2 = acc.2.max(t.rect.x + t.rect.w);
                        acc.3 = acc.3.max(t.rect.y + t.rect.h);
                    }
                    other => union_nodes(other.children(), acc),
                }
            }
        }
        if !self.layers.candidate_bar.is_empty() {
            let mut acc = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            union_nodes(&self.layers.candidate_bar, &mut acc);
            if acc.2 > acc.0 && acc.3 > acc.1 {
                x0 = x0.min(acc.0);
                y0 = y0.min(acc.1);
                x1 = x1.max(acc.2);
                y1 = y1.max(acc.3);
            }
        }
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let cw = self.context.width_dp;
        let ch = self.context.height_dp;
        let x = (x0 - PAD_DP).max(0.);
        let y = (y0 - PAD_DP).max(0.);
        let w = ((x1 + PAD_DP) - x).min(cw - x);
        let h = ((y1 + PAD_DP) - y).min(ch - y);
        Some((
            (x * scale).round() as u32,
            (y * scale).round() as u32,
            (w * scale).round() as u32,
            (h * scale).round() as u32,
        ))
    }

    pub fn new(context: PreviewContext) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            context,
            target_version: None,
            layers: Layers::default(),
            keys: Vec::new(),
        }
    }

    /// 确定性内容哈希：canonical JSON（preserve_order）+ blake3。
    /// 同一输入必须产出相同哈希（黄金测试与跨端一致性校验）。
    pub fn content_hash(&self) -> String {
        let json = self.to_json().expect("scene must serialize");
        blake3::hash(json.as_bytes()).to_string()
    }

    /// canonical JSON（紧凑；黄金快照用 pretty 变体见测试）。
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// 四层内容哈希（空层哈希 = 空数组的 blake3，恒定可复现）。
    pub fn layer_hashes(&self) -> LayerHashes {
        let h = |nodes: &[Node]| -> String {
            let json = serde_json::to_string(nodes).expect("layer must serialize");
            blake3::hash(json.as_bytes()).to_string()
        };
        LayerHashes {
            background: h(&self.layers.background),
            candidate_bar: h(&self.layers.candidate_bar),
            keys: h(&self.layers.keys),
            overlays: h(&self.layers.overlays),
        }
    }

    /// 全部节点的稳定 ID（层序 + 深度优先）。
    pub fn node_ids(&self) -> Vec<String> {
        let mut out = Vec::new();
        for layer in LayerId::ALL {
            let mut path = NodePath {
                layer,
                indices: Vec::new(),
            };
            walk(self.layers.get(layer), &mut path, &mut |id| out.push(id));
        }
        out
    }
}

/// 深度优先遍历节点（含容器自身），回调稳定 ID 字符串。
fn walk(nodes: &[Node], path: &mut NodePath, out: &mut impl FnMut(String)) {
    for (i, node) in nodes.iter().enumerate() {
        path.indices.push(i);
        out(path.as_id());
        let children = node.children();
        if !children.is_empty() {
            walk(children, path, out);
        }
        path.indices.pop();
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
