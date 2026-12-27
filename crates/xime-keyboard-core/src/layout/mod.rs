//! 键盘布局引擎：`ResolvedConfig` + `PreviewContext` → `KeyboardScene`
//! （计划 §3.2、`docs/layout-geometry.md`、`docs/theme-color-rules.md`）。
//!
//! 规则依据（唯一来源）：
//! - 几何/行/键宽/内衬/圆角/提示/气泡 → `docs/layout-geometry.md`
//! - 配色/派生/覆盖/玻璃/阴影 → `docs/theme-color-rules.md`
//! - 字号/截断 → `docs/font-policy.md` §3 + layout-geometry §2.4/§4–§9

pub mod geometry;
pub mod palette;

mod candidate;
mod columns;
mod handwriting;
mod rows;
mod stroke;
mod t9;

use crate::ir::{
    Fill, HitRegion, HitSlot, IconId, KeyMeta, KeyboardScene, Node, Rect, RoundedRectNode,
    ShadowParams, TextAlign, TextNode, TextVAlign,
};
use crate::{DarkMode, PreviewContext};
use xime_config_core::gesture::DisplayMode;
use xime_config_core::resolved::{
    ButtonLayout, ResolvedConfig, ResolvedSection, SectionKind, SectionLayout,
};

use palette::{
    apply_alpha, bg_fill, effective_key_bg, effective_key_text, resolve_palette, KeyStyle,
};

pub(crate) use palette::BgFill;
pub use palette::KeyboardPalette;

pub use geometry::{bubble_scale, content_scale, hint_offset, hint_scale, text_len, truncate};

pub const FUNCTION_KEY_IDS: &[&str] = &[
    "shift",
    "delete",
    "enter",
    "space",
    "mode_change",
    "symbol",
    "emoji",
    "earth",
    "voice",
    "comma",
    "cursor_left",
    "cursor_right",
    "tab",
    "caps",
    "shift_left",
    "shift_right",
    "back",
    "back_right",
    "number",
    "open_symbols",
    "space_bar",
    "space_key",
];

/// T9 功能键 id。
pub const T9_FUNCTION_KEY_IDS: &[&str] = &[
    "candidates",
    "symbol",
    "number",
    "space",
    "earth",
    "delete",
    "clear",
    "enter",
];

pub(crate) fn is_function_key(id: &str) -> bool {
    FUNCTION_KEY_IDS.contains(&id)
}

/// 默认 4 行（`DEFAULT_QWERTY_ROWS`，normalizeQwertyRows 补行用）：
/// q-p / a-l / z-m（无功能键）/ 控制行。
fn default_qwerty_rows() -> Vec<Vec<&'static str>> {
    vec![
        vec!["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
        vec!["a", "s", "d", "f", "g", "h", "j", "k", "l"],
        vec!["z", "x", "c", "v", "b", "n", "m"],
        vec!["mode_change", "comma", "space", "earth", "enter"],
    ]
}

