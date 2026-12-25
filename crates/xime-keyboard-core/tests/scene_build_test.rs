//! 场景构建测试（TODO 2.2）：基座配置 → 各 section `KeyboardScene`。
//!
//! 覆盖：qwerty / ascii（qwerty_en）/ 数字面板 / 常用符号 / T9 / 笔画 /
//! 手写 / 平板段替换 / 候选栏 / 确定性。

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use xime_config_core::{bases, parser, resolved};
use xime_keyboard_core::layout::build_scene;
use xime_keyboard_core::{
    CandidateBar, DarkMode, Node, PreviewBackdrop, PreviewContext, ShiftState,
};
use xime_versions::Catalog;

fn resolved(is_tablet: bool) -> resolved::ResolvedConfig {
    let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).expect("基座解析");
    let catalog = Catalog::builtin();
    resolved::resolve(
        &base,
        &Value::Object(Map::new()),
        &catalog,
        &resolved::ResolveOptions {
            target_version: Some("3.7.2".into()),
            is_tablet,
        },
    )
}

fn ctx(section: &str) -> PreviewContext {
    PreviewContext {
        section: section.into(),
        candidate_bar: Some(CandidateBar {
            items: vec!["啊".to_string(), "阿姨".to_string(), "阿".to_string()],
            selected: Some(0),
        }),
        ..Default::default()
    }
}

/// 键 id 收集。
fn key_ids(scene: &xime_keyboard_core::KeyboardScene) -> Vec<String> {
    scene.keys.iter().map(|k| k.key_id.clone()).collect()
}

#[test]
fn qwerty_33_keys() {
    let cfg = resolved(false);
    let scene = build_scene(&cfg, &ctx("qwerty"));
    let ids = key_ids(&scene);
    // 10 + 9 + 9 + 5 = 33
    assert_eq!(ids.len(), 33, "{ids:?}");
    for expected in [
        "q",
        "p",
        "a",
        "l",
        "shift",
        "delete",
        "mode_change",
        "comma",
        "space",
        "earth",
        "enter",
    ] {
        assert!(ids.contains(&expected.to_string()), "缺 {expected}");
    }
    // 候选栏 44dp
    assert!(!scene.layers.candidate_bar.is_empty());
    // 命中矩形都在舞台内
    for k in &scene.keys {
        assert!(
            k.hit_rect.w > 0.0 && k.hit_rect.h > 0.0,
            "{} 尺寸为零",
            k.key_id
        );
        assert!(k.hit_rect.y >= 44.0 - 0.01, "{} y 越候选栏", k.key_id);
    }
    // config_pointer
    let q = scene.keys.iter().find(|k| k.key_id == "q").unwrap();
    assert_eq!(q.config_pointer.as_deref(), Some("/keyboard/qwerty/keys/q"));
    // 手势分区（q 有 tap/swipe_up/swipe_down/long_press）
    let slots: Vec<_> = q.gesture_regions.iter().map(|r| r.slot).collect();
    assert_eq!(slots.len(), 4, "{slots:?}");
}

#[test]
fn ascii_switches_to_qwerty_en() {
    let cfg = resolved(false);
    let mut c = ctx("qwerty");
    c.is_ascii = true;
    let scene = build_scene(&cfg, &c);
    assert_eq!(scene.target_version.as_deref(), Some("3.7.2"));
    assert!(!scene.layers.keys.is_empty());
    // ascii 段与中文段键数一致（基座同构）
    assert_eq!(key_ids(&scene).len(), 33);
}

#[test]
fn number_panel_columns() {
    let cfg = resolved(false);
    let scene = build_scene(&cfg, &ctx("number"));
    let ids = key_ids(&scene);
    // 左柱 4 键 + back；中列 3×3 + open_symbols/0/.；右列 delete/space_bar/emoji/enter
    for expected in [
        "+",
        "-",
        "*",
        "/",
        "back",
        "1",
        "9",
        "0",
        ".",
        "open_symbols",
        "delete",
        "space_bar",
        "emoji",
        "enter",
    ] {
        assert!(
            ids.contains(&expected.to_string()),
            "缺 {expected}: {ids:?}"
        );
    }
    assert_eq!(ids.len(), 21);
}

#[test]
fn common_symbols_rows() {
    let cfg = resolved(false);
    let scene = build_scene(&cfg, &ctx("common_symbols"));
    let ids = key_ids(&scene);
    // 10 + 10 + 9 + 4 = 33
    assert_eq!(ids.len(), 33, "{ids:?}");
    for expected in [
        "1",
        "0",
        "@",
        "back",
        "number",
        "space_key",
        "enter",
        "delete",
        "open_symbols",
    ] {
        assert!(ids.contains(&expected.to_string()), "缺 {expected}");
    }
}

