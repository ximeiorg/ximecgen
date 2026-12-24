//! 键盘核心：布局计算 + 场景 IR + 交互状态机（计划 §3.2、§3.8，`docs/scene-ir.md`）。
//!
//! 零 GPUI / Compose / JS 依赖；确定性输出：同一
//! （文档 + 基座 + 上下文）产出字节级一致的 `KeyboardScene`。

pub mod context;
pub mod interaction;
pub mod ir;

pub use context::{DarkMode, DeviceProfile, PreviewContext, ShiftState};
pub use interaction::{AnimSpec, Command, InputEvent, InteractionFrame, KeyState, KeyVisualState};
pub use ir::{
    BubbleItem, BubbleNode, ClipNode, Fill, GradientStop, GroupNode, HitRegion, HitSlot, IconId,
    IconNode, ImageFit, ImageNode, KeyMeta, KeyboardScene, Layers, Node, OverlayNode, Rect,
    RoundedRectNode, ShadowParams, TextAlign, TextNode,
};