/// 构建一次场景。
pub fn build_scene(cfg: &ResolvedConfig, ctx: &PreviewContext) -> KeyboardScene {
    let is_dark = match ctx.dark {
        DarkMode::Dark => true,
        DarkMode::Light => false,
        DarkMode::FollowSystem => cfg.style.dark_mode == 1,
    };
    let is_tablet = matches!(ctx.device, crate::DeviceProfile::Tablet);
    let is_landscape = matches!(ctx.device, crate::DeviceProfile::PhoneLandscape);

    let palette = resolve_palette(cfg, is_dark, ctx.scheme.as_deref());
    // 版本能力门控：不支持的段类型回退 qwerty 段（行布局）
    let (section, kind) = gated_section(cfg, select_section(cfg, ctx));

    let mut scene = KeyboardScene::new(clone_context(ctx));
    scene.target_version = cfg.version.resolved_entry.clone();

    // 背景层：键盘底板（主题背景/兜底色 + 玻璃 alpha）
    build_background(&mut scene.layers.background, cfg, ctx, &palette, is_dark);

    // 候选栏（上下文提供静态示例内容时）
    let candidate_h = if ctx.candidate_bar.is_some() {
        candidate::build(
            &mut scene.layers.candidate_bar,
            cfg,
            ctx,
            &palette,
            ctx.width_dp,
        )
    } else {
        0.0
    };

    // 键盘内容区（docs/layout-geometry.md §键盘高度）：默认高 = 竖屏
    // screenHeightDp×35% / 横屏 portraitHeightDp×25%（用户可调值缺省），
    // 行均分内容高；其余高度归候选区/系统留白，不摊给行。
    let default_kb_h = if is_landscape {
        ctx.height_dp.max(ctx.width_dp) * 25.0 / 100.0
    } else {
        ctx.height_dp * 35.0 / 100.0
    };
    let stage = Rect {
        x: 0.0,
        y: candidate_h,
        w: ctx.width_dp,
        h: (ctx.height_dp - candidate_h).min(default_kb_h).max(0.0),
    };

    let lctx = LayoutCtx {
        cfg,
        ctx,
        palette,
        is_dark,
        is_tablet,
        is_landscape,
        stage,
    };

    match kind {
        SectionKind::Columns => columns::build(&lctx, section, &mut scene),
        SectionKind::T9 => t9::build(&lctx, section, &mut scene),
        SectionKind::Stroke => stroke::build(&lctx, section, &mut scene),
        SectionKind::Handwriting => handwriting::build(&lctx, section, &mut scene),
        SectionKind::Full => rows::build(&lctx, section, &mut scene),
    }

    scene
}

/// 版本能力门控（`docs/version-model.md`；空快照不门控）：
/// section type → 所需 feature。不支持时**回退 qwerty 段**（Xime 未知段
/// 类型回退默认行行为；t9/stroke/handwriting 布局是三列 Panel，行布局
/// 吃不下，必须换段而不是只换 kind）。
fn section_gate(kind: &SectionKind) -> Option<&'static str> {
    match kind {
        SectionKind::T9 => Some("t9.config"),
        SectionKind::Stroke => Some("stroke.config"),
        SectionKind::Handwriting => Some("handwriting.config"),
        _ => None,
    }
}

/// 门控消费：不支持 → 回退 qwerty 段（缺段则原样构建）。
fn gated_section<'cfg, 'a>(
    cfg: &'cfg ResolvedConfig,
    section: &'a ResolvedSection,
) -> (&'a ResolvedSection, SectionKind)
where
    'cfg: 'a,
{
    if let Some(feature) = section_gate(&section.kind) {
        if !cfg.supports(feature) && section.id != "qwerty" {
            if let Some(qwerty) = cfg
                .keyboard
                .sections
                .iter()
                .find(|s| s.id == "qwerty" && matches!(s.layout, SectionLayout::Rows { .. }))
            {
                return (qwerty, SectionKind::Full);
            }
        }
    }
    (section, section.kind)
}

/// 各 builder 共享上下文。
#[allow(dead_code)]
pub(crate) struct LayoutCtx<'a> {
    pub cfg: &'a ResolvedConfig,
    pub ctx: &'a PreviewContext,
    pub palette: KeyboardPalette,
    pub is_dark: bool,
    pub is_tablet: bool,
    pub is_landscape: bool,
    /// 键盘内容区（候选栏以下）。
    pub stage: Rect,
}

