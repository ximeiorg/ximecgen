//! 场景差值 / 失效范围（TODO 2.1、`docs/preview-pipeline.md` §3）。
//!
//! 两次场景（同构建管线的相邻 revision）对比输出：哪些层变了、最上层
//! 差异节点稳定 ID、哪些键语义（命中矩形/元数据）变了。供渲染缓存
//! 与实时预览失效范围消费；配置路径 → 编辑动作的映射表在阶段 2.5。

use serde::{Deserialize, Serialize};

use crate::ir::{KeyboardScene, LayerId, Node, NodePath};

/// 差值结果（字段按固定顺序输出，保证确定性）。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SceneDiff {
    /// 上下文变化（设备 / 明暗 / 方案 / 候选栏等）。
    pub context_changed: bool,
    /// 目标版本变化。
    pub target_version_changed: bool,
    /// 内容有变化的层（固定 z-order 顺序）。
    pub changed_layers: Vec<LayerId>,
    /// 变化的节点稳定 ID（下降到最深层；容器整体增删记容器路径）。
    pub changed_nodes: Vec<String>,
    /// 语义变化的键（按 key_id 对齐；新增/删除/命中或元数据变化）。
    pub changed_keys: Vec<String>,
}

impl SceneDiff {
    pub fn is_empty(&self) -> bool {
        !self.context_changed
            && !self.target_version_changed
            && self.changed_layers.is_empty()
            && self.changed_nodes.is_empty()
            && self.changed_keys.is_empty()
    }
}

impl KeyboardScene {
    /// 与 `other` 对比（语义上 `self` = 旧、`other` = 新）。
    pub fn diff(&self, other: &KeyboardScene) -> SceneDiff {
        let mut changed_nodes = Vec::new();
        let mut changed_layers = Vec::new();
        for layer in LayerId::ALL {
            let a = self.layers.get(layer);
            let b = other.layers.get(layer);
            let mut changed = false;
            let mut path = NodePath {
                layer,
                indices: Vec::new(),
            };
            diff_slice(a, b, &mut path, &mut changed, &mut changed_nodes);
            if changed {
                changed_layers.push(layer);
            }
        }

        SceneDiff {
            context_changed: self.context != other.context,
            target_version_changed: self.target_version != other.target_version,
            changed_layers,
            changed_nodes,
            changed_keys: diff_keys(&self.keys, &other.keys),
        }
    }
}

fn diff_slice(
    a: &[Node],
    b: &[Node],
    path: &mut NodePath,
    changed: &mut bool,
    out: &mut Vec<String>,
) {
    let n = a.len().min(b.len());
    for i in 0..n {
        if a[i].content_hash() != b[i].content_hash() {
            *changed = true;
            path.indices.push(i);
            diff_node(&a[i], &b[i], path, out);
            path.indices.pop();
        }
    }
    // 增删节点：记最上层差异位置。
    if a.len() != b.len() {
        *changed = true;
        path.indices.push(n);
        out.push(path.as_id());
        path.indices.pop();
    }
}

/// 下降到最深层：双方都是容器且子节点数一致时逐子节点递归；
/// 子节点全同（差异在节点自身字段，如 Group transform）或结构不一致
/// 时记当前路径。
fn diff_node(a: &Node, b: &Node, path: &mut NodePath, out: &mut Vec<String>) {
    let (ac, bc) = (a.children(), b.children());
    if !ac.is_empty() && ac.len() == bc.len() {
        let mut found = false;
        for (i, (x, y)) in ac.iter().zip(bc).enumerate() {
            if x.content_hash() != y.content_hash() {
                found = true;
                path.indices.push(i);
                diff_node(x, y, path, out);
                path.indices.pop();
            }
        }
        if !found {
            out.push(path.as_id());
        }
    } else {
        out.push(path.as_id());
    }
}

