//! 候选栏图标渲染测试（fill_image tint + 缺图回退内置占位）。
//!
//! 场景层：手写 custom yaml（`BUILTIN_BASE_YAML` 基座 + 方案 `t`）→ `build_scene`
//! 空闲态（360dp、scale 3）；资源根 = `fixtures/xime-layouts/jelly`（logo/图标 SVG
//! 经 resvg 光栅化）。字体空库 → 文本节点落空（占位 X 字形不影响像素断言）。

use std::path::PathBuf;
use xime_config_core::{bases, parser, resolved};
use xime_keyboard_core::layout::build_scene;
use xime_keyboard_core::{CandidateBar, DarkMode, KeyboardScene, PreviewContext};
use xime_keyboard_render::{render_scene_with, RenderEnv};
use xime_versions::Catalog;

fn fixtures_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/xime-layouts")
}

fn scene_with(yaml: &str) -> KeyboardScene {
    let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).expect("基座解析");
    let custom = parser::yaml_to_value(yaml).expect("custom 解析");
    let cfg = resolved::resolve(
        &base,
        &custom,
        &Catalog::builtin(),
        &resolved::ResolveOptions {
            target_version: Some("3.7.2".into()),
            is_tablet: false,
        },
    );
    let ctx = PreviewContext {
        dark: DarkMode::Light,
        scheme: Some("t".into()),
        candidate_bar: Some(CandidateBar {
            items: vec![],
            selected: None,
        }),
        ..Default::default()
    };
    build_scene(&cfg, &ctx)
}

/// 渲染（可选资源根）。
fn render(scene: &KeyboardScene, root: Option<PathBuf>) -> image::RgbaImage {
    let mut env = RenderEnv::default();
    if let Some(root) = root {
        env.images.set_root(root);
    }
    render_scene_with(scene, None, &mut env)
}

fn px(img: &image::RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let p = img.get_pixel(x, y);
    [p[0], p[1], p[2], p[3]]
}

#[test]
fn missing_logo_falls_back_to_placeholder() {
    // logo 已配置但无资源根（缺图）→ 内置占位可见：30dp 圆底
    // 浅色 = lerp(白, primary 0x8F73E2, 0.15) = (238, 234, 251) alpha 0.5，
    // 叠白键盘底 → (246, 244, 253)。取样点 = 圆心 (35.5, 22) 偏 (−8, −8) dp
    // × scale 3 = (82, 42)（圆内、X 字形外；空字体库 X 本就不画）。
    let yaml = r#"
candidate_bar_icons:
  logo: "themes/missing/logo.svg"
color_schemes:
  t:
    primary_color: 0x8F73E2
"#;
    let scene = scene_with(yaml);
    let img = render(&scene, None);
    let p = px(&img, 82, 42);
    assert_eq!(p[3], 255, "不透明: {p:?}");
    assert!((p[0] as i32 - 246).abs() <= 3, "r: {p:?}");
    assert!((p[1] as i32 - 244).abs() <= 3, "g: {p:?}");
    assert!((p[2] as i32 - 253).abs() <= 3, "b: {p:?}");
}

#[test]
fn jelly_logo_renders_over_placeholder() {
    // 资源根 = jelly → logo.svg 光栅化绘制 → logo 区像素与缺图版不同
    let yaml = r#"
candidate_bar_icons:
  logo: "themes/jelly/logo.svg"
color_schemes:
  t:
    primary_color: 0x8F73E2
"#;
    let scene = scene_with(yaml);
    let missing = render(&scene, None);
    let with_logo = render(&scene, Some(fixtures_root().join("jelly")));
    // logo 盒 (8..63, 11..33) dp → px (24..189, 33..99)
    let mut diff = 0usize;
    for y in 33..99 {
        for x in 24..189 {
            if missing.get_pixel(x, y) != with_logo.get_pixel(x, y) {
                diff += 1;
            }
        }
    }
    assert!(diff > 50, "logo 区差异像素 = {diff}");
}

#[test]
fn toolbar_icon_tint_pixels() {
    // 单色 SVG 图标（jelly emoji，黑描边）：tint true/false → 槽位像素不同；
    // tint 版描边核心 ≈ 候选文字色 0x3D5575 = (61, 85, 117)（方案显式声明，
    // 不依赖基座全局 candidate_text_color）
    let mk = |tint: &str| {
        format!(
            r#"
candidate_bar_icons:
  toolbar_icon_tint: {tint}
  toolbar_icons:
    emoji: "themes/jelly/icons/emoji.svg"
color_schemes:
  t:
    primary_color: 0x8F73E2
    candidate_text_color: 0x3D5575
"#
        )
    };
    let scene_on = scene_with(&mk("true"));
    let scene_off = scene_with(&mk("false"));
    let root = fixtures_root().join("jelly");
    let on = render(&scene_on, Some(root.clone()));
    let off = render(&scene_off, Some(root));
    // emoji 槽字形盒 (51..73, 11..33) dp → px (153..219, 33..99)
    let mut diff = 0usize;
    let mut tinted_hit = false;
    for y in 33..99 {
        for x in 153..219 {
            let (po, pp) = (on.get_pixel(x, y), off.get_pixel(x, y));
            if po != pp {
                diff += 1;
            }
            if (po[0] as i32 - 61).abs() <= 6
                && (po[1] as i32 - 85).abs() <= 6
                && (po[2] as i32 - 117).abs() <= 6
            {
                tinted_hit = true;
            }
        }
    }
    assert!(diff > 20, "tint 差异像素 = {diff}");
    assert!(tinted_hit, "tint 描边核心 ≈ 候选文字色");
}