impl LayoutCtx<'_> {
    /// 按键级外观（含 token/自动对比解析）。
    pub fn key_style(&self, section: &ResolvedSection, id: &str) -> KeyStyle {
        self.key_style_binding(section.keys.get(id))
    }

    /// 按键级外观（直接给绑定；side_symbols 面板等场景）。
    pub fn key_style_binding(&self, b: Option<&xime_config_core::gesture::KeyBinding>) -> KeyStyle {
        self.palette.key_style(
            b.and_then(|b| b.background.as_ref()),
            b.and_then(|b| b.background_dark.as_ref()),
            b.and_then(|b| b.text_color.as_ref()),
            b.and_then(|b| b.text_color_dark.as_ref()),
            b.and_then(|b| b.corner_radius),
        )
    }

    /// 键帽内衬 (x, y)（`spacingFor` + 平板规则）。
    ///
    /// - QWERTY：平板固定 4/6（怪癖：忽略配置）；手机横屏 y 专属 ?: 2.5；
    ///   其余 spacingFor("qwerty") ?: (2, 4.25)。
    /// - 面板（number/symbol）：默认 (2,4)；平板回退 4/6。
    /// - T9/笔画：默认 (2,2)；平板回退 4/6。
    ///
    /// 配置覆盖 `keyboard.key.<名>[_tablet]`（tablet 整体替换）。
    pub fn spacing_for(&self, name: &str) -> (f32, f32) {
        let o = &self.cfg.keyboard.key.overrides;
        let qwerty = name == "qwerty";
        if self.is_tablet {
            if qwerty {
                return (4.0, 6.0);
            }
            // <名>_tablet 整体替换基础名；再回退 4/6
            let tablet_name = format!("{name}_tablet");
            if let Some(t) = o.get(&tablet_name) {
                return (
                    t.spacing_x.unwrap_or(4.0) as f32,
                    t.spacing_y.unwrap_or(6.0) as f32,
                );
            }
            return (4.0, 6.0);
        }
        let (dx, dy) = match name {
            "qwerty" => (2.0, 4.25),
            "t9" | "stroke" => (2.0, 2.0),
            "number" | "symbol" => (2.0, 4.0),
            _ => (2.0, 4.25),
        };
        let mut x = dx;
        let mut y = dy;
        if let Some(c) = o.get(name) {
            if let Some(v) = c.spacing_x {
                x = v as f32;
            }
            if let Some(v) = c.spacing_y {
                y = v as f32;
            }
        }
        // 手机横屏 QWERTY 专属纵向默认 2.5（无覆盖时）
        if qwerty && self.is_landscape && !o.contains_key("qwerty") {
            y = 2.5;
        }
        (x, y)
    }

    /// 键圆角（`keyCornerRadiusFor`）：显式每键盘覆盖 > 平板 max(global,14) >
    /// 全局（默认 8）；按键级覆盖在此之上由调用方处理。
    pub fn corner_radius_for(&self, name: &str) -> f32 {
        let global = self.cfg.keyboard.key.corner_radius as f32;
        if let Some(c) = self.cfg.keyboard.key.overrides.get(name) {
            if let Some(r) = c.corner_radius {
                return r as f32;
            }
        }
        if self.is_tablet {
            return global.max(geometry::TABLET_KEY_CORNER_RADIUS);
        }
        global
    }

    /// 按键级圆角（>=0 优先；T9/笔画忽略）。
    pub fn key_corner(&self, name: &str, style: &KeyStyle, ignore_key_level: bool) -> f32 {
        if !ignore_key_level {
            if let Some(r) = style.corner_radius {
                return r;
            }
        }
        self.corner_radius_for(name)
    }

    /// 阴影参数（玻璃态禁用）。
    pub fn shadow(&self, key_corner: f32) -> Option<ShadowParams> {
        let s = &self.cfg.keyboard.shadow;
        if !s.enabled || self.palette.glass {
            return None;
        }
        let mut shape_radius = s.shape_radius as f32;
        if self.is_tablet {
            shape_radius = shape_radius.max(geometry::TABLET_KEY_CORNER_RADIUS);
        }
        shape_radius = shape_radius.max(key_corner);
        Some(ShadowParams {
            elevation: s.elevation as f32,
            shape_radius,
            color: 0, // 由调用方按 crisp 规则填
            alpha: 1.0,
        })
    }

    /// 键帽最终底色（含按键级覆盖与玻璃 alpha 封顶；alpha 写进 ARGB）。
    pub fn keycap_bg(&self, style: &KeyStyle, special: bool) -> u32 {
        let bg = effective_key_bg(&self.palette, style, special);
        apply_alpha(bg, self.palette.glass_key_alpha(bg))
    }

    /// 键帽文字色。
    pub fn keycap_text(&self, style: &KeyStyle, special: bool) -> u32 {
        effective_key_text(&self.palette, style, special)
    }

    /// 键帽背景图来源（Q-37）：scheme `key_background`(image) 优先于全局
    /// `background_image(_dark)`；功能键用 `background_image_special(_dark)`
    /// ?: 普通源（Xime FunctionKeyCell / T9 KeyCell 接线；`_dark` 未配回退浅色）。
    pub fn keycap_bg_image(&self, section_id: &str, key_id: &str) -> Option<String> {
        let pick = |primary: &Option<String>, dark: &Option<String>| {
            if self.is_dark {
                dark.as_ref().or(primary.as_ref())
            } else {
                primary.as_ref()
            }
            .cloned()
        };
        let scheme_src = self
            .cfg
            .color_schemes
            .get(&self.palette.scheme_id)
            .and_then(|s| s.key_background.as_deref())
            .filter(|bg| bg.kind == "image")
            .and_then(|bg| pick(&bg.src, &bg.src_dark));
        let kg = &self.cfg.keyboard.key;
        let regular = scheme_src.or_else(|| pick(&kg.background_image, &kg.background_image_dark));
        let special = pick(
            &kg.background_image_special,
            &kg.background_image_special_dark,
        );
        let is_function = FUNCTION_KEY_IDS.contains(&key_id)
            || (section_id == "t9"
                && T9_FUNCTION_KEY_IDS.contains(&key_id)
                && key_id != "candidates");
        if is_function {
            special.or(regular)
        } else {
            regular
        }
    }
}

