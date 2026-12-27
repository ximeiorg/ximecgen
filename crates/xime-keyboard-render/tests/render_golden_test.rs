//! 渲染黄金管线（TODO 2.4）：基座 qwerty → PNG 基线。
//!
//! - 场景：基座配置 `build_scene`（qwerty 明/暗，360dp×3）；
//! - 字体：`assets/fonts/NotoSansSC.ttf`（工程捆绑）；
//! - 基线：`tests/golden/*.png`；重新生成 `XIMECGEN_BLESS=1 cargo test -p xime-keyboard-render --test render_golden_test`；
//! - SVG 不作基线（PNG only，`docs/scene-ir.md` §8）。

use std::path::PathBuf;
use std::time::Instant;

use image::RgbaImage;
use serde_json::{Map, Value};
use xime_config_core::{bases, parser, resolved};
use xime_keyboard_core::layout::build_scene;
use xime_keyboard_core::{CandidateBar, DarkMode, PreviewContext};
use xime_keyboard_render::{render_hitmap, render_scene_with, RenderEnv};
use xime_versions::Catalog;

fn resolved() -> resolved::ResolvedConfig {
    let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).expect("基座解析");
    let catalog = Catalog::builtin();
    resolved::resolve(
        &base,
        &Value::Object(Map::new()),
        &catalog,
        &resolved::ResolveOptions {
            target_version: Some("3.7.2".into()),
            is_tablet: false,
        },
    )
}

fn env_with_fonts() -> RenderEnv {
    let mut env = RenderEnv::default();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts/NotoSansSC.ttf");
    env.fonts.load_font_file(&path).expect("NotoSansSC");
    env
}

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

/// 两图差异统计（断言消息用，避免整数组 dump）。
fn diff_stats(want: &[u8], got: &[u8]) -> (usize, usize) {
    (
        want.len(),
        want.iter().zip(got).filter(|(a, b)| a != b).count(),
    )
}

fn assert_png_golden(name: &str, img: &RgbaImage) {
    let path = golden_dir().join(format!("{name}.png"));
    if std::env::var("XIMECGEN_BLESS").is_ok() || !path.exists() {
        std::fs::create_dir_all(golden_dir()).expect("golden 目录");
        img.save(&path)
            .unwrap_or_else(|e| panic!("写基线 {path:?}: {e}"));
        return;
    }
    let want = image::open(&path)
        .unwrap_or_else(|e| panic!("读基线 {path:?}: {e}"))
        .into_rgba8();
    assert_eq!(
        (want.width(), want.height()),
        (img.width(), img.height()),
        "{name} 尺寸变化（XIMECGEN_BLESS=1 重新生成）"
    );
    let (len, diff) = diff_stats(want.as_raw(), img.as_raw());
    assert_eq!(
        len,
        img.as_raw().len(),
        "{name} 长度变化（XIMECGEN_BLESS=1 重新生成）"
    );
    assert_eq!(
        diff, 0,
        "{name} 像素变化：{diff} 字节不同（XIMECGEN_BLESS=1 重新生成）"
    );
}

fn qwerty_scene(dark: bool) -> xime_keyboard_core::KeyboardScene {
    let cfg = resolved();
    build_scene(
        &cfg,
        &PreviewContext {
            dark: if dark {
                DarkMode::Dark
            } else {
                DarkMode::Light
            },
            candidate_bar: Some(CandidateBar {
                items: vec!["啊".into(), "阿姨".into(), "阿".into()],
                selected: Some(0),
            }),
            ..Default::default()
        },
    )
}

#[test]
fn qwerty_light_golden() {
    let scene = qwerty_scene(false);
    let mut env = env_with_fonts();
    let img = render_scene_with(&scene, None, &mut env);
    assert_png_golden("qwerty_light", &img);
}

#[test]
fn qwerty_dark_golden() {
    let scene = qwerty_scene(true);
    let mut env = env_with_fonts();
    let img = render_scene_with(&scene, None, &mut env);
    assert_png_golden("qwerty_dark", &img);
}

#[test]
fn hitmap_golden() {
    let scene = qwerty_scene(false);
    let img = render_hitmap(&scene);
    assert_png_golden("hitmap_qwerty", &img);
    // 命中图非全空
    let nonzero = img.pixels().filter(|p| p[3] > 0).count();
    assert!(nonzero > 100_000, "命中图覆盖过少: {nonzero}");
}

/// 确定性：两次渲染逐字节一致。
#[test]
fn deterministic() {
    let scene = qwerty_scene(false);
    let mut a = env_with_fonts();
    let mut b = env_with_fonts();
    let ia = render_scene_with(&scene, None, &mut a);
    let ib = render_scene_with(&scene, None, &mut b);
    assert_eq!(ia.as_raw(), ib.as_raw());
}

/// 文本确实落墨：加载字体后按键区应有文字像素。
#[test]
fn text_pixels_present() {
    let scene = qwerty_scene(false);
    let mut env = env_with_fonts();
    let img = render_scene_with(&scene, None, &mut env);
    let q = scene.keys.iter().find(|k| k.key_id == "q").expect("q 键");
    let s = scene.context.scale;
    // q 键 hit_rect 中心区域采样：白键帽 #FFFFFF 上应有深色字形像素
    let x0 = (q.hit_rect.x * s) as u32;
    let y0 = (q.hit_rect.y * s) as u32;
    let w = (q.hit_rect.w * s) as u32;
    let h = (q.hit_rect.h * s) as u32;
    let mut dark = 0;
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            let p = img.get_pixel(x, y);
            if p[0] < 200 {
                dark += 1;
            }
        }
    }
    assert!(dark > 100, "q 键文字像素过少: {dark}");
}

/// 性能基线：360dp qwerty 场景构建（release <2ms；debug 放宽防回归）。
#[test]
fn build_perf_budget() {
    let cfg = resolved();
    let ctx = PreviewContext {
        candidate_bar: Some(CandidateBar {
            items: vec!["啊".into(), "阿姨".into(), "阿".into()],
            selected: Some(0),
        }),
        ..Default::default()
    };
    // 预热
    let _ = build_scene(&cfg, &ctx);
    let t = Instant::now();
    let n = 20;
    for _ in 0..n {
        let _ = build_scene(&cfg, &ctx);
    }
    let per = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
    let budget = if cfg!(debug_assertions) { 25.0 } else { 2.0 };
    assert!(per < budget, "build_scene {per:.2}ms 超预算 {budget}ms");
}
