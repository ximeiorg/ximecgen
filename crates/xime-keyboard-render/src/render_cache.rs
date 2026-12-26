//! 静态层缓存与 revision 单飞（TODO 2.5；`docs/preview-pipeline.md` §2/§4）。
//!
//! - [`RenderCache`]：基线四层（background/candidate_bar/keys/overlays）按
//!   `layer_hashes` 命中复用——单键编辑只重光栅化 keys 层中变化的层，
//!   交互帧只追加 overlay 画布；窗口尺寸/缩放变化整体失效。
//! - [`RevisionGate`]：后台任务只保留最新 revision，过期结果丢弃。
//!
//! 粒度说明：v1 按**层**缓存（4 个键、有界）；节点级缓存与脏矩形重绘
//! 在 GPUI 接线（阶段 3）按实测收益决定是否下沉。

use std::collections::HashMap;

use xime_keyboard_core::{InteractionFrame, KeyboardScene, LayerId};

use crate::{composite, raster_nodes, scene_size, RenderEnv, RgbaImage};
use tiny_skia::Pixmap;

/// 层基线缓存 + 统计。
#[derive(Debug, Default)]
pub struct RenderCache {
    /// 层 → (内容哈希, 位图)。
    layers: HashMap<LayerId, (String, RgbaImage)>,
    /// 缓存对应的画布尺寸/缩放/字体纪元（变化即整体失效）。
    size: Option<(u32, u32, f32, u64)>,
    /// 光栅化次数（性能测试）。
    pub rasterized: u64,
    /// 层命中次数。
    pub hits: u64,
}

impl RenderCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// 整体失效（窗口缩放/DPI/配置大改）。
    pub fn invalidate(&mut self) {
        self.layers.clear();
        self.size = None;
    }

    pub fn cached_layers(&self) -> usize {
        self.layers.len()
    }

    /// 缓存渲染：命中层直接合成，miss 层单独光栅化后入库；
    /// 交互帧 overlay 追加合成（不缓存，节点少且每帧变化）。
    pub fn render(
        &mut self,
        scene: &KeyboardScene,
        frame: Option<&InteractionFrame>,
        env: &mut RenderEnv,
    ) -> RgbaImage {
        let (w, h) = scene_size(scene);
        let scale = scene.context.scale;
        // 尺寸/缩放/字体纪元变化 → 整体失效
        let epoch = env.fonts.epoch();
        if self.size != Some((w, h, scale, epoch)) {
            self.invalidate();
        }
        self.size = Some((w, h, scale, epoch));

        let hashes = scene.layer_hashes();
        let hash_of = |id: LayerId| match id {
            LayerId::Background => hashes.background.clone(),
            LayerId::CandidateBar => hashes.candidate_bar.clone(),
            LayerId::Keys => hashes.keys.clone(),
            LayerId::Overlays => hashes.overlays.clone(),
        };

        let mut pixmap = Pixmap::new(w, h).expect("pixmap");
        for id in LayerId::ALL {
            let nodes = scene.layers.get(id);
            if nodes.is_empty() {
                // 空层：不占缓存位
                self.layers.remove(&id);
                continue;
            }
            let hash = hash_of(id);
            let hit = self.layers.get(&id).is_some_and(|(ch, _)| *ch == hash);
            if !hit {
                let img = raster_nodes(nodes, w, h, scale, env);
                self.rasterized += 1;
                self.layers.insert(id, (hash, img));
            } else {
                self.hits += 1;
            }
            let img = self.layers[&id].1.clone();
            let pm = Pixmap::from_vec(
                img.into_raw(),
                tiny_skia::IntSize::from_wh(w, h).expect("size"),
            )
            .expect("layer pixmap");
            composite(&mut pixmap, &pm, 0, 0);
        }

        // 交互帧 overlay（按压/气泡/滑动提示）
        if let Some(frame) = frame {
            if !frame.overlays.is_empty() {
                let ov = raster_nodes(&frame.overlays, w, h, scale, env);
                if let Some(pm) = Pixmap::from_vec(
                    ov.into_raw(),
                    tiny_skia::IntSize::from_wh(w, h).expect("size"),
                ) {
                    composite(&mut pixmap, &pm, 0, 0);
                }
            }
        }
        env.evict_glyphs_if_over(4096);
        RgbaImage::from_raw(pixmap.width(), pixmap.height(), pixmap.data().to_vec())
            .expect("dimensions match")
    }
}

/// Revision 单飞（§2）：`submit` 登记最新任务号；完成后 `accept` 判定保留。
#[derive(Debug, Default, Clone, Copy)]
pub struct RevisionGate {
    latest: u64,
}

impl RevisionGate {
    pub fn new() -> Self {
        Self::default()
    }

