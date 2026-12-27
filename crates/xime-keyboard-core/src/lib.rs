//! 键盘核心：布局计算 + 场景 IR + 交互状态机（计划 §3.2、§3.8，`docs/scene-ir.md`）。
//!
//! 零 GPUI / Compose / JS 依赖；确定性输出：同一
//! （文档 + 基座 + 上下文）产出字节级一致的 `KeyboardScene`。

pub mod context;
pub mod diff;
pub mod interaction;
pub mod invalidation;
pub mod ir;
pub mod layout;

pub use context::{
    CandidateBar, DarkMode, DeviceProfile, PreviewBackdrop, PreviewContext, SafeArea, ShiftState,
};
pub use diff::SceneDiff;
pub use interaction::{
    machine::{BubblePalette, InteractionMachine, InteractionState, MachineOptions, PanelTarget},
    AnimSpec, Command, Direction, InputEvent, InteractionFrame, KeyState, KeyVisualState,
    PreviewMode,
};
pub use ir::{
    BubbleItem, BubbleNode, ClipNode, Fill, GradientStop, GroupNode, HitRegion, HitSlot, IconId,
    IconNode, ImageFit, ImageNode, KeyMeta, KeyboardScene, KeycapNode, LayerHashes, LayerId,
    Layers, Node, NodePath, OverlayNode, Rect, RoundedRectNode, ShadowParams, TextAlign, TextNode,
    TextVAlign, Transform,
};
pub use layout::{build_scene, geometry, KeyboardPalette};
