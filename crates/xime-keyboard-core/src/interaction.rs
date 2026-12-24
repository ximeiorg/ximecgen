//! 交互状态机数据结构（计划 §3.2「交互状态机」、§3.8.0）。
//!
//! 状态机本体与事件处理在阶段 2.3 实现；这里先定义输入/输出契约。

use serde::{Deserialize, Serialize};

use crate::ir::Node;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum KeyVisualState {
    #[default]
    Idle,
    Pressed,
    Active,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyState {
    pub key_id: String,
    pub visual: KeyVisualState,
}

/// 预览反馈命令（不接真实 IME，仅用于预览/测试）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    SetPanel { section: String },
    ToggleAscii,
    ShiftSingle,
    ShiftCaps,
    PressKey { key_id: String },
    ShowBubble { key_id: String },
    DismissBubble,
    CommitText { text: String },
}

/// 动画参数（core 给出，渲染器/平台执行）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimSpec {
    pub duration_ms: u32,
    /// 按压缩放比等。
    pub scale: f32,
}

/// 交互帧：状态机输出，渲染器只重绘 overlay + 受影响键。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct InteractionFrame {
    #[serde(default)]
    pub key_states: Vec<KeyState>,
    #[serde(default)]
    pub commands: Vec<Command>,
    /// overlay 图元（按压高亮、气泡、滑动提示）。
    #[serde(default)]
    pub overlays: Vec<Node>,
    #[serde(default)]
    pub animation: Option<AnimSpec>,
}

/// 平台输入事件（阶段 2.3 状态机消费）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InputEvent {
    PointerDown {
        x: f32,
        y: f32,
        time_ms: u64,
    },
    PointerMove {
        x: f32,
        y: f32,
        time_ms: u64,
    },
    PointerUp {
        x: f32,
        y: f32,
        time_ms: u64,
    },
    PointerCancel,
    /// 长按计时推进。
    Tick {
        time_ms: u64,
    },
}
