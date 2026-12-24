//! overlay 独立位图测试（4.2b）：透明底、尺寸随场景、内容等价合成路径。

use xime_keyboard_core::{
    Fill, InteractionFrame, KeyboardScene, Node, OverlayNode, PreviewContext, Rect, RoundedRectNode,
};
use xime_keyboard_render::{render_overlay, render_scene_with, RenderEnv};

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