#[test]
fn t9_layout() {
    let cfg = resolved(false);
    let scene = build_scene(&cfg, &ctx("t9"));
    let ids = key_ids(&scene);
    // 左列 candidates+symbol；主区 3×3 + number/space/earth；右列 delete/clear/enter
    for expected in [
        "candidates",
        "symbol",
        "1",
        "9",
        "number",
        "space",
        "earth",
        "delete",
        "clear",
        "enter",
    ] {
        assert!(
            ids.contains(&expected.to_string()),
            "缺 {expected}: {ids:?}"
        );
    }
    assert_eq!(ids.len(), 17);
}

#[test]
fn stroke_layout() {
    let cfg = resolved(false);
    let scene = build_scene(&cfg, &ctx("stroke"));
    let ids = key_ids(&scene);
    for expected in [
        "side_symbols",
        "symbol",
        "一",
        "乛",
        "*",
        "分词",
        "英",
        "number",
        "space",
        ".",
        "delete",
        "clear",
        "enter",
    ] {
        assert!(
            ids.contains(&expected.to_string()),
            "缺 {expected}: {ids:?}"
        );
    }
    assert_eq!(ids.len(), 17);
}

#[test]
fn handwriting_chrome() {
    let cfg = resolved(false);
    let scene = build_scene(&cfg, &ctx("handwriting"));
    let ids = key_ids(&scene);
    // 标点列 5 + 底栏 5
    for expected in [
        "，",
        "。",
        "？",
        "！",
        "delete",
        "symbol",
        "number",
        "space",
        "ime_switch",
        "enter",
    ] {
        assert!(
            ids.contains(&expected.to_string()),
            "缺 {expected}: {ids:?}"
        );
    }
    assert_eq!(ids.len(), 10);
}

#[test]
fn tablet_section_replacement() {
    let cfg = resolved(true);
    let scene = build_scene(&cfg, &ctx("qwerty"));
    let ids = key_ids(&scene);
    // qwerty_tablet 段（基座行布局）
    assert!(!ids.is_empty());
    // 数字面板平板变体（type: full 行模式，9 列 4 行）
    let scene = build_scene(&cfg, &ctx("number"));
    let ids = key_ids(&scene);
    assert!(ids.contains(&"back_right".to_string()), "{ids:?}");
    assert!(ids.contains(&"cursor_left".to_string()));
}

#[test]
fn dark_and_shift_and_glass() {
    let cfg = resolved(false);
    // 暗色
    let mut c = ctx("qwerty");
    c.dark = DarkMode::Dark;
    let scene = build_scene(&cfg, &c);
    assert!(!scene.layers.keys.is_empty());

    // caps 态 shift 图标
    let mut c = ctx("qwerty");
    c.shift = ShiftState::Caps;
    let scene = build_scene(&cfg, &c);
    let has_caps_icon = scene.layers.keys.iter().any(|n| matches!(
        n,
        xime_keyboard_core::Node::Group(g)
            if g.children.iter().any(|c| matches!(c, xime_keyboard_core::Node::Icon(i) if i.icon == xime_keyboard_core::IconId::ShiftCaps))
    ));
    assert!(has_caps_icon, "caps 态应有 ShiftCaps 图标");
}

#[test]
fn deterministic_build() {
    let cfg = resolved(false);
    let a = build_scene(&cfg, &ctx("qwerty"));
    let b = build_scene(&cfg, &ctx("qwerty"));
    assert_eq!(a.content_hash(), b.content_hash());
}

#[test]
fn scheme_gradient_background() {
    let cfg = resolved(false);
    let mut c = ctx("qwerty");
    c.scheme = Some("aurora_gradient".into());
    let scene = build_scene(&cfg, &c);
    // 背景层应为渐变 RoundedRect
    let has_gradient = scene.layers.background.iter().any(|n| {
        matches!(
            n,
            xime_keyboard_core::Node::RoundedRect(r)
                if matches!(r.fill, xime_keyboard_core::Fill::Gradient { .. })
        )
    });
    assert!(has_gradient, "渐变方案背景");
}

#[test]
fn custom_font_roles() {
    let cfg = resolved(false);
    let mut c = ctx("qwerty");
    let mut fonts: BTreeMap<String, String> = BTreeMap::new();
    fonts.insert("Custom".into(), "fonts/custom.ttf".into());
    c.fonts = fonts;
    let scene = build_scene(&cfg, &c);
    // 构建不崩即可（角色映射 2.4 渲染时消费）
    assert!(!scene.layers.keys.is_empty());
}

