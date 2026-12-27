//! 候选栏 B6/B9 场景层测试（栏底色三型 + logo/工具栏图标）。
//!
//! 语料：`fixtures/xime-layouts/`（sougou/wetype/fcitx5/gboard/piano/jelly/frizon，
//! 经 `xime_layouts::builtin_library()` 内嵌）+ 手写 custom yaml（优先级/映射/
//! tint/截断用例）。断言全在场景 IR 节点层：栏底色节点（full-bleed 填充）、
//! logo src 与几何、toolbar id 映射、tint 标志、缺图回退对（占位 + 图片节点）。
//! 渲染层（fill_image tint / 缺图像素回退）见
//! `xime-keyboard-render/tests/candidate_bar_test.rs`。

use serde_json::Value;
use xime_config_core::{bases, parser, resolved};
use xime_keyboard_core::layout::build_scene;
use xime_keyboard_core::{
    CandidateBar, DarkMode, Fill, ImageFit, KeyboardScene, Node, PreviewContext, Rect,
    RoundedRectNode,
};
use xime_layouts::builtin_library;
use xime_versions::Catalog;

/// 目标 Xime 版本（与 corpus_test / scene_build_test 同档）。
const TARGET: &str = "3.7.2";
const BAR_H: f32 = 44.0;
const W: f32 = 360.0;

// ── 解析/场景 harness ──

fn resolve_value(custom: &Value) -> resolved::ResolvedConfig {
    let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).expect("基座解析");
    resolved::resolve(
        &base,
        custom,
        &Catalog::builtin(),
        &resolved::ResolveOptions {
            target_version: Some(TARGET.into()),
            is_tablet: false,
        },
    )
}

fn resolve(yaml: &str) -> resolved::ResolvedConfig {
    resolve_value(&parser::yaml_to_value(yaml).expect("custom 解析"))
}

fn template(id: &str) -> resolved::ResolvedConfig {
    let lib = builtin_library();
    let t = lib
        .get(id)
        .unwrap_or_else(|| panic!("模板 {id} 不在内置库"));
    let v = lib
        .config_value(t)
        .unwrap_or_else(|| panic!("{id} custom 解析失败"));
    resolve_value(&v)
}

fn scene(
    cfg: &resolved::ResolvedConfig,
    idle: bool,
    dark: DarkMode,
    scheme: Option<&str>,
    width: f32,
) -> KeyboardScene {
    let ctx = PreviewContext {
        dark,
        scheme: scheme.map(str::to_string),
        candidate_bar: Some(CandidateBar {
            items: if idle {
                vec![]
            } else {
                vec!["啊".into(), "阿姨".into()]
            },
            selected: if idle { None } else { Some(0) },
        }),
        width_dp: width,
        ..Default::default()
    };
    build_scene(cfg, &ctx)
}

// ── 节点收集助手 ──

fn bar_rrs(scene: &KeyboardScene) -> Vec<&RoundedRectNode> {
    scene
        .layers
        .candidate_bar
        .iter()
        .filter_map(|n| match n {
            Node::RoundedRect(rr) => Some(rr),
            _ => None,
        })
        .collect()
}

/// full-bleed 栏底节点（x=0, y=0, w=栏宽, h=44）。
fn bar_full_width(scene: &KeyboardScene, width: f32) -> Vec<&RoundedRectNode> {
    bar_rrs(scene)
        .into_iter()
        .filter(|rr| {
            rr.rect.x == 0.0 && rr.rect.y == 0.0 && rr.rect.w == width && rr.rect.h == BAR_H
        })
        .collect()
}

/// 栏底 full-bleed 纯色节点色值。
fn bar_bg_solids(scene: &KeyboardScene, width: f32) -> Vec<u32> {
    bar_full_width(scene, width)
        .iter()
        .filter_map(|rr| match rr.fill {
            Fill::Color(c) => Some(c),
            _ => None,
        })
        .collect()
}

/// 栏内 `Fill::Image` 节点：(rect, src, fit, tint)，按节点序。
fn bar_images(scene: &KeyboardScene) -> Vec<(Rect, &str, ImageFit, Option<u32>)> {
    bar_rrs(scene)
        .into_iter()
        .filter_map(|rr| match &rr.fill {
            Fill::Image { src, fit, tint } => Some((rr.rect, src.as_str(), *fit, *tint)),
            _ => None,
        })
        .collect()
}

/// 30dp 圆形按钮底（内置 logo 占位 / `logo_background` 圆底）。
fn logo_circles(scene: &KeyboardScene) -> Vec<&RoundedRectNode> {
    bar_rrs(scene)
        .into_iter()
        .filter(|rr| rr.rect.w == 30.0 && rr.radii == [15.0; 4])
        .collect()
}

