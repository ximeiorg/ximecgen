//! 共享渲染器（计划 §3.2「共享渲染器」、`docs/parity-testing.md`）。
//!
//! `KeyboardScene` → RGBA 位图；所有端（GPUI / Web / 测试）显示同一套像素。
//!
//! 骨架阶段（阶段 2.4 扩展）：
//! - 已支持：逻辑 dp → 设备像素换算、图层遍历、纯色圆角矩形。
//! - 待实现：渐变、图片、文本（cosmic-text/swash）、图标、模糊/阴影、玻璃合成、
//!   层缓存与脏矩形。

use xime_keyboard_core::{Fill, KeyboardScene, Node};

use image::RgbaImage;
use tiny_skia::{FillRule, Pixmap, Transform};
/// dp → 像素（取整）。
fn dp_px(dp: f32, scale: f32) -> u32 {
    (dp * scale).round().max(0.0) as u32
}

/// 把场景光栅化为 RGBA 位图（设备像素尺寸 = 逻辑 dp × scale）。
pub fn render_scene(scene: &KeyboardScene) -> RgbaImage {
    let scale = scene.context.scale;
    let w = dp_px(scene.context.width_dp, scale);
    let h = dp_px(scene.context.height_dp, scale);
    let mut pixmap = Pixmap::new(w.max(1), h.max(1)).expect("pixmap");
    render_nodes(
        &scene.layers.background,
        &scene.layers.candidate_bar,
        &scene.layers.keys,
        &scene.layers.overlays,
        &mut pixmap,
        scale,
    );
    let w = pixmap.width();
    let h = pixmap.height();
    RgbaImage::from_raw(w, h, pixmap.data().to_vec()).expect("dimensions match")
}

fn render_nodes(
    background: &[Node],
    candidate_bar: &[Node],
    keys: &[Node],
    overlays: &[Node],
    pixmap: &mut Pixmap,
    scale: f32,
) {
    for node in background
        .iter()
        .chain(candidate_bar.iter())
        .chain(keys.iter())
        .chain(overlays.iter())
    {
        render_node(node, pixmap, scale);
    }
}

fn render_node(node: &Node, pixmap: &mut Pixmap, scale: f32) {
    if let Node::RoundedRect(rr) = node {
        let x = dp_px(rr.rect.x, scale) as f32;
        let y = dp_px(rr.rect.y, scale) as f32;
        let w = dp_px(rr.rect.w, scale) as f32;
        let h = dp_px(rr.rect.h, scale) as f32;
        let radii = [
            dp_px(rr.radii[0], scale) as f32,
            dp_px(rr.radii[1], scale) as f32,
            dp_px(rr.radii[2], scale) as f32,
            dp_px(rr.radii[3], scale) as f32,
        ];
        let path = rounded_rect_path(x, y, w, h, &radii);
        let paint = match &rr.fill {
            Fill::Color(c) => {
                let mut paint = tiny_skia::Paint::default();
                // 0xRRGGBB 视为不透明；高字节非 0 时为 0xAARRGGBB
                let a_hi = (c >> 24) & 0xFF;
                let a = if a_hi == 0 { 255 } else { a_hi };
                paint.set_color_rgba8(
                    ((c >> 16) & 0xFF) as u8,
                    ((c >> 8) & 0xFF) as u8,
                    (c & 0xFF) as u8,
                    ((a as f32) * rr.opacity).round() as u8,
                );
                paint
            }
            // 阶段 2.4：渐变 / 图片填充
            Fill::Gradient { .. } | Fill::Image { .. } => {
                let mut paint = tiny_skia::Paint::default();
                // 占位（洋红 = 未实现）
                paint.set_color_rgba8(255, 0, 255, (rr.opacity * 255.0).round() as u8);
                paint
            }
        };
        if let Some(path) = path {
            pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
    // 阶段 2.4：Text / Icon / Image / Bubble / Overlay / Group / Clip
}

/// 圆角矩形路径（每角独立圆角，自动夹取到宽高一半）。
fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, radii: &[f32; 4]) -> Option<tiny_skia::Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let r = [
        radii[0].min(w / 2.0).min(h / 2.0).max(0.0),
        radii[1].min(w / 2.0).min(h / 2.0).max(0.0),
        radii[2].min(w / 2.0).min(h / 2.0).max(0.0),
        radii[3].min(w / 2.0).min(h / 2.0).max(0.0),
    ];
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(x + r[0], y);
    pb.line_to(x + w - r[1], y);
    if r[1] > 0.0 {
        pb.quad_to(x + w, y, x + w, y + r[1]);
    } else {
        pb.line_to(x + w, y);
    }
    pb.line_to(x + w, y + h - r[2]);
    if r[2] > 0.0 {
        pb.quad_to(x + w, y + h, x + w - r[2], y + h);
    } else {
        pb.line_to(x + w, y + h);
    }
    pb.line_to(x + r[3], y + h);
    if r[3] > 0.0 {
        pb.quad_to(x, y + h, x, y + h - r[3]);
    } else {
        pb.line_to(x, y + h);
    }
    pb.line_to(x, y + r[0]);
    if r[0] > 0.0 {
        pb.quad_to(x, y, x + r[0], y);
    } else {
        pb.line_to(x, y);
    }
    pb.close();
    pb.finish()
}

/// 供测试/调试：把场景编码为 PNG 字节。
pub fn render_scene_png(scene: &KeyboardScene) -> Vec<u8> {
    let img = render_scene(scene);
    let mut out = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("png encode");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use xime_keyboard_core::{PreviewContext, Rect, RoundedRectNode};

    fn scene_with(rect: Rect, color: u32) -> KeyboardScene {
        let mut scene = KeyboardScene::new(PreviewContext::default());
        scene
            .layers
            .background
            .push(Node::RoundedRect(RoundedRectNode {
                rect,
                radii: [0.0; 4],
                fill: Fill::Color(color),
                opacity: 1.0,
                shadow: None,
                rim: None,
                blur_radius: None,
            }));
        scene
    }

    #[test]
    fn renders_solid_rect() {
        let scene = scene_with(
            Rect {
                x: 0.0,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            0xFF0000,
        );
        let img = render_scene(&scene);
        // 默认上下文 360×640dp × scale 3.0
        assert_eq!(img.width(), 1080);
        assert_eq!(img.height(), 1920);
        let px = img.get_pixel(15, 15); // 矩形内（10dp = 30px）
        assert_eq!(*px, Rgba([255, 0, 0, 255]));
        let outside = img.get_pixel(500, 15); // 矩形外透明
        assert_eq!(outside[3], 0);
    }

    #[test]
    fn deterministic_hash() {
        let a = scene_with(
            Rect {
                x: 0.0,
                y: 0.0,
                w: 5.0,
                h: 5.0,
            },
            0x112233,
        );
        let b = scene_with(
            Rect {
                x: 0.0,
                y: 0.0,
                w: 5.0,
                h: 5.0,
            },
            0x112233,
        );
        assert_eq!(a.content_hash(), b.content_hash());
        let c = scene_with(
            Rect {
                x: 0.0,
                y: 0.0,
                w: 6.0,
                h: 5.0,
            },
            0x112233,
        );
        assert_ne!(a.content_hash(), c.content_hash());
    }
}