/// 玻璃底板 blur_radius 接线 + 玻璃态（key.alpha<100）键阴影禁用。
#[test]
fn glass_background_blur_wired_and_shadow_disabled() {
    use xime_keyboard_core::{Node, RoundedRectNode};

    fn find_rr<'a>(nodes: &'a [Node], out: &mut Vec<&'a RoundedRectNode>) {
        for n in nodes {
            if let Node::RoundedRect(rr) = n {
                out.push(rr);
            }
            find_rr(n.children(), out);
        }
    }

    let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).expect("基座解析");
    let custom = serde_json::json!({
        "keyboard": {
            "background": { "alpha": 80, "blur_radius": 16 },
            "key": { "alpha": 70, "rim": 0.6 }
        }
    });
    let cfg = resolved::resolve(
        &base,
        &custom,
        &Catalog::builtin(),
        &resolved::ResolveOptions {
            target_version: Some("3.7.2".into()),
            is_tablet: false,
        },
    );
    let scene = build_scene(&cfg, &ctx("qwerty"));

    let mut bgs = Vec::new();
    find_rr(&scene.layers.background, &mut bgs);
    assert!(
        bgs.iter().any(|rr| rr.blur_radius == Some(16.0)),
        "keyboard.background.blur_radius 未进背景节点"
    );

    let mut keys = Vec::new();
    find_rr(&scene.layers.keys, &mut keys);
    assert!(!keys.is_empty());
    assert!(
        keys.iter().all(|rr| rr.shadow.is_none()),
        "玻璃态键阴影应禁用"
    );
    assert!(
        keys.iter().any(|rr| rr.rim == Some(0.6)),
        "玻璃态 rim 应生效"
    );
}

#[test]
fn backdrop_adds_underlay_only_when_selected() {
    let cfg = resolved(false);
    let plain = build_scene(&cfg, &ctx("qwerty"));
    assert!(matches!(
        plain.layers.background.first(),
        Some(Node::RoundedRect(_))
    ));
    let mut c = ctx("qwerty");
    c.backdrop = PreviewBackdrop::Warm;
    let with_bg = build_scene(&cfg, &c);
    match with_bg.layers.background.first() {
        Some(Node::RoundedRect(rr)) => {
            assert!(matches!(rr.fill, xime_keyboard_core::Fill::Gradient { .. }));
            assert_eq!(rr.rect.w, c.width_dp);
        }
        other => panic!("期望 backdrop 渐变节点，实际 {:?}", other.is_some()),
    }
    assert!(with_bg.layers.background.len() > plain.layers.background.len());
}

/// 候选栏底色：scheme > 全局 keyboard.colors > 透明（Xime getCandidateBarBackgroundColor 同构）。
#[test]
fn candidate_bar_bg_two_tier() {
    let resolve = |custom_yaml: &str| -> resolved::ResolvedConfig {
        let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).expect("基座解析");
        let custom = if custom_yaml.trim().is_empty() {
            Value::Object(Map::new())
        } else {
            parser::yaml_to_value(custom_yaml).expect("custom 解析")
        };
        resolved::resolve(
            &base,
            &custom,
            &Catalog::builtin(),
            &resolved::ResolveOptions {
                target_version: Some("3.7.2".into()),
                is_tablet: false,
            },
        )
    };

    // 栏底节点（首个候选节点 = 全宽 rect）
    let bar_bg = |scene: &xime_keyboard_core::KeyboardScene| -> Option<u32> {
        match scene.layers.candidate_bar.first() {
            Some(Node::RoundedRect(rr))
                if rr.rect.x == 0.0 && rr.rect.y == 0.0 && rr.rect.w == 360.0 =>
            {
                match rr.fill {
                    xime_keyboard_core::Fill::Color(c) => Some(c),
                    _ => None,
                }
            }
            _ => None,
        }
    };

    // 未配置 → 无栏底节点（透出键盘背景）
    let plain = build_scene(&resolve(""), &ctx("qwerty"));
    assert_eq!(bar_bg(&plain), None, "未配置不应画栏底");

    // 仅全局 keyboard.colors
    let global_only = resolve(
        "keyboard:\n  colors:\n    candidate_bar_bg_color: 0xDB9A9A\n    candidate_bar_bg_color_dark: 0x3A2222\n",
    );
    let s = build_scene(&global_only, &ctx("qwerty"));
    assert_eq!(bar_bg(&s), Some(0xFF_DB9A9A));
    let mut c = ctx("qwerty");
    c.dark = DarkMode::Dark;
    let s = build_scene(&global_only, &c);
    assert_eq!(bar_bg(&s), Some(0xFF_3A2222));

    // scheme 级覆盖全局（同 id 方案；scheme 显式选定——暗态 base style 引用
    // slate_gray 无候选字段，应正确回退全局）
    let both = resolve(
        "keyboard:\n  colors:\n    candidate_bar_bg_color: 0xDB9A9A\n    candidate_bar_bg_color_dark: 0x3A2222\ncolor_schemes:\n  lavender_purple:\n    candidate_bar_bg_color: 0x123456\n    candidate_bar_bg_color_dark: 0x654321\n",
    );
    let mut c = ctx("qwerty");
    c.scheme = Some("lavender_purple".into());
    let s = build_scene(&both, &c);
    assert_eq!(bar_bg(&s), Some(0xFF_123456), "scheme 应压过全局");
    c.dark = DarkMode::Dark;
    let s = build_scene(&both, &c);
    assert_eq!(bar_bg(&s), Some(0xFF_654321));
    // 暗态 scheme 切到无候选字段的 slate_gray → 回退全局暗色
    c.scheme = Some("slate_gray".into());
    let s = build_scene(&both, &c);
    assert_eq!(bar_bg(&s), Some(0xFF_3A2222), "scheme 无字段应回退全局");
}