/// 24dp 占位方块（accent 18% 圆角块）。
fn placeholder_squares(scene: &KeyboardScene) -> Vec<&RoundedRectNode> {
    bar_rrs(scene)
        .into_iter()
        .filter(|rr| rr.rect.w == 24.0 && matches!(rr.fill, Fill::Color(_)))
        .collect()
}

/// 手写最小方案（仅 primary_color）。
const SCHEME_T: &str = r#"
color_schemes:
  t:
    primary_color: 0x8F73E2
"#;

// ── B6 栏底色三型 ──

#[test]
fn bar_bg_solid_object_templates() {
    // sougou/wetype/fcitx5：candidate_bar_background 对象（两字段齐写 / 仅对象）
    for (id, scheme, light_c, dark_c) in [
        ("sougou", "sogou", 0xFFF2_F3F7u32, 0xFF1C_1C1Eu32),
        ("wetype", "wechat", 0xFFE4_E5E9, 0xFF1F_1F1F),
        ("fcitx5", "fcitx5_pixel", 0xFFEE_EEEE, 0xFF37_3737),
    ] {
        let cfg = template(id);
        let l = scene(&cfg, false, DarkMode::Light, Some(scheme), W);
        assert!(
            bar_bg_solids(&l, W).contains(&light_c),
            "{id} light: {:?}",
            bar_bg_solids(&l, W)
        );
        let d = scene(&cfg, false, DarkMode::Dark, Some(scheme), W);
        assert!(
            bar_bg_solids(&d, W).contains(&dark_c),
            "{id} dark: {:?}",
            bar_bg_solids(&d, W)
        );
    }
}

#[test]
fn bar_bg_token_only_templates() {
    // gboard：仅平铺 token（亮 0xF0F4F9；无 _dark 且无全局 → 暗透明）
    let cfg = template("gboard");
    let l = scene(&cfg, false, DarkMode::Light, Some("gboard"), W);
    assert!(
        bar_bg_solids(&l, W).contains(&0xFFF0_F4F9),
        "gboard light: {:?}",
        bar_bg_solids(&l, W)
    );
    let d = scene(&cfg, false, DarkMode::Dark, Some("gboard"), W);
    assert!(
        bar_bg_solids(&d, W).is_empty(),
        "gboard dark 无 _dark → 透明: {:?}",
        bar_bg_solids(&d, W)
    );
    // piano：token 亮暗齐写（0xAARRGGBB 保留）
    let cfg = template("piano");
    let l = scene(&cfg, false, DarkMode::Light, Some("lavender_purple"), W);
    assert!(bar_bg_solids(&l, W).contains(&0xFFF0_E4D2));
    let d = scene(&cfg, false, DarkMode::Dark, Some("lavender_purple"), W);
    assert!(bar_bg_solids(&d, W).contains(&0xFF30_2218));
}

#[test]
fn bar_bg_object_overrides_token() {
    // 对象优先于平铺 token（两字段同写 → 对象 solid 胜出）；
    // token 路径 0xRRGGBB 补 FF（longToColor 同款）
    let cfg = resolve(
        r#"
color_schemes:
  t:
    primary_color: 0x8F73E2
    candidate_bar_bg_color: 0x112233
    candidate_bar_bg_color_dark: 0x445566
    candidate_bar_background:
      type: solid
      color: 0xAAAAAA
      color_dark: 0xBBBBBB
"#,
    );
    let l = scene(&cfg, false, DarkMode::Light, Some("t"), W);
    assert!(
        bar_bg_solids(&l, W).contains(&0xFFAA_AAAA),
        "light 对象胜: {:?}",
        bar_bg_solids(&l, W)
    );
    let d = scene(&cfg, false, DarkMode::Dark, Some("t"), W);
    assert!(
        bar_bg_solids(&d, W).contains(&0xFF_BB_BB_BB),
        "dark: {:?}",
        bar_bg_solids(&d, W)
    );
    // 仅 token + 0xAARRGGBB → alpha 保留（不透明化）
    let cfg = resolve(
        r#"
color_schemes:
  t:
    primary_color: 0x8F73E2
    candidate_bar_bg_color: 0x4DFFFFFF
"#,
    );
    let l = scene(&cfg, false, DarkMode::Light, Some("t"), W);
    assert!(bar_bg_solids(&l, W).contains(&0x4DFF_FFFF));
}