/// section 选择：平板 `*_tablet` 整段替换；ascii 模式 qwerty → qwerty_en。
fn select_section<'a>(cfg: &'a ResolvedConfig, ctx: &PreviewContext) -> &'a ResolvedSection {
    let sections = &cfg.keyboard.sections;
    let find = |id: &str| sections.iter().find(|s| s.id == id);
    let is_tablet = matches!(ctx.device, crate::DeviceProfile::Tablet);

    let mut id = ctx.section.clone();
    if is_tablet {
        let tablet = format!("{id}_tablet");
        if find(&tablet).is_some() {
            id = tablet;
        }
    }
    if ctx.is_ascii && id == "qwerty" && find("qwerty_en").is_some() {
        id = "qwerty_en".into();
    }
    find(&id).or_else(|| find("qwerty")).unwrap_or(&sections[0])
}

fn clone_context(ctx: &PreviewContext) -> PreviewContext {
    ctx.clone()
}

/// 模拟 backdrop 图元（全屏渐变 + 装饰色块；仅预览用）。
fn backdrop_nodes(ctx: &PreviewContext, rect: &Rect) -> Option<Vec<Node>> {
    use crate::context::PreviewBackdrop;
    type Blob = (f32, f32, f32, f32, u32);
    let (stops, blobs): (Vec<(f32, u32)>, &[Blob]) = match ctx.backdrop {
        PreviewBackdrop::None => return None,
        PreviewBackdrop::Warm => (
            vec![(0.0, 0xFF_FF9A8B), (0.5, 0xFF_FF6A88), (1.0, 0xFF_FF99AC)],
            &[
                (0.18, 0.20, 0.42, 0.42, 0x55_FFFFFF),
                (0.62, 0.55, 0.50, 0.50, 0x33_FFE0B2),
            ],
        ),
        PreviewBackdrop::Cool => (
            vec![(0.0, 0xFF_36D1DC), (0.5, 0xFF_5B86E5), (1.0, 0xFF_7F7FD5)],
            &[
                (0.20, 0.16, 0.46, 0.46, 0x44_FFFFFF),
                (0.60, 0.58, 0.44, 0.44, 0x33_B3E5FC),
            ],
        ),
        PreviewBackdrop::Night => (
            vec![(0.0, 0xFF_141E30), (0.5, 0xFF_243B55), (1.0, 0xFF_2C5364)],
            &[
                (0.24, 0.22, 0.36, 0.36, 0x55_8E54E9),
                (0.65, 0.60, 0.34, 0.34, 0x33_00C6FF),
            ],
        ),
    };
    let mut nodes = vec![Node::RoundedRect(RoundedRectNode {
        rect: *rect,
        radii: [0.0; 4],
        fill: Fill::Gradient {
            stops: stops
                .into_iter()
                .map(|(position, color)| crate::ir::GradientStop { position, color })
                .collect(),
            angle: 90.0,
        },
        opacity: 1.0,
        shadow: None,
        rim: None,
        blur_radius: None,
    })];
    for &(rx, ry, rw, _, color) in blobs {
        nodes.push(Node::RoundedRect(RoundedRectNode {
            rect: Rect {
                x: rect.x + rect.w * rx,
                y: rect.y + rect.h * ry,
                w: rect.w * rw,
                h: rect.w * rw,
            },
            radii: [rect.w * rw / 2.0; 4],
            fill: Fill::Color(color),
            opacity: 1.0,
            shadow: None,
            rim: None,
            blur_radius: None,
        }));
    }
    Some(nodes)
}

