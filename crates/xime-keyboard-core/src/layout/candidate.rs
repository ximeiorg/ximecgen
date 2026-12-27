//! 候选栏（`docs/layout-geometry.md` §9、theme-color-rules §6）。
//!
//! 高度 44dp、水平内边距 8dp；候选 19sp、选中背景 = `candidate_selected_bg`
//! ?: accent 20%、圆角 5dp。条目宽度用 core 估算（渲染器精确 shaping，仅影响盒子/选中背景）。
//!
//! 栏底色（B6）：scheme `candidate_bar_background` Background 对象（solid/gradient/
//! image 三型）> `candidate_bar_bg_color(_dark)` 平铺 token > 透明，见 [`push_bar_bg`]。
//! 空闲态（B9，app `CandidateBar.kt` Idle 分支 + `CandidateBarIcons.kt`）：左 = logo
//! （自定义图 22dp 高 / 55dp 宽上限 / `logo_background` 可选圆形按钮底，缺图回退内置
//! 占位）+ 右 = 工具栏按钮组（18 个可覆盖 id，超宽前缘截断）+ hide_keyboard 钉右缘；
//! 自定义图标按 id 覆盖，`toolbar_icon_tint` 控制单色 tint。

use crate::ir::{Fill, ImageFit, Node, Rect, RoundedRectNode, TextAlign, TextNode, TextVAlign};
use crate::PreviewContext;
use xime_config_core::color::argb_channels;
use xime_config_core::resolved::{CandidateBarIcons, ResolvedConfig};

use super::geometry::{CANDIDATE_BAR_HEIGHT, CANDIDATE_BAR_PADDING_X};
use super::palette::{apply_alpha, bg_fill, BgFill, KeyboardPalette};
use super::{estimate_text_width, FontRoles};

/// 圆形图标按钮规格（app `IconButtonMetrics.kt`）：30dp 圆底/触控区 + 22dp 图标。
const ICON_BUTTON: f32 = 30.0;
const ICON_GLYPH: f32 = 22.0;
/// logo 宽度上限 = 22dp × 2.5（app `CandidateBarLogo`：maxWidthDp = glyph × 2.5）。
const LOGO_MAX_W: f32 = ICON_GLYPH * 2.5;
/// 工具栏按钮槽宽：30dp 按钮 + 左右 5dp padding（app CandidateBar Idle 分支）。
const TOOL_SLOT: f32 = ICON_BUTTON + 10.0;
/// 内置回退占位块（ximecgen 占位：24dp 圆角块 + accent 18%；app 对位为
/// Material 内置图标回退——ximecgen 不扩图标矢量，占位块即 Q-34 的「内置占位」）。
const PLACEHOLDER: f32 = 24.0;

/// 工具栏按钮 id（app `ToolbarButton.kt` 枚举序 17 个内置）。
const TOOLBAR_IDS: [&str; 17] = [
    "emoji",
    "clipboard",
    "schema",
    "switches",
    "quick_phrase",
    "symbol",
    "float",
    "select_all",
    "undo",
    "redo",
    "copy",
    "paste",
    "home",
    "end",
    "handwriting_lookup",
    "edit",
    "voice",
];
/// 收起键盘按钮：不在 `toolbar_buttons` 偏好列表里，CandidateBar Idle 分支
/// 单独渲染（`toolbarIconFor("hide_keyboard")` 覆盖图标）。
const HIDE_KEYBOARD: &str = "hide_keyboard";