#[test]
fn bar_bg_image_three_nodes() {
    // image 型：兜底色（token）+ 图片 + overlay 遮罩，按序三节点
    let cfg = resolve(
        r#"
color_schemes:
  t:
    primary_color: 0x8F73E2
    candidate_bar_bg_color: 0x123456
    candidate_bar_background:
      type: image
      src: themes/t/bg.png
      fit: contain
      overlay_alpha: 0.3
"#,
    );
    let s = scene(&cfg, false, DarkMode::Light, Some("t"), W);
    let full = bar_full_width(&s, W);
    assert_eq!(full.len(), 3, "兜底 + 图片 + overlay: {:?}", full.len());
    // 1：兜底色（token 归一 FF）
    assert!(matches!(full[0].fill, Fill::Color(0xFF12_3456)));
    // 2：图片（src/fit/tint）
    match &full[1].fill {
        Fill::Image { src, fit, tint } => {
            assert_eq!(src, "themes/t/bg.png");
            assert_eq!(*fit, ImageFit::Contain);
            assert_eq!(*tint, None);
        }
        other => panic!("期望图片节点: {other:?}"),
    }
    // 3：overlay 遮罩（0.3 × 255 = 77 = 0x4D 黑）
    assert!(matches!(full[2].fill, Fill::Color(0x4D00_0000)));
}

#[test]
fn bar_bg_gradient() {
    let cfg = resolve(
        r#"
color_schemes:
  t:
    primary_color: 0x8F73E2
    candidate_bar_background:
      type: gradient
      colors: [0xFF0000, 0x00FF00, 0x0000FF]
      angle: 45
"#,
    );
    let s = scene(&cfg, false, DarkMode::Light, Some("t"), W);
    let grad = bar_rrs(&s).into_iter().find_map(|rr| match &rr.fill {
        Fill::Gradient { stops, angle } => Some((stops.clone(), *angle)),
        _ => None,
    });
    let (stops, angle) = grad.expect("gradient 节点");
    assert_eq!(angle, 45.0);
    assert_eq!(stops.len(), 3);
    assert_eq!(stops[0].position, 0.0);
    assert_eq!(stops[2].position, 1.0);
    // 不透明化（opaque）
    assert_eq!(stops[0].color, 0xFFFF_0000);
    assert_eq!(stops[1].color, 0xFF00_FF00);
    assert_eq!(stops[2].color, 0xFF00_00FF);
}

#[test]
fn bar_bg_idle_and_candidates() {
    // 候选态与空闲态都走 push_bar_bg
    let cfg = template("sougou");
    let idle = scene(&cfg, true, DarkMode::Light, Some("sogou"), W);
    assert!(bar_bg_solids(&idle, W).contains(&0xFFF2_F3F7));
    let cand = scene(&cfg, false, DarkMode::Light, Some("sogou"), W);
    assert!(bar_bg_solids(&cand, W).contains(&0xFFF2_F3F7));
}

// ── B9 logo ──

#[test]
fn logo_dark_fallback() {
    // jelly：logo + logo_dark → 亮用 logo / 暗用 logo_dark（logoFor）
    let cfg = template("jelly");
    let l = scene(&cfg, true, DarkMode::Light, Some("jelly"), W);
    assert_eq!(bar_images(&l)[0].1, "themes/jelly/logo.svg", "亮 logo");
    let d = scene(&cfg, true, DarkMode::Dark, Some("jelly"), W);
    assert_eq!(bar_images(&d)[0].1, "themes/jelly/logo_dark.svg", "暗 logo");
    // 仅 logo + 暗 → 回退 logo
    let cfg = resolve(&format!(
        r#"
candidate_bar_icons:
  logo: "themes/x/logo.svg"
{SCHEME_T}
"#
    ));
    let d = scene(&cfg, true, DarkMode::Dark, Some("t"), W);
    assert_eq!(bar_images(&d)[0].1, "themes/x/logo.svg");
}

#[test]
fn logo_slot_geometry() {
    // 自定义 logo：55×22 槽自 8dp 内边距起（x=8, y=11）；圆底/占位 30dp 同心（x=20.5, y=7）
    let cfg = template("jelly"); // logo_background: false
    let s = scene(&cfg, true, DarkMode::Light, Some("jelly"), W);
    let (rect, src, fit, _) = bar_images(&s)[0];
    assert_eq!(src, "themes/jelly/logo.svg");
    assert_eq!(fit, ImageFit::Contain);
    assert_eq!(
        rect,
        Rect {
            x: 8.0,
            y: 11.0,
            w: 55.0,
            h: 22.0
        }
    );
    let circles = logo_circles(&s);
    assert_eq!(circles.len(), 1, "垫底占位圆");
    assert_eq!(
        circles[0].rect,
        Rect {
            x: 20.5,
            y: 7.0,
            w: 30.0,
            h: 30.0
        }
    );
    // X 字形 22dp 同心
    let x_glyph = s.layers.candidate_bar.iter().find_map(|n| match n {
        Node::Text(t) if t.text == "X" => Some(t),
        _ => None,
    });
    let x_glyph = x_glyph.expect("X 字形");
    assert_eq!(
        x_glyph.rect,
        Rect {
            x: 24.5,
            y: 11.0,
            w: 22.0,
            h: 22.0
        }
    );
    assert!(x_glyph.bold);
}

