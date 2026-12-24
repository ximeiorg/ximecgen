//! KeyboardScene 黄金测试与确定性（TODO 2.1 / 1.4 延伸）：
//! 代表性场景（背景 + 候选栏 + 键区 + 气泡 overlay + 键语义）的
//! JSON 快照、内容哈希稳定性、稳定节点 ID、往返一致。
//!
//! 变更黄金：`XIMECGEN_BLESS=1 cargo test -p xime-keyboard-core --test scene_test`。

use std::path::PathBuf;

use xime_keyboard_core::{
    BubbleItem, BubbleNode, CandidateBar, DarkMode, Fill, GradientStop, GroupNode, KeyMeta,
    KeyboardScene, Node, PreviewContext, Rect, RoundedRectNode, SceneDiff, TextAlign, TextNode,
    TextVAlign, Transform,
};

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn rr(x: f32, y: f32, w: f32, h: f32, radii: [f32; 4], fill: Fill) -> Node {
    Node::RoundedRect(RoundedRectNode {
        rect: Rect { x, y, w, h },
        radii,
        fill,
        opacity: 1.0,
        shadow: None,
        rim: None,
        blur_radius: None,
    })
}

fn text(s: &str, x: f32, y: f32, w: f32, h: f32, size: f32, color: u32) -> Node {
    Node::Text(TextNode {
        text: s.into(),
        rect: Rect { x, y, w, h },
        font_family: Some("Noto Sans SC".into()),
        font_size: size,
        bold: false,
        color,
        align: TextAlign::Center,
        vertical: TextVAlign::Center,
        max_lines: 1,
        ellipsize: true,
    })
}

/// 代表性场景：迷你 3 键 qwerty 行 + 候选栏 + 长按气泡 + 渐变背板。
fn sample_scene() -> KeyboardScene {
    let ctx = PreviewContext {
        dark: DarkMode::Light,
        scheme: Some("lavender_purple".into()),
        language: Some("zh-Hans".into()),
        candidate_bar: Some(CandidateBar {
            items: vec!["啊".to_string(), "阿姨".to_string(), "阿".to_string()],
            selected: Some(0),
        }),
        fonts: [("Noto Sans SC".to_string(), "fonts/noto-sc.ttf".to_string())]
            .into_iter()
            .collect(),
        ..Default::default()
    };

    let mut scene = KeyboardScene::new(ctx);
    scene.target_version = Some("3.7.2".into());

    // background：渐变底板 + 候选栏
    scene.layers.background.push(rr(
        0.0,
        0.0,
        360.0,
        264.0,
        [0.0, 0.0, 16.0, 16.0],
        Fill::Gradient {
            stops: vec![
                GradientStop {
                    position: 0.0,
                    color: 0xFFF3F3F5,
                },
                GradientStop {
                    position: 1.0,
                    color: 0xFFE8E8EC,
                },
            ],
            angle: 90.0,
        },
    ));
    scene.layers.candidate_bar.push(Node::Group(GroupNode {
        children: vec![
            rr(
                0.0,
                0.0,
                360.0,
                44.0,
                [0.0, 0.0, 0.0, 0.0],
                Fill::Color(0xFFFAFAFC),
            ),
            text("啊", 12.0, 8.0, 60.0, 28.0, 16.0, 0xFF1A1A1A),
            text("阿姨", 84.0, 8.0, 60.0, 28.0, 16.0, 0xFF666666),
        ],
        transform: None,
    }));

    // keys：一行三键（键帽 + 文案）
    for (i, label) in ["q", "w", "e"].iter().enumerate() {
        let x = 6.0 + i as f32 * 116.0;
        scene.layers.keys.push(Node::Group(GroupNode {
            children: vec![
                rr(
                    x,
                    50.0,
                    110.0,
                    52.0,
                    [6.0, 6.0, 6.0, 6.0],
                    Fill::Color(0xFFFFFFFF),
                ),
                text(label, x, 62.0, 110.0, 28.0, 22.0, 0xFF1A1A1A),
            ],
            transform: None,
        }));
    }

    // overlays：长按气泡（锚点 w，两项，选中第一项）
    scene.layers.overlays.push(Node::Bubble(BubbleNode {
        rect: Rect {
            x: 122.0,
            y: -8.0,
            w: 96.0,
            h: 52.0,
        },
        anchor_key: "w".into(),
        items: vec![
            BubbleItem {
                rect: Rect {
                    x: 122.0,
                    y: -8.0,
                    w: 96.0,
                    h: 26.0,
                },
                label: "七".into(),
                icon: None,
            },
            BubbleItem {
                rect: Rect {
                    x: 122.0,
                    y: 18.0,
                    w: 96.0,
                    h: 26.0,
                },
                label: "✕".into(),
                icon: None,
            },
        ],
        selected: Some(0),
        opacity: 1.0,
    }));

    // 键语义
    for (i, id) in ["q", "w", "e"].iter().enumerate() {
        let x = 6.0 + i as f32 * 116.0;
        scene.keys.push(KeyMeta {
            key_id: (*id).into(),
            section: "qwerty".into(),
            hit_rect: Rect {
                x,
                y: 50.0,
                w: 110.0,
                h: 52.0,
            },
            gesture_regions: if *id == "w" {
                vec![xime_keyboard_core::HitRegion {
                    slot: xime_keyboard_core::HitSlot::LongPress,
                    rect: Rect {
                        x,
                        y: 50.0,
                        w: 110.0,
                        h: 52.0,
                    },
                }]
            } else {
                Vec::new()
            },
            config_pointer: Some(format!("/keyboard/qwerty/keys/{id}")),
        });
    }

    scene
}