/// 构建候选栏；返回占用高度（无候选 = 0）。
pub(crate) fn build(
    layer: &mut Vec<Node>,
    cfg: &ResolvedConfig,
    ctx: &PreviewContext,
    palette: &KeyboardPalette,
    width_dp: f32,
) -> f32 {
    let Some(bar) = ctx.candidate_bar.as_ref() else {
        return 0.0;
    };
    let items: Vec<String> = bar.items.iter().take(20).cloned().collect();
    if items.is_empty() {
        // 空闲态：logo（左）+ 工具栏按钮组（右）——见 build_idle
        build_idle(layer, cfg, palette, width_dp, CANDIDATE_BAR_HEIGHT);
        return CANDIDATE_BAR_HEIGHT;
    }
    let h = CANDIDATE_BAR_HEIGHT;
    let fonts = FontRoles::from_config(cfg, ctx);
    let size = super::geometry::CANDIDATE_TEXT_SIZE;

    // 栏底色（B6；候选/空闲态同一入口）
    push_bar_bg(layer, cfg, palette, width_dp, h);

    let mut x = CANDIDATE_BAR_PADDING_X;
    for (i, item) in items.iter().enumerate() {
        let selected = bar.selected == Some(i);
        let text_w = estimate_text_width(item, size);
        let item_w = text_w + 8.0; // horizontal 4dp × 2
        if x + item_w > width_dp - CANDIDATE_BAR_PADDING_X {
            break; // 越界截断（近似）
        }
        if selected {
            let bg = palette
                .candidate_selected_bg
                .unwrap_or(apply_alpha(palette.accent, 0.2));
            layer.push(Node::RoundedRect(RoundedRectNode {
                rect: Rect {
                    x,
                    y: (h - 28.0) / 2.0,
                    w: item_w,
                    h: 28.0,
                },
                radii: [5.0; 4],
                fill: crate::ir::Fill::Color(bg),
                opacity: 1.0,
                shadow: None,
                rim: None,
                blur_radius: None,
            }));
        }
        let color = if selected {
            palette.candidate_selected_text
        } else {
            palette.candidate_text
        };
        layer.push(Node::Text(TextNode {
            text: item.clone(),
            rect: Rect {
                x,
                y: 0.0,
                w: item_w,
                h,
            },
            font_family: fonts.candidate.map(str::to_string),
            font_size: size,
            bold: selected,
            color,
            align: TextAlign::Center,
            vertical: TextVAlign::Center,
            max_lines: 1,
            ellipsize: true,
        }));
        x += item_w + 2.0; // 条目间距（近似）
    }
    h
}

/// 栏底色节点（B6；压层底，候选/空闲态共用）。
///
/// 优先级（app 源码证据）：
/// 1. `color_schemes.<id>.candidate_bar_background` Background 对象（solid/gradient/
///    image 三型；消费范式 = `build_background`：image = 兜底色节点 + 图片节点 +
///    overlay 遮罩节点）；
/// 2. `candidate_bar_bg_color(_dark)` 平铺 token（scheme → `keyboard.colors` 全局，
///    `palette.candidate_bar_bg` 已含两级回退；null = 不画、透出键盘背景）；
/// 3. 皆无 → 透明。
///
/// 依据：app HEAD 的 CandidateBar 渲染 `visuals.backgroundColor` =
/// `getCandidateBarBackgroundColor`（KeyboardTheme.kt:549-556），只读平铺 token
/// （`resolveCandidateBarBgColor` KeyboardTheme.kt:301-303，scheme 无字段回退全局）；
/// `candidate_bar_background` 对象在 app HEAD 被解析（KeysConfigHelper.kt:577）、
/// 合并（:2651）、存入方案（KeyboardTheme.kt:274,483）但尚无渲染消费者
/// （config-quirks Q-27「解析存储但渲染未使用」）。ximecgen 按键盘背景的同款先例
/// 接入对象：对象优先于平铺 token（`resolveBgColor` KeyboardTheme.kt:279-297 对象
/// 先、平铺回退；对象的 solid/gradient 首色同时覆盖平铺消费者），语料
/// （sougou/wetype/fcitx5）两字段一致书写。
fn push_bar_bg(
    layer: &mut Vec<Node>,
    cfg: &ResolvedConfig,
    palette: &KeyboardPalette,
    width_dp: f32,
    h: f32,
) {
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        w: width_dp,
        h,
    };
    let radii = [0.0; 4]; // 栏本体直角
    let scheme = cfg.color_schemes.get(&palette.scheme_id);
    let bg = scheme.and_then(|s| s.candidate_bar_background.as_deref());
    match bg.and_then(|b| bg_fill(b, palette.is_dark)) {
        Some(BgFill::Image {
            src,
            fit,
            overlay_alpha,
        }) => {
            // 兜底色（缺图/加载失败时可见；平铺 token 即键盘背景 palette.keyboard_bg
            // 的同款回退字段）
            if let Some(token) = palette.candidate_bar_bg {
                layer.push(rr_node(rect, radii, Fill::Color(normalize_hex(token))));
            }
            // 图片（整栏；栏背景不叠 board_alpha——app Column.background 原样取色）
            layer.push(rr_node(
                rect,
                radii,
                Fill::Image {
                    src,
                    fit,
                    tint: None,
                },
            ));
            // 图片上叠半透明黑色遮罩
            if overlay_alpha > 0.0 {
                let a = (overlay_alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
                layer.push(rr_node(rect, radii, Fill::Color(a << 24)));
            }
        }
        Some(bf) => {
            // solid / gradient（bg_fill 已做 dark 选色 + 不透明化）
            layer.push(rr_node(rect, radii, bf.into_fill()));
        }
        None => {
            // 平铺 token 回退（0xRRGGBB 补 FF alpha，同 app longToColor）
            if let Some(c) = palette.candidate_bar_bg {
                layer.push(rr_node(rect, radii, Fill::Color(normalize_hex(c))));
            }
        }
    }
}