/// 背景层：主题 keyboard_background（solid/gradient/image）> 纯色 > 兜底色；
/// 整层 alpha = board_alpha；顶部圆角 = keyboard.background.corner_radius。
fn build_background(
    layer: &mut Vec<Node>,
    cfg: &ResolvedConfig,
    ctx: &PreviewContext,
    palette: &KeyboardPalette,
    is_dark: bool,
) {
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        w: ctx.width_dp,
        h: ctx.height_dp,
    };
    let corner = cfg.keyboard.background.corner_radius.clamp(0.0, 96.0) as f32;
    let radii = [corner, corner, 0.0, 0.0];
    let alpha = palette.board_alpha;
    let blur = cfg.keyboard.background.blur_radius.clamp(0.0, 150.0) as f32;
    let blur_radius = (blur >= 1.0).then_some(blur);

    let scheme = cfg.color_schemes.get(&palette.scheme_id);
    let bg = scheme.and_then(|s| s.keyboard_background.as_deref());

    let mut nodes = Vec::new();
    // 玻璃态模拟 backdrop（位于键盘底板之下；底板半透明时透出，预览近似）
    if let Some(backdrop) = backdrop_nodes(ctx, &rect) {
        layer.extend(backdrop);
    }
    match bg.and_then(|b| bg_fill(b, is_dark)) {
        Some(BgFill::Image {
            src,
            fit,
            overlay_alpha,
        }) => {
            // 兜底底色（缺图/加载失败时可见）
            let fallback = palette.keyboard_bg.unwrap_or(palette.fallback_bg);
            nodes.push(Node::RoundedRect(RoundedRectNode {
                rect,
                radii,
                fill: Fill::Color(apply_alpha(fallback, 1.0)),
                opacity: 1.0,
                shadow: None,
                rim: None,
                blur_radius: None,
            }));
            // 图片（整层 alpha + 顶部圆角 + blur_radius）
            nodes.push(Node::RoundedRect(RoundedRectNode {
                rect,
                radii,
                fill: Fill::Image {
                    src,
                    fit,
                    tint: None,
                },
                opacity: alpha,
                shadow: None,
                rim: None,
                blur_radius,
            }));
            // 图片上叠半透明黑色遮罩
            if overlay_alpha > 0.0 {
                let a = (overlay_alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
                nodes.push(Node::RoundedRect(RoundedRectNode {
                    rect,
                    radii,
                    fill: Fill::Color(a << 24),
                    opacity: 1.0,
                    shadow: None,
                    rim: None,
                    blur_radius: None,
                }));
            }
        }
        Some(bf) => {
            let fill = bf.into_fill();
            // 渐变/纯色标 alpha × board_alpha
            let fill = match fill {
                Fill::Color(c) => Fill::Color(apply_alpha(c, alpha)),
                Fill::Gradient { stops, angle } => Fill::Gradient {
                    stops: stops
                        .into_iter()
                        .map(|s| crate::ir::GradientStop {
                            position: s.position,
                            color: apply_alpha(s.color, alpha),
                        })
                        .collect(),
                    angle,
                },
                other => other,
            };
            nodes.push(Node::RoundedRect(RoundedRectNode {
                rect,
                radii,
                fill,
                opacity: 1.0,
                shadow: None,
                rim: None,
                blur_radius,
            }));
        }
        None => {
            // 纯色/兜底
            let color = palette.keyboard_bg.unwrap_or(palette.fallback_bg);
            nodes.push(Node::RoundedRect(RoundedRectNode {
                rect,
                radii,
                fill: Fill::Color(apply_alpha(color, alpha)),
                opacity: 1.0,
                shadow: None,
                rim: None,
                blur_radius,
            }));
        }
    }
    layer.extend(nodes);
}