/// 键语义差值：按 key_id 对齐比较（顺序变化不算语义变化）。
fn diff_keys(a: &[crate::ir::KeyMeta], b: &[crate::ir::KeyMeta]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut ids_a: Vec<&str> = a.iter().map(|k| k.key_id.as_str()).collect();
    let mut ids_b: Vec<&str> = b.iter().map(|k| k.key_id.as_str()).collect();
    ids_a.sort_unstable();
    ids_b.sort_unstable();
    for id in ids_a.iter().chain(ids_b.iter()) {
        let ka = a.iter().find(|k| k.key_id.as_str() == *id);
        let kb = b.iter().find(|k| k.key_id.as_str() == *id);
        match (ka, kb) {
            (Some(x), Some(y)) => {
                if x != y {
                    out.push((*id).to_owned());
                }
            }
            _ => out.push((*id).to_owned()),
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::PreviewContext;
    use crate::ir::{Fill, GroupNode, Rect, RoundedRectNode};

    fn rr(x: f32, color: u32) -> Node {
        Node::RoundedRect(RoundedRectNode {
            rect: Rect {
                x,
                y: 0.0,
                w: 10.0,
                h: 10.0,
            },
            radii: [2.0; 4],
            fill: Fill::Color(color),
            opacity: 1.0,
            shadow: None,
            rim: None,
            blur_radius: None,
        })
    }

    fn scene() -> KeyboardScene {
        let mut s = KeyboardScene::new(PreviewContext::default());
        s.layers.background.push(rr(0.0, 0xFFFFFF));
        let mut g = GroupNode {
            children: vec![rr(0.0, 0x111111), rr(20.0, 0x222222)],
            transform: None,
        };
        let _ = &mut g;
        s.layers.keys.push(Node::Group(g));
        s.layers.keys.push(rr(40.0, 0x333333));
        s
    }

    #[test]
    fn identical_scenes_have_empty_diff() {
        let d = scene().diff(&scene());
        assert!(d.is_empty(), "{d:?}");
    }

    #[test]
    fn leaf_change_records_deep_path() {
        let mut b = scene();
        // keys 层第 0 个节点（Group）的第 1 个子节点改色。
        if let Node::Group(g) = &mut b.layers.keys[0] {
            if let Node::RoundedRect(rr) = &mut g.children[1] {
                rr.fill = Fill::Color(0xEEEEEE);
            }
        }
        let d = scene().diff(&b);
        assert_eq!(d.changed_layers, vec![LayerId::Keys]);
        assert_eq!(d.changed_nodes, vec!["keys/0/1".to_owned()]);
        assert!(!d.context_changed);
        assert!(d.changed_keys.is_empty());
    }

    #[test]
    fn added_node_records_position() {
        let mut b = scene();
        b.layers.overlays.push(rr(0.0, 0x000000));
        let d = scene().diff(&b);
        assert_eq!(d.changed_layers, vec![LayerId::Overlays]);
        assert_eq!(d.changed_nodes, vec!["overlays/0".to_owned()]);
    }

    #[test]
    fn context_and_target_version_changes() {
        let mut b = scene();
        b.context.is_ascii = true;
        b.target_version = Some("3.7.2".into());
        let d = scene().diff(&b);
        assert!(d.context_changed);
        assert!(d.target_version_changed);
        assert!(d.changed_layers.is_empty());
        assert!(d.changed_nodes.is_empty());
    }

    #[test]
    fn key_meta_change_reported_by_id() {
        use crate::ir::{KeyMeta, Rect as R};
        let mut b = scene();
        b.keys.push(KeyMeta {
            key_id: "q".into(),
            section: "qwerty".into(),
            hit_rect: R {
                x: 0.0,
                y: 50.0,
                w: 30.0,
                h: 50.0,
            },
            gesture_regions: Vec::new(),
            config_pointer: None,
        });
        b.keys.push(KeyMeta {
            key_id: "w".into(),
            section: "qwerty".into(),
            hit_rect: R {
                x: 30.0,
                y: 50.0,
                w: 30.0,
                h: 50.0,
            },
            gesture_regions: Vec::new(),
            config_pointer: None,
        });
        let d = scene().diff(&b);
        assert_eq!(d.changed_keys, vec!["q".to_owned(), "w".to_owned()]);
    }
}