/// 空闲态候选栏（app `CandidateBar.kt` Idle 分支）：
/// 左 = logo（[`push_builtin_logo`] 内置占位 / 自定义图）+ 4dp 间隙；
/// 右 = 工具栏按钮组（40dp/槽、超宽整槽截断——app 为 horizontalScroll 行，静态
/// 预览保留前缘窗口）+ 4dp 间隙 + hide_keyboard 钉右缘。
///
/// 按钮集合依据：app 空闲态工具栏 = `toolbar_buttons` 偏好（SettingsPreferences.
/// kt:123-128，默认 `ToolbarButton.DEFAULT_VISIBLE` = 空集）+ 恒显的 hide_keyboard；
/// 可覆盖 id 全集 = ToolbarButton 17 内置 + hide_keyboard。ximecgen 未建模
/// `toolbar_buttons` 偏好 → 预览画全量 18 id（截断行为对位 app 溢出滚动的前缘视图）。
fn build_idle(
    layer: &mut Vec<Node>,
    cfg: &ResolvedConfig,
    palette: &KeyboardPalette,
    width_dp: f32,
    h: f32,
) {
    push_bar_bg(layer, cfg, palette, width_dp, h);
    let icons = cfg.candidate_bar_icons.as_ref();
    let is_dark = palette.is_dark;
    // 自定义工具栏图标单色 tint（`toolbar_icon_tint` true 时随候选文字色着色；
    // app overrideIconTint = iconButtonTint = visuals.textColor）
    let tint_on = icons.is_some_and(|i| i.toolbar_icon_tint == Some(true));
    let btn_bg = icon_button_bg(palette);

    // ── 左：logo ──
    let logo_src = icons.and_then(|i| logo_for(i, is_dark));
    // 自定义 logo 槽宽 55dp（宽度上限）；内置占位槽 30dp
    let slot_w = if logo_src.is_some() {
        LOGO_MAX_W
    } else {
        ICON_BUTTON
    };
    let cx = CANDIDATE_BAR_PADDING_X + slot_w / 2.0;
    if let Some(src) = logo_src {
        // 内置占位垫底（缺图回退可见，Q-34；与 `logo_background` 圆底同位同色时幂等）
        push_builtin_logo(layer, cx, h, btn_bg, palette);
        // `logo_background = true` → 30dp 圆形按钮底（app CandidateBarLogo 自定义分支；
        // 与垫底圆同位同色，双画像素幂等——flag 在 IR 中的可见足迹）
        if icons.is_some_and(|i| i.logo_background == Some(true)) {
            layer.push(rr_node(
                centered_rect(cx, h, ICON_BUTTON, ICON_BUTTON),
                [ICON_BUTTON / 2.0; 4],
                Fill::Color(btn_bg),
            ));
        }
        // 自定义 logo：55×22 槽 + Contain——「高 22dp、宽按比例、最长 2.5×高」的
        // 等价实现（Contain 按原图比例缩放居中，任意比例下与 app 的
        // height 22dp × width min(22×aspect, 55) + ContentScale.Fit 同像素；
        // 槽宽固定 55dp 是宽比例未知时的近似，见任务报告）
        layer.push(rr_node(
            Rect {
                x: cx - LOGO_MAX_W / 2.0,
                y: (h - ICON_GLYPH) / 2.0,
                w: LOGO_MAX_W,
                h: ICON_GLYPH,
            },
            [0.0; 4],
            Fill::Image {
                src: src.to_string(),
                fit: ImageFit::Contain,
                tint: None,
            },
        ));
    } else {
        push_builtin_logo(layer, cx, h, btn_bg, palette);
    }

    // ── 右：hide_keyboard（钉右缘）+ 工具栏按钮组 ──
    let hide_x = width_dp - CANDIDATE_BAR_PADDING_X - ICON_BUTTON;
    push_icon_button(layer, hide_x, h, icons, HIDE_KEYBOARD, palette, tint_on);
    // 工具栏区：[logo 右缘 + 4dp 间隙, hide_keyboard 左缘 − 4dp 间隙]；
    // 40dp/槽自左缘排布，整槽截断（app horizontalScroll 前缘视图）
    let area_left = CANDIDATE_BAR_PADDING_X + slot_w + 4.0;
    let area_right = hide_x - 4.0;
    let mut x = area_left;
    for id in TOOLBAR_IDS {
        if x + TOOL_SLOT > area_right {
            break;
        }
        push_icon_button(layer, x + 5.0, h, icons, id, palette, tint_on);
        x += TOOL_SLOT;
    }
}