// ── 共享键单元发射 ──

/// 一个键格的完整信息。
#[allow(dead_code)]
pub(crate) struct KeyCell {
    pub id: String,
    /// 完整格子（触摸区）。
    pub rect: Rect,
    /// 键面（内缩内衬后）。
    pub cap: Rect,
    /// 每角圆角。
    pub radii: [f32; 4],
    /// 键帽底色（含玻璃 alpha）。
    pub bg: u32,
    /// 文字/图标色。
    pub text_color: u32,
    /// 特殊键。
    pub special: bool,
    /// 阴影（crisp 色已解析）。
    pub shadow: Option<ShadowParams>,
    /// 高光边。
    pub rim: Option<f32>,
}

impl KeyCell {
    /// 格子 → 键面（内缩 spacing）。
    pub fn inset(rect: Rect, sx: f32, sy: f32) -> Rect {
        Rect {
            x: rect.x + sx,
            y: rect.y + sy,
            w: (rect.w - 2.0 * sx).max(0.0),
            h: (rect.h - 2.0 * sy).max(0.0),
        }
    }
}

/// 发射键单元：Group[键帽(含阴影/rim) + 内容节点] + KeyMeta。
pub(crate) fn emit_key(
    lctx: &LayoutCtx,
    section_id: &str,
    layer: &mut Vec<Node>,
    metas: &mut Vec<KeyMeta>,
    cell: KeyCell,
    mut content: Vec<Node>,
) {
    // 阴影 crisp 色（按键帽源色）
    let shadow = cell.shadow.map(|mut s| {
        s.color = lctx.palette.shadow_color(cell.bg);
        s
    });
    let rim = cell.rim.filter(|r| *r > 0.0);
    // 键帽背景图（Q-37）：有图走 Keycap 节点（轮廓阴影 + 填充区底 + 九宫格），
    // 无图沿纯色 RoundedRect
    let cap = match lctx.keycap_bg_image(section_id, &cell.id) {
        Some(image) => Node::Keycap(crate::ir::KeycapNode {
            rect: cell.cap,
            radii: cell.radii,
            base: cell.bg,
            image,
            shadow,
            rim,
        }),
        None => Node::RoundedRect(RoundedRectNode {
            rect: cell.cap,
            radii: cell.radii,
            fill: Fill::Color(cell.bg),
            opacity: 1.0,
            shadow,
            rim,
            blur_radius: None,
        }),
    };
    let mut children = vec![cap];
    children.append(&mut content);
    layer.push(Node::Group(crate::ir::GroupNode {
        children,
        transform: None,
    }));

    metas.push(KeyMeta {
        key_id: cell.id.to_string(),
        section: section_id.to_string(),
        hit_rect: cell.rect,
        gesture_regions: Vec::new(), // 由 attach_gestures 回填
        config_pointer: Some(format!("/keyboard/{section_id}/keys/{}", cell.id)),
    });
}