#[test]
fn logo_background_circle() {
    // logo_background=true → 垫底圆 + 圆底 = 2 个同心 30dp 圆；false → 仅垫底 1 个
    let cfg = resolve(&format!(
        r#"
candidate_bar_icons:
  logo: "themes/x/logo.svg"
  logo_background: true
{SCHEME_T}
"#
    ));
    let s = scene(&cfg, true, DarkMode::Light, Some("t"), W);
    assert_eq!(logo_circles(&s).len(), 2);
    let cfg = resolve(&format!(
        r#"
candidate_bar_icons:
  logo: "themes/x/logo.svg"
  logo_background: false
{SCHEME_T}
"#
    ));
    let s = scene(&cfg, true, DarkMode::Light, Some("t"), W);
    assert_eq!(logo_circles(&s).len(), 1);
    // 无自定义 logo → 内置占位 1 圆
    let cfg = resolve(SCHEME_T);
    let s = scene(&cfg, true, DarkMode::Light, Some("t"), W);
    assert_eq!(logo_circles(&s).len(), 1);
}

#[test]
fn logo_missing_keeps_placeholder() {
    // logo 配置在 → 垫底圆 + X 字形 + 图片节点同在（缺图时渲染层回退占位，Q-34）
    let cfg = template("jelly");
    let s = scene(&cfg, true, DarkMode::Light, Some("jelly"), W);
    assert_eq!(logo_circles(&s).len(), 1, "垫底圆");
    assert!(
        s.layers
            .candidate_bar
            .iter()
            .any(|n| matches!(n, Node::Text(t) if t.text == "X")),
        "X 字形"
    );
    assert!(!bar_images(&s).is_empty(), "logo 图片节点");
}

// ── B9 工具栏 ──

#[test]
fn toolbar_icon_id_mapping() {
    // jelly：360dp → 6 个工具栏按钮（emoji..symbol，前缘截断）+ hide_keyboard；
    // 图片 src 与槽位 x 对应（area_left = 8+55+4 = 67，glyph x = 76+40i）
    let cfg = template("jelly");
    let s = scene(&cfg, true, DarkMode::Light, Some("jelly"), W);
    let imgs = bar_images(&s);
    // logo(x=8) + hide(x=326) + 6 工具栏
    assert_eq!(
        imgs.len(),
        8,
        "{:?}",
        imgs.iter().map(|i| i.1).collect::<Vec<_>>()
    );
    let tb: Vec<_> = imgs
        .iter()
        .filter(|i| i.0.x >= 67.0 && i.0.x < 320.0)
        .collect();
    assert_eq!(tb.len(), 6);
    let expect = [
        "emoji",
        "clipboard",
        "schema",
        "switches",
        "quick_phrase",
        "symbol",
    ];
    for (i, name) in expect.iter().enumerate() {
        let item = &tb[i];
        assert!(
            item.1.ends_with(&format!("{name}.svg")),
            "{name}: {}",
            item.1
        );
        assert_eq!(item.0.x, 76.0 + i as f32 * 40.0, "{name} 槽位 x");
        assert_eq!(item.0.y, 11.0);
        assert_eq!(item.0.w, 22.0);
        assert_eq!(item.2, ImageFit::Contain);
    }
    // hide_keyboard 钉右缘（360 − 8 − 30 + 4）
    let hide = imgs.iter().find(|i| i.0.x == 326.0).expect("hide_keyboard");
    assert!(hide.1.ends_with("hide_keyboard.svg"), "{}", hide.1);
}