/// 工具栏图标按钮（`box_x` = 30dp 按钮区左缘）：
/// 内置占位 = 24dp 圆角块 accent 18%；自定义图标（`toolbarIconFor(id, isDark)`）
/// 22dp Contain 叠画在占位之上（缺图 → 占位仍可见，Q-34 回退）。
fn push_icon_button(
    layer: &mut Vec<Node>,
    box_x: f32,
    h: f32,
    icons: Option<&CandidateBarIcons>,
    id: &str,
    palette: &KeyboardPalette,
    tint_on: bool,
) {
    layer.push(rr_node(
        Rect {
            x: box_x + (ICON_BUTTON - PLACEHOLDER) / 2.0,
            y: (h - PLACEHOLDER) / 2.0,
            w: PLACEHOLDER,
            h: PLACEHOLDER,
        },
        [8.0; 4],
        Fill::Color(apply_alpha(palette.accent, 0.18)),
    ));
    if let Some(src) = icons.and_then(|i| toolbar_icon_for(i, id, palette.is_dark)) {
        // tint 色同 app longToColor 归一（0xRRGGBB 补 FF）
        let tint = tint_on.then(|| normalize_hex(palette.candidate_text));
        layer.push(rr_node(
            Rect {
                x: box_x + (ICON_BUTTON - ICON_GLYPH) / 2.0,
                y: (h - ICON_GLYPH) / 2.0,
                w: ICON_GLYPH,
                h: ICON_GLYPH,
            },
            [0.0; 4],
            Fill::Image {
                src: src.to_string(),
                fit: ImageFit::Contain,
                tint,
            },
        ));
    }
}

/// 内置 logo 占位：30dp 圆底（图标按钮底色）+ 22dp X 字形
///（app CandidateBarLogo 回退分支 = 30dp 圆 + 22dp 内置 logo；ximecgen 用 X 品牌字）。
fn push_builtin_logo(
    layer: &mut Vec<Node>,
    cx: f32,
    h: f32,
    btn_bg: u32,
    palette: &KeyboardPalette,
) {
    layer.push(rr_node(
        centered_rect(cx, h, ICON_BUTTON, ICON_BUTTON),
        [ICON_BUTTON / 2.0; 4],
        Fill::Color(btn_bg),
    ));
    layer.push(Node::Text(TextNode {
        text: "X".into(),
        rect: Rect {
            x: cx - ICON_GLYPH / 2.0,
            y: (h - ICON_GLYPH) / 2.0,
            w: ICON_GLYPH,
            h: ICON_GLYPH,
        },
        font_family: None,
        font_size: 15.0,
        bold: true,
        color: palette.candidate_text,
        align: TextAlign::Center,
        vertical: TextVAlign::Center,
        max_lines: 1,
        ellipsize: false,
    }));
}