/// 回填手势分区（有配置的槽位 → 命中矩形分区）。
pub(crate) fn attach_gestures(scene: &mut KeyboardScene, section: &ResolvedSection) {
    for meta in &mut scene.keys {
        let Some(b) = section.keys.get(&meta.key_id) else {
            continue;
        };
        let mut regions = Vec::new();
        for (slot, action) in [
            (HitSlot::Tap, b.tap.as_ref()),
            (HitSlot::DoubleTap, b.double_tap.as_ref()),
            (HitSlot::LongPress, None),
            (HitSlot::SwipeUp, b.swipe_up.as_ref()),
            (HitSlot::SwipeDown, b.swipe_down.as_ref()),
            (HitSlot::SwipeLeft, b.swipe_left.as_ref()),
            (HitSlot::SwipeRight, b.swipe_right.as_ref()),
        ] {
            let present = match slot {
                HitSlot::LongPress => b.long_press.is_some(),
                _ => action.is_some(),
            };
            if present {
                regions.push(HitRegion {
                    slot,
                    rect: meta.hit_rect,
                });
            }
        }
        meta.gesture_regions = regions;
    }
}

// ── 文本助手 ──

/// 文本节点（居中/对齐 + 纵向锚点 + 截断由调用方处理）。
pub(crate) fn text_node(
    text: &str,
    rect: Rect,
    size: f32,
    color: u32,
    family: Option<&str>,
    bold: bool,
    align: TextAlign,
) -> Node {
    Node::Text(TextNode {
        text: text.to_string(),
        rect,
        font_family: family.map(str::to_string),
        font_size: size,
        bold,
        color: apply_alpha(color, 1.0),
        align,
        vertical: TextVAlign::Center,
        max_lines: 1,
        ellipsize: true,
    })
}

/// 估算文本宽度（dp；CJK/全角 ≈ 1em、ASCII ≈ 0.55em）。
/// core 侧布局用（候选条目/气泡宽度）；渲染器精确 shaping 后仅影响盒子。
pub(crate) fn estimate_text_width(text: &str, size: f32) -> f32 {
    text.chars()
        .map(|c| if c.is_ascii() { 0.55 } else { 1.0 })
        .sum::<f32>()
        * size
}

/// 图标名 → 语义图标（`@` 前缀/icon 字段；未识别回退 None）。
pub(crate) fn icon_for(name: &str) -> Option<IconId> {
    Some(match name.trim().to_ascii_lowercase().as_str() {
        "language" | "earth" => IconId::Earth,
        "mic" | "voice" => IconId::Voice,
        "delete" | "backspace" => IconId::Delete,
        "shift" => IconId::Shift,
        "shift_caps" | "caps" => IconId::ShiftCaps,
        "tab" => IconId::Tab,
        "enter" | "newline" | "return" => IconId::Enter,
        "space" => IconId::Space,
        "symbol" | "symbols" => IconId::Symbol,
        "emoji" | "smiley" => IconId::Emoji,
        "cursor_left" | "left" => IconId::CursorLeft,
        "cursor_right" | "right" => IconId::CursorRight,
        "back" => IconId::Back,
        "open_symbols" => IconId::OpenSymbols,
        _ => return None,
    })
}

