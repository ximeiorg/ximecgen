//! 实时预览性能基准与缓存行为（TODO 2.5；`docs/preview-pipeline.md` §4/§6）。
//!
//! 验收目标（release 开发机）：单键编辑 ≤ 50ms、主题切换 ≤ 100ms、布局修改 ≤ 200ms；
//! debug 构建按 5–10× 放宽（防回归而非绝对值）。shaping/层缓存行为逐项断言。

use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Map, Value};
use xime_config_core::{bases, parser, resolved};
use xime_keyboard_core::layout::build_scene;
use xime_keyboard_core::{CandidateBar, DarkMode, PreviewContext};
use xime_keyboard_render::{RenderCache, RenderEnv};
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

fn ctx(dark: DarkMode, candidates: &str) -> PreviewContext {
    PreviewContext {
        dark,
        candidate_bar: Some(CandidateBar {
            items: candidates.split(',').map(str::to_string).collect(),
            selected: Some(0),
        }),
        ..Default::default()
    }
}

/// shaping 缓存：二次渲染全命中，像素一致。
#[test]
fn shaping_cache_hits() {
    let cfg = resolved();
    let scene = build_scene(&cfg, &ctx(DarkMode::Light, "啊,阿姨,阿"));
    let mut env = env_with_fonts();

    let a = RenderCache::new().render(&scene, None, &mut env);
    let misses0 = env.shaping.misses;
    let hits0 = env.shaping.hits;
    let b = RenderCache::new().render(&scene, None, &mut env);
    assert_eq!(a.as_raw(), b.as_raw());
    assert!(
        env.shaping.misses == misses0,
        "无新增 miss: {}",
        env.shaping.misses
    );
    assert!(
        env.shaping.hits > hits0 + 50,
        "hits 增长过少: {} → {}",
        hits0,
        env.shaping.hits
    );
}

/// 字体纪元变化 → shaping 缓存整体失效（miss 重新计数）。
#[test]
fn shaping_cache_font_epoch() {
    let cfg = resolved();
    let scene = build_scene(&cfg, &ctx(DarkMode::Light, "啊,阿姨,阿"));
    let mut env = env_with_fonts();
    RenderCache::new().render(&scene, None, &mut env);
    let hits0 = env.shaping.hits;
    // 再载入一次字体（同数据 → epoch bump）
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts/NotoSansSC.ttf");
    let data = std::fs::read(&path).expect("font data");
    env.fonts.load_font_data(data);
    assert_eq!(env.fonts.epoch(), 2);
    RenderCache::new().render(&scene, None, &mut env);
    assert!(
        env.shaping.hits == hits0,
        "纪元变化后应无命中: {} vs {}",
        hits0,
        env.shaping.hits
    );
}

/// 失效范围映射消费：单键编辑只重光栅化受影响层。
#[test]
fn invalidation_scopes_drive_cache() {
    use xime_keyboard_core::invalidation::{scopes_for_pointers, InvalidScope};
    let single_key = scopes_for_pointers(&["/keyboard/qwerty/keys/q/tap/label"]);
    assert!(single_key.contains(InvalidScope::Key));
    assert!(!single_key.contains(InvalidScope::Layout));
    let theme = scopes_for_pointers(&["/color_schemes/x/primary_color"]);
    assert!(theme.contains(InvalidScope::Palette));
}

/// 性能基准三档（debug 放宽防回归）。
#[test]
fn preview_perf_budgets() {
    let cfg = resolved();
    let mut env = env_with_fonts();
    let mut cache = RenderCache::new();
    let budget = if cfg!(debug_assertions) {
        (250.0, 500.0, 1000.0)
    } else {
        (50.0, 100.0, 200.0)
    };

    // 预热（字体 shaping 首轮冷启动）
    let scene = build_scene(&cfg, &ctx(DarkMode::Light, "啊,阿姨,阿"));
    let _ = cache.render(&scene, None, &mut env);

    // 单键编辑：同层内容重建（候选文案 → candidate_bar 层变化，其余命中）
    let t = Instant::now();
    for i in 0..5 {
        let scene = build_scene(
            &cfg,
            &ctx(
                DarkMode::Light,
                if i % 2 == 0 {
                    "啊,阿姨,阿"
                } else {
                    "阿,阿姨"
                },
            ),
        );
        let _ = cache.render(&scene, None, &mut env);
    }
    let single = t.elapsed().as_secs_f64() * 1000.0 / 5.0;
    assert!(
        single < budget.0,
        "单键编辑 {single:.1}ms 超预算 {}",
        budget.0
    );

    // 主题切换：明暗翻转（背景 + 键帽全变 → 全层重光栅化）
    let t = Instant::now();
    for i in 0..5 {
        let dark = if i % 2 == 0 {
            DarkMode::Dark
        } else {
            DarkMode::Light
        };
        let scene = build_scene(&cfg, &ctx(dark, "啊,阿姨,阿"));
        let _ = cache.render(&scene, None, &mut env);
    }
    let theme = t.elapsed().as_secs_f64() * 1000.0 / 5.0;
    assert!(
        theme < budget.1,
        "主题切换 {theme:.1}ms 超预算 {}",
        budget.1
    );

    // 布局修改：舞台宽变化（几何全变）
    let t = Instant::now();
    for i in 0..5 {
        let mut c = ctx(DarkMode::Light, "啊,阿姨,阿");
        c.width_dp = 355.0 + i as f32;
        let scene = build_scene(&cfg, &c);
        let _ = cache.render(&scene, None, &mut env);
    }
    let layout = t.elapsed().as_secs_f64() * 1000.0 / 5.0;
    assert!(
        layout < budget.2,
        "布局修改 {layout:.1}ms 超预算 {}",
        budget.2
    );

    // 缓存有效性佐证：单键档层命中显著（同层复用）
    eprintln!(
        "perf(debug={}): 单键 {single:.1}ms / 主题 {theme:.1}ms / 布局 {layout:.1}ms；层命中 {}，光栅化 {}",
        cfg!(debug_assertions),
        cache.hits,
        cache.rasterized
    );
}
