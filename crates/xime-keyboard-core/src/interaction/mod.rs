//! 交互状态机（计划 §3.2、§3.8.0；`docs/scene-ir.md` §6、`docs/gesture-model.md`）。
//!
//! - `mod.rs`：输入/输出契约（事件、帧、命令、动画参数）；
//! - `machine.rs`：状态机本体（命中/手势判定/气泡/Shift/面板/输出联动）。

use serde::{Deserialize, Serialize};

use crate::ir::Node;
use crate::ShiftState;

pub mod machine;

pub use machine::{
    BubblePalette, InteractionMachine, InteractionState, MachineOptions, PanelTarget, PreviewMode,
};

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
    SetPanel {
        section: String,
    },
    ToggleAscii,
    ShiftSingle,
    ShiftCaps,
    PressKey {
        key_id: String,
    },
    ShowBubble {
        key_id: String,
    },
    DismissBubble,
    CommitText {
        text: String,
    },
    /// 退格（预览删除输出尾部 n 字符；长按删除 = repeat）。
    Delete {
        count: u32,
    },
    ClearAll,
    UndoClear,
    RepeatSpace {
        times: u32,
    },
    /// 候选序号（0 起，预览侧转换；越界退化空格）。
    SelectCandidate {
        index: usize,
    },
    MoveCursor {
        delta: i32,
    },
    CycleSchema,
    /// UI 路由（emoji/symbol/voice/ime_picker 等）。
    SwitchRoute {
        route: String,
    },
    /// 编辑器菜单动作（`select_all`/`copy`/`cut`/`paste`/`undo`/`redo`/`repeat`；
    /// 输出区与预览剪贴板语义，redo 为预览补全的 undo 对偶——Xime 闭集无此项）。
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    Repeat,
}

/// 方向（四向滑动）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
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
    /// 预览输出区文本（状态机维护）。
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub output: String,
    /// 输出区全选高亮（`select_all` 动作；下次编辑清除）。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub select_all: bool,
    /// Shift 状态（宿主据此重建场景）。
    #[serde(default, skip_serializing_if = "is_shift_off")]
    pub shift: Option<ShiftState>,
    /// ascii 态。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_ascii: bool,
    /// 当前 section（面板切换后宿主重建）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// 编辑态选中键。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_key: Option<String>,
}

fn is_shift_off(s: &Option<ShiftState>) -> bool {
    matches!(s, None | Some(ShiftState::Off))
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
