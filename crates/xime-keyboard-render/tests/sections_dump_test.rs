//! 临时排查：逐 section 离屏渲染 → /tmp/sec_*.png，肉眼比对对齐。

use std::path::PathBuf;

use xime_config_core::{bases, parser, resolved};
use xime_keyboard_core::layout::build_scene;
use xime_keyboard_core::{CandidateBar, DarkMode, PreviewContext};
use xime_keyboard_render::{render_scene_with, RenderEnv};
use xime_versions::Catalog;
use serde_json::{Map, Value};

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
    env.fonts.load(path.to_string_lossy().to_string(), path);
    env
}

#[test]
fn dump_sections() {
    let cfg = resolved();
    let secs = [
        "qwerty",
        "qwerty_en",
        "qwerty_tablet",
        "qwerty_14",
        "qwerty_17",
        "numbers_pad",
        "t9",
        "stroke",
        "handwriting",
        "number",
        "common_symbols",
        "number_tablet",
        "common_symbols_tablet",
    ];
    for sec in secs {
        let scene = build_scene(
            &cfg,
            &PreviewContext {
                dark: DarkMode::Light,
                section: sec.into(),
                candidate_bar: Some(CandidateBar {
                    items: vec!["啊".into(), "阿姨".into(), "阿".into()],
                    selected: Some(0),
                }),
                ..Default::default()
            },
        );
        let mut env = env_with_fonts();
        let img = render_scene_with(&scene, None, &mut env);
        let out = format!("/tmp/sec_{sec}.png");
        img.save(&out).unwrap();
        println!("{sec} → {out} {}x{}", img.width(), img.height());
    }
}