/// 键主文案来源：tap 动作显式 `label`（display 非 bubble 时画键面）。
/// value 是动作/命令名不上键面（无 label → 调用方回退功能键默认或 id）。
pub(crate) fn main_label(action: Option<&xime_config_core::gesture::KeyAction>) -> Option<String> {
    let a = action?;
    if a.display == DisplayMode::Bubble {
        return None;
    }
    let t = a.hint_text();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

/// 键面图标（tap.icon / `@label` 前缀）。
pub(crate) fn main_icon(action: Option<&xime_config_core::gesture::KeyAction>) -> Option<IconId> {
    let a = action?;
    if a.display == DisplayMode::Bubble {
        return None;
    }
    if !a.icon.is_empty() {
        return icon_for(&a.icon);
    }
    a.label
        .strip_prefix('@')
        .and_then(icon_for)
        .or_else(|| a.value.strip_prefix('@').and_then(icon_for))
}

/// 字体角色 → 族名（key/candidate；配置路径存在时渲染器按路径加载）。
pub(crate) struct FontRoles<'a> {
    pub key: Option<&'a str>,
    pub label: Option<&'a str>,
    pub candidate: Option<&'a str>,
}

impl<'a> FontRoles<'a> {
    pub fn from_config(cfg: &'a ResolvedConfig, ctx: &PreviewContext) -> FontRoles<'a> {
        let f = &cfg.keyboard.fonts;
        let pick = |path: &'a str| -> Option<&'a str> {
            if path.trim().is_empty() {
                None
            } else {
                Some(path)
            }
        };
        // 工程字体表覆盖（族名 → 路径；此处以路径为准；路径形值在渲染层
        // 按文件名干反查载入族名——`FontStore::family_for`）
        let _ = ctx.fonts.len();
        FontRoles {
            key: pick(&f.key_font),
            label: pick(&f.key_label_font),
            candidate: pick(&f.candidate_font),
        }
    }
}

/// 行/列切分助手：按权重分配区间。
pub(crate) fn distribute(total: f32, weights: &[f32]) -> Vec<(f32, f32)> {
    let sum: f32 = weights.iter().sum();
    if sum <= 0.0 {
        return weights.iter().map(|_| (0.0, total)).collect();
    }
    let mut out = Vec::with_capacity(weights.len());
    let mut acc = 0.0;
    for w in weights {
        let span = total * w / sum;
        out.push((acc, span));
        acc += span;
    }
    out
}

/// button_layout 解析（全键盘段）。
pub(crate) fn button_layout(section: &ResolvedSection) -> ButtonLayout {
    section.button_layout.unwrap_or(ButtonLayout::Standard)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn function_key_widths() {
        assert_eq!(geometry::function_key_default_width("shift"), 1.4);
        assert_eq!(geometry::function_key_default_width("space"), 3.0);
        assert_eq!(geometry::function_key_default_width("earth"), 0.8);
        assert_eq!(geometry::function_key_default_width("custom"), 1.0);
    }

    #[test]
    fn scale_rules() {
        assert_eq!(content_scale(56.0), 1.0);
        assert_eq!(content_scale(28.0), 1.0); // clamp 下限
        assert!((content_scale(84.0) - 1.5).abs() < 1e-6);
        assert!((hint_scale(1.5) - 1.7).abs() < 1e-6);
        assert_eq!(hint_offset(1.0), 14.0);
        assert!(hint_offset(1.5) <= 24.0);
    }

    #[test]
    fn apply_alpha_and_opaque() {
        assert_eq!(apply_alpha(0xAABBCC, 0.5), 0x80AA_BBCC);
        assert_eq!(apply_alpha(0xFFAABBCC, 1.0), 0xFFAA_BBCC);
        assert_eq!(palette::opaque(0xAABBCC), 0xFFAA_BBCC);
        assert_eq!(palette::opaque(0x60AA_BBCC), 0xFFAA_BBCC); // 强制不透明
    }

    #[test]
    fn estimate_width() {
        let w = estimate_text_width("ab中", 10.0);
        assert!((w - 21.0).abs() < 0.01); // 0.55*2 + 1.0 = 2.1em
    }

    #[test]
    fn icon_mapping() {
        assert_eq!(icon_for("@language"), None); // 前缀由调用方剥
        assert_eq!(icon_for("language"), Some(IconId::Earth));
        assert_eq!(icon_for("unknown"), None);
    }
}
