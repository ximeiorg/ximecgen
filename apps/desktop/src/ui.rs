//! UI 设计令牌：品牌渐变/语义色/kbd 提示/对话框头。
//!
//! 各渲染函数共用的视觉常量收在这里，避免魔法数散落（对齐 better-ui 的
//! 「每个数值都是可辩护的选择」）。

use gpui_kit::base::StyledExt;
use gpui_kit::component::theme::ThemeColor;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, linear_color_stop, linear_gradient, px, rems, rgb, white, Background, Div, Hsla,
    ParentElement, Styled,
};

/// 品牌渐变：Xime 紫→蓝（135°），标题栏徽标与启动屏 Hero 共用。
pub fn brand_gradient() -> Background {
    linear_gradient(
        135.,
        linear_color_stop(rgb(0x78_28C8), 0.),
        linear_color_stop(rgb(0x00_6FEE), 1.),
    )
}

/// 品牌徽标：渐变圆角方块 + 白色 X（`size` px，圆角随尺寸）。
pub fn brand_mark(size: f32) -> Div {
    div()
        .size(px(size))
        .rounded(px(size * 0.28))
        .bg(brand_gradient())
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .font_semibold()
        .text_color(white())
        .child("X")
}

/// 语义色：校验通过（绿）。
pub fn ok_color() -> Hsla {
    rgb(0x17_C964).into()
}

/// 语义色：警告（琥珀）。
pub fn warn_color() -> Hsla {
    rgb(0xF5_A524).into()
}

/// 语义色：错误（红）。
pub fn err_color() -> Hsla {
    rgb(0xE0_4F4F).into()
}

/// 语义色：旧 schema 提示（蓝）。
pub fn hint_color() -> Hsla {
    rgb(0x3B_82F6).into()
}

/// kbd 提示小键帽（⌘K / ↑↓ / ↵ 风格）。
pub fn kbd_chip(colors: &ThemeColor, label: &str) -> Div {
    div()
        .rounded(px(4.))
        .border_1()
        .border_color(colors.border)
        .bg(colors.muted.opacity(0.55))
        .px(rems(0.3125))
        .py(px(1.))
        .text_xs()
        .font_medium()
        .text_color(colors.muted_foreground)
        .child(label.to_string())
}

/// 对话框头：标题 + 副标题（右侧控件由调用方自行拼行）。
pub fn dialog_header(colors: &ThemeColor, title: &str, sub: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .text_sm()
                .font_semibold()
                .text_color(colors.foreground)
                .child(title.to_string()),
        )
        .when(!sub.is_empty(), |d| {
            d.child(
                div()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child(sub.to_string()),
            )
        })
}

/// 覆盖层 scrim：统一压暗浓度（Apple 材质层级——大面用更重 scrim）。
pub fn scrim_opacity() -> f32 {
    0.45
}

/// 分区标题（前导强调条 + 半粗标题）：检查器/工程信息/配色方案共用。
pub fn form_section_title(colors: &ThemeColor, title: &str) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(rems(0.375))
        .child(
            div()
                .w(px(2.5))
                .h(px(11.))
                .rounded_sm()
                .bg(colors.primary.opacity(0.75)),
        )
        .child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(colors.foreground.opacity(0.85))
                .child(title.to_string()),
        )
}
