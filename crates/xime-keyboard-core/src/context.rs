//! 预览上下文（计划 §3.2「输入」、`docs/scene-ir.md` §1）。
//!
//! 一次场景计算的完整输入：设备档、可用宽高/安全区/缩放、明暗、
//! Shift / 中英 / 当前 section、选中方案、候选栏状态与字体资源表。

use std::collections::BTreeMap;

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

/// 安全区内边距（dp，屏幕四缘系统占位：状态栏 / 导航栏等）。
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct SafeArea {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

/// 玻璃态预览用模拟 backdrop（预览近似；`None` = 不绘制）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PreviewBackdrop {
    #[default]
    None,
    Warm,
    Cool,
    Night,
}

/// 候选栏状态（静态示例内容由上下文提供；选中态高亮）。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CandidateBar {
    /// 候选文案（按显示顺序）。
    pub items: Vec<String>,
    /// 当前选中候选下标。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<usize>,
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
    /// 安全区内边距（dp）。
    #[serde(default)]
    pub safe_area: SafeArea,
    pub dark: DarkMode,
    pub is_ascii: bool,
    pub shift: ShiftState,
    /// 当前键盘 section / 面板（`qwerty`、`number`、`t9` …）。
    pub section: String,
    /// 当前选中配色方案名（`color_schemes` 键）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheme: Option<String>,
    /// 语言/方案名（空格键文案、候选栏示例等）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// 候选栏状态（缺省不显示候选栏）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate_bar: Option<CandidateBar>,
    /// 字体资源表：字体族名 → 工程资源路径（`fonts/` 相对路径；查找规则见
    /// `docs/font-policy.md`）。
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fonts: BTreeMap<String, String>,
    /// 玻璃态模拟 backdrop（预览近似；缺省不绘制）。
    #[serde(default, skip_serializing_if = "PreviewBackdrop::is_none")]
    pub backdrop: PreviewBackdrop,
}

impl PreviewBackdrop {
    pub fn is_none(&self) -> bool {
        matches!(self, PreviewBackdrop::None)
    }
}

impl Default for PreviewContext {
    fn default() -> Self {
        Self {
            device: DeviceProfile::default(),
            // Xime 典型手机竖屏预览档（真机截图实测反推：360dp 宽机键宽
            // 31.3dp / 行距 53dp，本档 31.2 / 54 吻合；勿单提屏高——键宽被
            // 360 定死，行高会随 35% 比例拉长键形）
            width_dp: 360.0,
            height_dp: 640.0,
            scale: 3.0,
            safe_area: SafeArea::default(),
            dark: DarkMode::default(),
            is_ascii: false,
            shift: ShiftState::default(),
            section: "qwerty".into(),
            scheme: None,
            language: None,
            candidate_bar: None,
            fonts: BTreeMap::new(),
            backdrop: PreviewBackdrop::None,
        }
    }
}