fn assert_golden(name: &str, scene: &KeyboardScene) {
    let json = serde_json::to_string_pretty(scene).unwrap_or_else(|e| panic!("序列化失败: {e}"));
    let path = golden_dir().join(format!("{name}.json"));
    if std::env::var("XIMECGEN_BLESS").is_ok() || !path.exists() {
        std::fs::create_dir_all(golden_dir()).expect("golden 目录");
        std::fs::write(&path, &json).expect("写黄金文件");
    }
    let expected =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(
        expected,
        json,
        "{} 与黄金不一致（XIMECGEN_BLESS=1 重新生成）",
        path.display()
    );
}

#[test]
fn scene_golden() {
    assert_golden("scene_v1", &sample_scene());
}

#[test]
fn content_hash_is_deterministic() {
    let a = sample_scene().content_hash();
    let b = sample_scene().content_hash();
    assert_eq!(a, b, "同输入必须字节级一致");
    // 层哈希同样稳定
    let ha = sample_scene().layer_hashes();
    let hb = sample_scene().layer_hashes();
    assert_eq!(ha, hb);
    // 只有一层不同 → 只有一层哈希不同
    let mut c = sample_scene();
    if let Node::Bubble(bub) = &mut c.layers.overlays[0] {
        bub.items[0].label = "漆".into();
    }
    let hc = c.layer_hashes();
    assert_eq!(hc.background, ha.background);
    assert_eq!(hc.candidate_bar, ha.candidate_bar);
    assert_eq!(hc.keys, ha.keys);
    assert_ne!(hc.overlays, ha.overlays);
    assert_ne!(c.content_hash(), a);
}

#[test]
fn stable_node_ids() {
    let scene = sample_scene();
    assert_eq!(
        scene.node_ids(),
        vec![
            "background/0",
            "candidate_bar/0",
            "candidate_bar/0/0",
            "candidate_bar/0/1",
            "candidate_bar/0/2",
            "keys/0",
            "keys/0/0",
            "keys/0/1",
            "keys/1",
            "keys/1/0",
            "keys/1/1",
            "keys/2",
            "keys/2/0",
            "keys/2/1",
            "overlays/0",
        ]
    );
}

#[test]
fn roundtrip_preserves_scene() {
    let scene = sample_scene();
    let json = scene.to_json().expect("序列化");
    let back: KeyboardScene = serde_json::from_str(&json).expect("反序列化");
    assert_eq!(scene, back);
    assert_eq!(back.content_hash(), scene.content_hash());
}

#[test]
fn schema_version_and_transform_defaults() {
    let scene = sample_scene();
    assert_eq!(scene.schema_version, 1);
    // transform 缺省不序列化（黄金稳定性）
    let json = scene.to_json().unwrap();
    assert!(!json.contains("\"transform\""), "缺省 transform 应跳过");
    // 显式 transform 参与序列化与哈希
    let mut moved = sample_scene();
    if let Node::Group(g) = &mut moved.layers.keys[0] {
        g.transform = Some(Transform {
            offset_x: 0.0,
            offset_y: 1.0,
            scale: 0.96,
        });
    }
    let d: SceneDiff = scene.diff(&moved);
    assert_eq!(d.changed_layers, vec![xime_keyboard_core::LayerId::Keys]);
    assert_eq!(d.changed_nodes, vec!["keys/0".to_owned()]);
}
