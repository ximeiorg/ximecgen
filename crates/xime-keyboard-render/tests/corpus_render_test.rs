//! 27 模板语料测试（渲染层挂具；`docs/parity-matrix.md` 可执行底座）。
//!
//! 每模板 × 明/暗：custom yaml → resolve → `build_scene`（360dp 手机竖屏、
//! scale 2）→ `render_scene_with` → 非空白断言（像素覆盖率 + 颜色离散度阈值）。
//!
//! 资源接线（与 `apps/cli/src/preview_cmds.rs` 同范式）：
//! - 图片根 = 模板目录（`themes/*.9.png`、`*.svg` 经 resvg 解码）；
//! - 字体 = 工程 NotoSansSC（CJK 兜底）+ 模板自带 `fonts/*.ttf|otf|ttc`
//!   （frizon/jelly/modernia/pixel/pudding/stitch/versa/wind 有；
//!   goat/newyear/snow 的 fonts/ 为空目录或缺失 → 容忍）。
//!
//! 断言只到「非空白」层：不比对 golden、不断言兄弟 worker 的新节点字段。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use xime_config_core::{bases, parser, resolved};
use xime_keyboard_core::layout::build_scene;
use xime_keyboard_core::{CandidateBar, DarkMode, PreviewContext};
use xime_keyboard_render::{render_scene_with, RenderEnv, RgbaImage};
use xime_layouts::builtin_library;
use xime_versions::Catalog;

/// 舞台：360dp 宽手机竖屏（与 scene 层同档）；scale 2 控制全矩阵 runtime。
const WIDTH_DP: f32 = 360.0;
const HEIGHT_DP: f32 = 640.0;
const SCALE: f32 = 2.0;

fn fixtures_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/xime-layouts")
}

/// 模板资源渲染环境：图片根 = 模板目录；字体 = NotoSansSC + 模板自带字体。
fn env_for(template_dir: &Path) -> RenderEnv {
    let mut env = RenderEnv::default();
    env.images.set_root(template_dir);
    let noto = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts/NotoSansSC.ttf");
    env.fonts.load_font_file(&noto).expect("NotoSansSC");
    // 模板自带字体（fonts/ 缺失或为空容忍——goat/newyear/snow）
    let fonts_dir = template_dir.join("fonts");
    if let Ok(entries) = std::fs::read_dir(fonts_dir) {
        for e in entries.flatten() {
            let p = e.path();
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
            if matches!(ext, "ttf" | "otf" | "ttc") {
                // 加载失败不阻塞（模板字体子集异常时回退 Noto）
                let _ = env.fonts.load_font_file(&p);
            }
        }
    }
    env
}

fn resolve_template(id: &str) -> resolved::ResolvedConfig {
    let t = builtin_library()
        .get(id)
        .unwrap_or_else(|| panic!("模板 {id} 不在内置库"));
    let custom = builtin_library()
        .config_value(t)
        .unwrap_or_else(|| panic!("{id} custom 解析失败"));
    let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).expect("基座解析");
    resolved::resolve(
        &base,
        &custom,
        &Catalog::builtin(),
        &resolved::ResolveOptions {
            target_version: Some("3.7.2".into()),
            is_tablet: false,
        },
    )
}

fn ctx(dark: DarkMode) -> PreviewContext {
    PreviewContext {
        width_dp: WIDTH_DP,
        height_dp: HEIGHT_DP,
        scale: SCALE,
        dark,
        candidate_bar: Some(CandidateBar {
            items: vec!["啊".into(), "阿姨".into(), "阿".into()],
            selected: Some(0),
        }),
        ..Default::default()
    }
}

/// 非空白统计：不透明覆盖率 + 离散颜色数（步长采样防整图遍历过慢）。
fn nonblank_stats(img: &RgbaImage) -> (f64, usize) {
    let mut covered = 0usize;
    let mut sampled = 0usize;
    let mut colors: BTreeSet<[u8; 3]> = BTreeSet::new();
    let (w, h) = (img.width(), img.height());
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            let p = img.get_pixel(x, y);
            sampled += 1;
            if p[3] > 0 {
                covered += 1;
            }
            colors.insert([p[0], p[1], p[2]]);
            x += 7;
        }
        y += 7;
    }
    (covered as f64 / sampled as f64, colors.len())
}