#[test]
fn toolbar_icon_tint_flag() {
    // jelly toolbar_icon_tint=true → 工具栏图标 tint = 候选文字色（归一 FF）；
    // logo 永不 tint
    let cfg = template("jelly");
    let s = scene(&cfg, true, DarkMode::Light, Some("jelly"), W);
    let imgs = bar_images(&s);
    assert_eq!(imgs[0].3, None, "logo 不 tint");
    let tb: Vec<_> = imgs.iter().filter(|i| i.0.x >= 67.0).collect();
    assert_eq!(tb.len(), 7);
    for i in &tb {
        assert_eq!(i.3, Some(0xFF3D_5575), "{} tint", i.1);
    }
    // 无 toolbar_icon_tint（frizon 仅 logo 段）→ 全 None
    let cfg = template("frizon");
    let s = scene(&cfg, true, DarkMode::Light, Some("frizon"), W);
    assert!(bar_images(&s).iter().all(|i| i.3.is_none()));
    // 手写 tint=false → None（原图）
    let cfg = resolve(&format!(
        r#"
candidate_bar_icons:
  toolbar_icon_tint: false
  toolbar_icons:
    emoji: "themes/x/emoji.svg"
{SCHEME_T}
"#
    ));
    let s = scene(&cfg, true, DarkMode::Light, Some("t"), W);
    let imgs = bar_images(&s);
    assert_eq!(imgs.len(), 1);
    assert_eq!(imgs[0].3, None);
}

#[test]
fn toolbar_icons_dark_mapping() {
    // toolbarIconFor：暗 → dark 映射优先、light 回退；亮 → 仅 light 映射
    let cfg = resolve(&format!(
        r#"
candidate_bar_icons:
  toolbar_icons:
    emoji: "themes/x/emoji_light.svg"
  toolbar_icons_dark:
    emoji: "themes/x/emoji_dark.svg"
{SCHEME_T}
"#
    ));
    let l = scene(&cfg, true, DarkMode::Light, Some("t"), W);
    assert_eq!(
        bar_images(&l)[0].1,
        "themes/x/emoji_light.svg",
        "亮用 light 映射"
    );
    let d = scene(&cfg, true, DarkMode::Dark, Some("t"), W);
    assert_eq!(
        bar_images(&d)[0].1,
        "themes/x/emoji_dark.svg",
        "暗用 dark 映射"
    );
    // 仅 light 映射 + 暗 → 回退 light
    let cfg = resolve(&format!(
        r#"
candidate_bar_icons:
  toolbar_icons:
    emoji: "themes/x/emoji_light.svg"
{SCHEME_T}
"#
    ));
    let d = scene(&cfg, true, DarkMode::Dark, Some("t"), W);
    assert_eq!(bar_images(&d)[0].1, "themes/x/emoji_light.svg");
    // 仅 dark 映射 + 亮 → 不反向回退（无图片节点）
    let cfg = resolve(&format!(
        r#"
candidate_bar_icons:
  toolbar_icons_dark:
    emoji: "themes/x/emoji_dark.svg"
{SCHEME_T}
"#
    ));
    let l = scene(&cfg, true, DarkMode::Light, Some("t"), W);
    assert!(bar_images(&l).is_empty(), "亮不反向回退 dark 映射");
}

#[test]
fn toolbar_partial_map_placeholders() {
    // 仅配置 emoji → 1 个图片节点；其余 6 工具栏 + hide = 7 个占位方块
    let cfg = resolve(&format!(
        r#"
candidate_bar_icons:
  toolbar_icons:
    emoji: "themes/x/emoji.svg"
{SCHEME_T}
"#
    ));
    let s = scene(&cfg, true, DarkMode::Light, Some("t"), W);
    let imgs = bar_images(&s);
    assert_eq!(imgs.len(), 1);
    assert_eq!(imgs[0].1, "themes/x/emoji.svg");
    assert_eq!(imgs[0].0.x, 51.0, "无自定义 logo → area_left = 42");
    assert_eq!(placeholder_squares(&s).len(), 7);
}

#[test]
fn toolbar_truncation_wide() {
    // 800dp：17 个工具栏按钮全容纳 + hide_keyboard（共 18 图片 + logo = 19）
    let cfg = template("jelly");
    let s = scene(&cfg, true, DarkMode::Light, Some("jelly"), 800.0);
    let imgs = bar_images(&s);
    assert_eq!(
        imgs.len(),
        19,
        "{:?}",
        imgs.iter().map(|i| i.1).collect::<Vec<_>>()
    );
    // voice（第 17 槽）glyph x = 67 + 16×40 + 9 = 716
    let voice = imgs
        .iter()
        .find(|i| i.1.ends_with("voice.svg"))
        .expect("voice");
    assert_eq!(voice.0.x, 716.0);
    // hide_keyboard 最右（800 − 8 − 30 + 4 = 766）
    let hide = imgs.iter().find(|i| i.0.x == 766.0).expect("hide");
    assert!(hide.1.ends_with("hide_keyboard.svg"));
}