    /// 登记新任务 revision（单调语义由调用方保证；乱序提交取 max）。
    pub fn submit(&mut self, revision: u64) {
        self.latest = self.latest.max(revision);
    }

    /// 结果是否仍当前（未过期）。
    pub fn is_current(&self, revision: u64) -> bool {
        revision >= self.latest
    }

    /// 消费结果：当前 → `Some(revision)`；过期 → `None`（丢弃）。
    pub fn accept(&self, revision: u64) -> Option<u64> {
        self.is_current(revision).then_some(revision)
    }

    /// 最新任务号。
    pub fn latest(&self) -> u64 {
        self.latest
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xime_keyboard_core::{
        Fill, GroupNode, Node, PreviewContext, Rect, RoundedRectNode, Transform,
    };

    fn base_scene() -> KeyboardScene {
        let mut scene = KeyboardScene::new(PreviewContext::default());
        scene
            .layers
            .background
            .push(Node::RoundedRect(RoundedRectNode {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 360.0,
                    h: 640.0,
                },
                radii: [0.0; 4],
                fill: Fill::Color(0xFF11_2233),
                opacity: 1.0,
                shadow: None,
                rim: None,
                blur_radius: None,
            }));
        scene
    }

    fn marker_scene(offset_x: f32) -> KeyboardScene {
        let mut scene = base_scene();
        scene.layers.keys.push(Node::Group(GroupNode {
            children: vec![Node::RoundedRect(RoundedRectNode {
                rect: Rect {
                    x: offset_x,
                    y: 100.0,
                    w: 30.0,
                    h: 40.0,
                },
                radii: [4.0; 4],
                fill: Fill::Color(0xFF00_FF00),
                opacity: 1.0,
                shadow: None,
                rim: None,
                blur_radius: None,
            })],
            transform: Some(Transform {
                offset_x: 0.0,
                offset_y: 0.0,
                scale: 1.0,
            }),
        }));
        scene
    }

    #[test]
    fn cache_reuse_and_single_layer_reraster() {
        let mut cache = RenderCache::new();
        let mut env = RenderEnv::default();
        let scene = base_scene();

        let a = cache.render(&scene, None, &mut env);
        assert_eq!(cache.rasterized, 1, "首渲只光栅化非空层");
        assert_eq!(cache.cached_layers(), 1);

        // 同场景 → 全命中
        let b = cache.render(&scene, None, &mut env);
        assert_eq!(b.as_raw(), a.as_raw());
        assert_eq!(cache.rasterized, 1);
        assert_eq!(cache.hits, 1);

        // keys 层变化 → 只重光栅化 keys（background 仍命中）
        let changed = marker_scene(50.0);
        let hits0 = cache.hits;
        let c = cache.render(&changed, None, &mut env);
        assert_eq!(cache.rasterized, 2);
        assert!(cache.hits > hits0);
        // 绿块可见（x=50dp × 3 = 150px）
        assert_eq!(c.get_pixel(160, 330)[1], 255);

        // 尺寸变化 → 整体失效（两个非空层全重光栅化：2 + 2）
        let mut resized = marker_scene(50.0);
        resized.context.scale = 2.0;
        cache.render(&resized, None, &mut env);
        assert_eq!(cache.rasterized, 4);
    }

    #[test]
    fn frame_overlay_appended() {
        let mut cache = RenderCache::new();
        let mut env = RenderEnv::default();
        let scene = base_scene();
        let frame = InteractionFrame {
            overlays: vec![Node::RoundedRect(RoundedRectNode {
                rect: Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 10.0,
                    h: 10.0,
                },
                radii: [0.0; 4],
                fill: Fill::Color(0xFFFF_0000),
                opacity: 0.5,
                shadow: None,
                rim: None,
                blur_radius: None,
            })],
            ..Default::default()
        };
        let plain = cache.render(&scene, None, &mut env);
        let with_frame = cache.render(&scene, Some(&frame), &mut env);
        assert_ne!(plain.as_raw(), with_frame.as_raw());
        // overlay 帧不占层缓存
        assert_eq!(cache.cached_layers(), 1);
    }

    #[test]
    fn revision_gate_semantics() {
        let mut gate = RevisionGate::new();
        gate.submit(1);
        assert!(gate.is_current(1));
        gate.submit(5);
        assert!(!gate.is_current(1), "过期结果");
        assert!(gate.is_current(5));
        assert!(gate.is_current(6), "更新任务在途也接受已完成 6");
        assert_eq!(gate.accept(5), Some(5));
        assert_eq!(gate.accept(2), None);
        // 乱序提交取 max
        gate.submit(3);
        assert_eq!(gate.latest(), 5);
    }
}
