//! 解析告警模型（`docs/gesture-model.md` §11、`docs/cli-spec.md` 错误结构）。
//!
//! 告警不阻塞解析：未知动作/预设降级、非法值回退、截断等一律记录后继续。

use serde::{Deserialize, Serialize};

/// 告警码（稳定字符串，CLI/编辑器按码过滤）。
pub mod code {
    pub const UNKNOWN_ACTION: &str = "unknown-action";
    pub const UNKNOWN_COMMAND: &str = "unknown-command";
    pub const UNKNOWN_PRESET: &str = "unknown-preset";
    pub const UNKNOWN_GESTURE_FIELD: &str = "unknown-gesture-field";
    pub const LONG_PRESS_ARRAY: &str = "long-press-array";
    pub const LONG_PRESS_DISPLAY: &str = "long-press-display";
    pub const LONG_PRESS_TRUNCATED: &str = "long-press-truncated";
    pub const LONG_PRESS_EMPTY_ITEM: &str = "long-press-empty-item";
    pub const LONG_PRESS_MULTI_BUBBLE: &str = "long-press-multi-bubble";
    pub const DOUBLE_TAP_NON_SHIFT: &str = "double-tap-non-shift";
    pub const WIDTH_NON_POSITIVE: &str = "width-non-positive";
    pub const UNKNOWN_SECTION_TYPE: &str = "unknown-section-type";
    pub const UNKNOWN_KEY_COLOR: &str = "unknown-key-color";
    pub const SHADOW_ELEVATION_FALLBACK: &str = "shadow-elevation-fallback";
    pub const GLASS_CLAMPED: &str = "glass-clamped";
    pub const ROW_ALIGN_UNKNOWN: &str = "row-align-unknown";
    pub const ROW_WIDTH_INVALID: &str = "row-width-invalid";
    pub const VERSION_CONSTRAINT: &str = "version-constraint";
    pub const UNSUPPORTED_FIELD: &str = "unsupported-field";
    pub const MERGED_GROUP_EMPTY: &str = "merged-group-empty";
}

/// 单条解析告警。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParseWarning {
    /// 稳定告警码（见 [`code`]）。
    pub code: String,
    /// 人类可读消息（中文）。
    pub message: String,
    /// 配置路径（JSON Pointer）。
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl ParseWarning {
    pub fn new(code: &str, path: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
            path: path.to_string(),
            hint: None,
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

/// 告警收集器。
#[derive(Debug, Default)]
pub struct WarningSink {
    warnings: Vec<ParseWarning>,
}

impl WarningSink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, warning: ParseWarning) {
        self.warnings.push(warning);
    }

    pub fn warn(&mut self, code: &str, path: &str, message: impl Into<String>) {
        self.push(ParseWarning::new(code, path, message));
    }

    pub fn into_vec(self) -> Vec<ParseWarning> {
        self.warnings
    }

    pub fn is_empty(&self) -> bool {
        self.warnings.is_empty()
    }

    pub fn len(&self) -> usize {
        self.warnings.len()
    }
}