/// 模板自带字体在多字体库中生效：配置 `key_font: "fonts/JellyPop.ttf"` 是
/// 路径值，`FontStore` 按文件名干反查载入族名（"Jelly Pop"）——若映射失效
/// 回退首库字体（Noto），像素与「仅 Noto」环境一致。
#[test]
fn template_font_applies_over_multiple_faces() {
    let dir = fixtures_root().join("jelly");
    let cfg = resolve_template("jelly");
    let scene = build_scene(&cfg, &ctx(DarkMode::Light));

    // A：仅 Noto（模板字体缺席 → 回退）
    let mut env_a = RenderEnv::default();
    let noto = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts/NotoSansSC.ttf");
    env_a.fonts.load_font_file(&noto).expect("NotoSansSC");
    let a = render_scene_with(&scene, None, &mut env_a);

    // B：Noto + 模板字体（Bloom 路径命中 → Jelly Pop 字形）
    let mut env_b = RenderEnv::default();
    env_b.fonts.load_font_file(&noto).expect("NotoSansSC");
    env_b
        .fonts
        .load_font_file(&dir.join("fonts/JellyPop.ttf"))
        .expect("JellyPop");
    let b = render_scene_with(&scene, None, &mut env_b);

    assert_ne!(
        a, b,
        "JellyPop 应改变像素（族名映射失效时会与仅 Noto 相同）"
    );
}

#[test]
fn corpus_render_all_templates() {
    let root = fixtures_root();
    let templates = &builtin_library().templates;
    assert_eq!(templates.len(), 27, "内置快照应为 27 模板");

    let want_px = (
        (WIDTH_DP * SCALE).round() as u32,
        (HEIGHT_DP * SCALE).round() as u32,
    );
    let total0 = Instant::now();
    let mut report: Vec<(String, f64, f64, usize)> = Vec::new(); // (id, ms, 覆盖率, 色数)

    for t in templates {
        let dir = root.join(&t.id);
        assert!(
            dir.join("xime.custom.yaml").is_file(),
            "{id} 模板目录缺失",
            id = t.id
        );
        let cfg = resolve_template(&t.id);

        for dark in [DarkMode::Light, DarkMode::Dark] {
            let t0 = Instant::now();
            let scene = build_scene(&cfg, &ctx(dark));
            let mut env = env_for(&dir);
            let img = render_scene_with(&scene, None, &mut env);
            let ms = t0.elapsed().as_secs_f64() * 1000.0;

            let tag = format!(
                "{}/{}",
                t.id,
                if dark == DarkMode::Dark {
                    "dark"
                } else {
                    "light"
                }
            );
            assert_eq!(
                (img.width(), img.height()),
                want_px,
                "{tag} 输出尺寸 {:?} ≠ {want_px:?}（scale 接线）",
                (img.width(), img.height())
            );
            let (coverage, colors) = nonblank_stats(&img);
            assert!(
                coverage > 0.5,
                "{tag} 不透明覆盖率过低: {coverage:.2}（渲染近空白）"
            );
            assert!(colors >= 24, "{tag} 离散颜色过少: {colors}（渲染近空白）");
            report.push((tag, ms, coverage, colors));
        }
    }

    let total_s = total0.elapsed().as_secs_f64();
    eprintln!(
        "corpus_render 全矩阵 {total_s:.1}s（27 模板 × 明暗 = {} 帧）:",
        report.len()
    );
    for (tag, ms, coverage, colors) in &report {
        eprintln!("  {tag:<26} {ms:8.1}ms  覆盖 {coverage:.2}  色 {colors}");
    }
    // 全矩阵 runtime 预算 120s（实测 debug ≈ 27s，余量充足；
    // 若未来超预算 → 降 scale 或拆 #[ignore] 大矩阵 + 常跑小子集）
    const BUDGET_S: f64 = 120.0;
    assert!(
        total_s < BUDGET_S,
        "全矩阵 {total_s:.1}s 超预算 {BUDGET_S}s（降 scale 或拆大矩阵）"
    );
}
