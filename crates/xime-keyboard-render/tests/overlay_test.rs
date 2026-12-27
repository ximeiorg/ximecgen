//! overlay 独立位图测试（4.2b）：透明底、尺寸随场景、内容等价合成路径。

use xime_keyboard_core::{
    BubbleItem, BubbleNode, Fill, InteractionFrame, KeyboardScene, Node, OverlayNode,
    PreviewContext, Rect, RoundedRectNode,
};
use xime_keyboard_render::{render_overlay, render_overlay_region, render_scene_with, RenderEnv};

fn press_frame() -> InteractionFrame {
    InteractionFrame {
        overlays: vec![Node::Overlay(OverlayNode {
            kind: "press".into(),
            content: vec![Node::RoundedRect(RoundedRectNode {
                rect: Rect {
                    x: 10.0,
                    y: 10.0,
                    w: 40.0,
                    h: 30.0,
                },
                radii: [4.0; 4],
                fill: Fill::Color(0xFF_33_66),
                opacity: 1.0,
                shadow: None,
                rim: None,
                blur_radius: None,
            })],
        })],
        ..Default::default()
    }
}

fn scene() -> KeyboardScene {
    KeyboardScene::new(PreviewContext {
        width_dp: 120.0,
        height_dp: 80.0,
        scale: 2.0,
        ..Default::default()
    })
}

#[test]
fn empty_frame_is_fully_transparent() {
    let mut env = RenderEnv::default();
    let img = render_overlay(&scene(), &InteractionFrame::default(), &mut env);
    assert_eq!(img.dimensions(), (240, 160));
    assert!(img.pixels().all(|p| p[3] == 0));
}

#[test]
fn overlay_matches_composited_scene() {
    let mut env = RenderEnv::default();
    let sc = scene();
    let frame = press_frame();
    let alone = render_overlay(&sc, &frame, &mut env);
    let with = render_scene_with(&sc, Some(&frame), &mut env);
    assert_eq!(alone.dimensions(), with.dimensions());
    // 空场景背景下：overlay 位图像素应与合成路径一致（中心采样）
    for (ax, ay) in [(60, 50), (40, 30), (80, 70)] {
        assert_eq!(
            alone.get_pixel(ax, ay),
            with.get_pixel(ax, ay),
            "pixel ({ax},{ay}) 不一致"
        );
    }
    // overlay 有内容
    assert!(alone.pixels().any(|p| p[3] > 0));
}

#[test]
fn bubble_opacity_scales_alpha() {
    let mut env = RenderEnv::default();
    let sc = scene();
    let bubble = |opacity: f32| InteractionFrame {
        overlays: vec![Node::Bubble(BubbleNode {
            rect: Rect {
                x: 10.0,
                y: 10.0,
                w: 80.0,
                h: 40.0,
            },
            anchor_key: "q".into(),
            items: vec![BubbleItem {
                rect: Rect {
                    x: 10.0,
                    y: 10.0,
                    w: 80.0,
                    h: 40.0,
                },
                label: String::new(),
                icon: None,
            }],
            selected: None,
            opacity,
        })],
        ..Default::default()
    };
    // (40, 22) px = dp (20, 11) 气泡顶部内部（避开下移投影；字体库为空，仅底色可见）
    let full = render_overlay(&sc, &bubble(1.0), &mut env);
    let half = render_overlay(&sc, &bubble(0.5), &mut env);
    let none = render_overlay(&sc, &bubble(0.0), &mut env);
    assert_eq!(full.get_pixel(40, 22)[3], 255);
    let a = half.get_pixel(40, 22)[3];
    assert!((120..=136).contains(&a), "半透明 alpha 约 128，实际 {a}");
    assert_eq!(none.get_pixel(40, 22)[3], 0);
}

#[test]
fn overlay_region_crops_to_node_bounds() {
    let mut env = RenderEnv::default();
    let sc = scene();
    let frame = press_frame();
    let full = render_overlay(&sc, &frame, &mut env);
    let (region, (ox, oy)) =
        render_overlay_region(&sc, &frame.overlays, &mut env).expect("press overlay region");
    // press rect dp (10,10,40,30) × scale 2 → px (20,20,80,60)
    assert_eq!((ox, oy), (20, 20));
    assert_eq!(region.dimensions(), (80, 60));
    // 区域内像素与全幅对应子块一致（含透明边缘）
    for y in 0..region.height() {
        for x in 0..region.width() {
            assert_eq!(
                region.get_pixel(x, y),
                full.get_pixel(ox + x, oy + y),
                "像素 ({x},{y}) 不一致"
            );
        }
    }
    // 空节点集不产生区域
    assert!(render_overlay_region(&sc, &[], &mut env).is_none());
}