/// 圆形图标按钮底色（app `CandidateBar.kt` iconButtonContainer）：
/// 深色取键底色（`tintKeyForGlass` 同款，KeyboardLayout.kt:706-711）；
/// 浅色 = lerp(surface 白, primary, 0.15)；alpha 上限 0.5（:107-118）。
fn icon_button_bg(palette: &KeyboardPalette) -> u32 {
    let base = if palette.is_dark {
        // 键底色先 longToColor 归一（0xRRGGBB 补 FF，同 app visuals.keyBgColor）
        glass_tint(
            normalize_hex(palette.key_bg),
            palette.key_alpha,
            palette.board_alpha,
        )
    } else {
        lerp_color(0xFF_FF_FF_FF, palette.accent, 0.15)
    };
    let (a, _, _, _) = argb_channels(base);
    apply_alpha(base, (a as f32 / 255.0).min(0.5))
}

/// `tintKeyForGlass` 同款（KeyboardLayout.kt:706）：cap ≥ 1 原样；
/// 不透明色 → cap；半透明 → alpha × board。
fn glass_tint(color: u32, cap: f32, board: f32) -> u32 {
    if cap >= 1.0 {
        return color;
    }
    let (a, _, _, _) = argb_channels(color);
    let af = a as f32 / 255.0;
    if af >= 0.99 {
        apply_alpha(color, cap)
    } else {
        apply_alpha(color, af * board)
    }
}

/// 逐通道线性插值（Compose `Color.lerp` 同款，含 alpha）。
fn lerp_color(a: u32, b: u32, t: f32) -> u32 {
    let (aa, ar, ag, ab) = argb_channels(a);
    let (ba, br, bg, bb) = argb_channels(b);
    let mix = |x: u8, y: u8| {
        (x as f32 + (y as f32 - x as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    ((mix(aa, ba) as u32) << 24)
        | ((mix(ar, br) as u32) << 16)
        | ((mix(ag, bg) as u32) << 8)
        | mix(ab, bb) as u32
}

/// `CandidateBarIconsConfig.logoFor`（KeysConfigHelper.kt:838-842）：
/// 暗 → logo_dark ?: logo；亮 → 仅 logo（空串已在解析层归 null）。
fn logo_for(icons: &CandidateBarIcons, is_dark: bool) -> Option<&str> {
    if is_dark {
        icons.logo_dark.as_deref().or(icons.logo.as_deref())
    } else {
        icons.logo.as_deref()
    }
}

/// `CandidateBarIconsConfig.toolbarIconFor`（KeysConfigHelper.kt:844-850）：
/// 暗 → dark 映射优先、light 映射回退；亮 → 仅 light 映射（不反向回退）。
fn toolbar_icon_for<'a>(icons: &'a CandidateBarIcons, id: &str, is_dark: bool) -> Option<&'a str> {
    if is_dark {
        if let Some(s) = icons.toolbar_icons_dark.get(id) {
            return Some(s.as_str());
        }
    }
    icons.toolbar_icons.get(id).map(String::as_str)
}

/// 平铺 token 的 alpha 归一（app `longToColor` KeyboardTheme.kt:421-423：
/// 0xRRGGBB 补 FF alpha，0xAARRGGBB 保留）。
fn normalize_hex(c: u32) -> u32 {
    if c <= 0x00FF_FFFF {
        0xFF00_0000 | (c & 0x00FF_FFFF)
    } else {
        c
    }
}

/// 圆角矩形节点（无阴影/rim/blur）。
fn rr_node(rect: Rect, radii: [f32; 4], fill: Fill) -> Node {
    Node::RoundedRect(RoundedRectNode {
        rect,
        radii,
        fill,
        opacity: 1.0,
        shadow: None,
        rim: None,
        blur_radius: None,
    })
}

/// 水平居中、垂直居中于栏高的矩形。
fn centered_rect(cx: f32, h: f32, w: f32, bh: f32) -> Rect {
    Rect {
        x: cx - w / 2.0,
        y: (h - bh) / 2.0,
        w,
        h: bh,
    }
}
