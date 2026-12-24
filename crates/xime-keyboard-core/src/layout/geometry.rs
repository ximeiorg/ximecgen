//! 布局几何常量与设备档规则（`docs/layout-geometry.md`）。

/// 平板判定：`smallestScreenWidthDp >= 600`。
pub const TABLET_SMALLEST_WIDTH_DP: f32 = 600.0;
/// 平板键圆角下限。
pub const TABLET_KEY_CORNER_RADIUS: f32 = 14.0;
/// 平板提示倍率。
pub const TABLET_HINT_EXTRA_SCALE: f32 = 1.35;
/// 候选栏高度。
pub const CANDIDATE_BAR_HEIGHT: f32 = 44.0;
/// 候选栏水平内边距。
pub const CANDIDATE_BAR_PADDING_X: f32 = 8.0;
/// 候选默认字号（sp）。
pub const CANDIDATE_TEXT_SIZE: f32 = 19.0;
/// 气泡主体高度。
pub const BUBBLE_HEIGHT: f32 = 40.0;
/// 气泡圆角。
pub const BUBBLE_CORNER_RADIUS: f32 = 8.0;
/// 气泡最小主体宽 = 键宽 × 此系数。
pub const BUBBLE_MIN_WIDTH_FACTOR: f32 = 1.8;
/// 气泡文字 padding。
pub const BUBBLE_TEXT_PADDING: f32 = 10.0;
/// 气泡阴影半径。
pub const BUBBLE_SHADOW_RADIUS: f32 = 4.0;
/// 长按触发。
pub const LONG_PRESS_MS: u64 = 400;
/// 长按移动取消容差。
pub const LONG_PRESS_MOVE_TOLERANCE_DP: f32 = 5.0;
/// 标准滑动阈值（上/下）。
pub const SWIPE_THRESHOLD_DP: f32 = 50.0;
/// 紧凑（手机横屏分体）阈值。
pub const SWIPE_THRESHOLD_COMPACT_DP: f32 = 15.0;
/// 紧凑左右滑阈值。
pub const SWIPE_THRESHOLD_COMPACT_HORIZONTAL_DP: f32 = 30.0;
/// 气泡显示阈值 = 方向阈值 × 此系数。
pub const BUBBLE_SHOW_FACTOR: f32 = 0.3;
/// 方向判定：上下需 `|dy| > |dx| * 此系数`。
pub const VERTICAL_DOMINANCE: f32 = 1.1;
/// 自适应内容缩放基准键高。
pub const CONTENT_SCALE_BASE_DP: f32 = 56.0;
/// 提示偏移基准。
pub const HINT_OFFSET_BASE_DP: f32 = 14.0;

/// 外围留白（两侧、底部），按设备档。
pub fn outer_padding(is_tablet: bool, is_landscape: bool) -> (f32, f32) {
    if is_tablet {
        (16.0, 8.0)
    } else if is_landscape {
        (4.0, 2.0)
    } else {
        (4.0, 8.0)
    }
}

/// 面板外围留白（`panelOuterPadding`，T9/笔画/面板共用）。
pub fn panel_outer_padding(is_tablet: bool, is_landscape: bool) -> (f32, f32, f32) {
    // (left, right, bottom)；横屏手机上下 2dp 由容器处理
    if is_tablet {
        (16.0, 16.0, 8.0)
    } else if is_landscape {
        (50.0, 50.0, 2.0)
    } else {
        (4.0, 4.0, 8.0)
    }
}

/// 行宽占比（`rowWidthFraction`，layout-geometry §2.1）。
///
/// 1. 行级 width 显式优先（已 clamp 0..1）；
/// 2. 行内含功能键 → 1；
/// 3. 否则 stretch → 1；uniform → keys / columns（clamp 0..1）。
pub fn row_width_fraction(
    row: &xime_config_core::rows::ResolvedRow,
    align: xime_config_core::rows::RowAlign,
    columns: Option<u32>,
    first_row_keys: usize,
) -> f32 {
    use xime_config_core::rows::RowAlign;
    if let Some(w) = row.width {
        return (w as f32).clamp(0.0, 1.0);
    }
    if row.keys.iter().any(|k| super::is_function_key(&k.id)) {
        return 1.0;
    }
    match row.align.unwrap_or(align) {
        RowAlign::Stretch => 1.0,
        RowAlign::Uniform => {
            let cols = columns.unwrap_or(first_row_keys.max(1) as u32) as f32;
            (row.keys.len() as f32 / cols).clamp(0.0, 1.0)
        }
    }
}

/// 键宽权重（`functionKeyWidth` / `letterKeyWidth`）。
///
/// `keys.<id>.width > 0` 优先，否则功能键内置默认、字母键 1。
pub fn key_width(id: &str, configured: Option<f64>, is_function: bool) -> f32 {
    if let Some(w) = configured {
        if w > 0.0 {
            return w as f32;
        }
    }
    if is_function {
        function_key_default_width(id)
    } else {
        1.0
    }
}

/// 功能键内置默认宽度。
pub fn function_key_default_width(id: &str) -> f32 {
    match id {
        "shift" | "delete" | "shift_left" | "shift_right" | "caps" => 1.4,
        "mode_change" | "enter" => 1.2,
        "earth" | "comma" => 0.8,
        "space" => 3.0,
        _ => 1.0,
    }
}

/// T9 键权重（`keyWeight`：candidates 3 / space 1.8 / enter 2 / 其他 1）。
pub fn t9_key_weight(id: &str, configured: Option<f64>) -> f32 {
    if let Some(w) = configured {
        if w > 0.0 {
            return w as f32;
        }
    }
    match id {
        "candidates" => 3.0,
        "space" => 1.8,
        "enter" => 2.0,
        _ => 1.0,
    }
}

/// 自适应内容缩放（`adaptiveKeyContentScale`：键面高/56dp clamp 1..1.5）。
pub fn content_scale(key_height_dp: f32) -> f32 {
    (key_height_dp / CONTENT_SCALE_BASE_DP).clamp(1.0, 1.5)
}

/// 提示缩放（`1 + (contentScale-1)*1.5` clamp 1..1.7）。
pub fn hint_scale(content_scale: f32) -> f32 {
    (1.0 + (content_scale - 1.0) * 1.5).clamp(1.0, 1.7)
}

/// 气泡缩放（min(hintScale, 1.5)）。
pub fn bubble_scale(content_scale: f32) -> f32 {
    hint_scale(content_scale).min(1.5)
}

/// 提示偏移（14 + (cs-1)*25 clamp 14..24）。
pub fn hint_offset(content_scale: f32) -> f32 {
    (HINT_OFFSET_BASE_DP + (content_scale - 1.0) * 25.0).clamp(14.0, 24.0)
}

/// 文本长度（字符数）。
pub fn text_len(s: &str) -> usize {
    s.chars().count()
}

/// 截断到 n 字符。
pub fn truncate(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}
