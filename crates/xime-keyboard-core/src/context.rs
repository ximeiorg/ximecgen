//! 预览上下文（计划 §3.2「输入」）。

use serde::{Deserialize, Serialize};

/// 设备档。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DeviceProfile {
    #[default]
    PhonePortrait,
    PhoneLandscape,
    /// `smallestWidth >= 600dp`。
    Tablet,
    /// 浮窗（可选）。
    FloatingWindow,
}

/// 明暗模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DarkMode {
    Light,
    Dark,
    #[default]
    FollowSystem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ShiftState {
    #[default]
    Off,
    Single,
    Caps,
}

/// 一次场景计算的完整输入上下文。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewContext {
    pub device: DeviceProfile,
    /// 可用区域宽（dp）。
    pub width_dp: f32,
    /// 可用区域高（dp）。
    pub height_dp: f32,
    /// 设备缩放（渲染器按此输出整数像素）。
    pub scale: f32,
    pub dark: DarkMode,
    pub is_ascii: bool,
    pub shift: ShiftState,
    /// 当前键盘 section / 面板（`qwerty`、`number`、`t9` …）。
    pub section: String,
    /// 语言/方案名（空格键文案、候选栏示例等）。
    #[serde(default)]
    pub language: Option<String>,
}

impl Default for PreviewContext {
    fn default() -> Self {
        Self {
            device: DeviceProfile::default(),
            // Xime 典型手机竖屏预览档
            width_dp: 360.0,
            height_dp: 640.0,
            scale: 3.0,
            dark: DarkMode::default(),
            is_ascii: false,
            shift: ShiftState::default(),
            section: "qwerty".into(),
            language: None,
        }
    }
}
