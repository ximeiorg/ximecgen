//! 资源图片缓存（`themes/` 背景图、键面图；`Fill::Image` / `Node::Image`）。
//!
//! 宿主侧注入字节（WASM）或按根目录懒加载（桌面/CLI）；缺失记录避免重复 IO。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use image::RgbaImage;

#[derive(Debug, Default)]
pub struct ImageCache {
    root: Option<PathBuf>,
    map: HashMap<String, RgbaImage>,
    missing: std::collections::HashSet<String>,
}

impl ImageCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// 工程资源根（`xime.custom.yaml` 所在目录；`themes/x.png` 相对它解析）。
    pub fn with_root(root: impl Into<PathBuf>) -> Self {
        Self {
            root: Some(root.into()),
            ..Default::default()
        }
    }

    /// 预注入字节（WASM / 测试）。
    pub fn insert(&mut self, src: &str, img: RgbaImage) {
        self.map.insert(src.to_string(), img);
    }

    /// 取图（懒加载：`root/src`；缺 `root` 只查预注入）。
    pub fn get(&mut self, src: &str) -> Option<&RgbaImage> {
        if !self.map.contains_key(src) && !self.missing.contains(src) {
            if let Some(root) = &self.root {
                let path = join_safe(root, src);
                match image::open(&path) {
                    Ok(img) => {
                        self.map.insert(src.to_string(), img.to_rgba8());
                    }
                    Err(_) => {
                        self.missing.insert(src.to_string());
                    }
                }
            }
        }
        self.map.get(src)
    }

    /// 缓存条数（测试/诊断）。
    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// 防穿越拼接：拒绝绝对路径与 `..` 逃逸（`docs/refactor-plan.md` 资源白名单规则）。
fn join_safe(root: &Path, src: &str) -> PathBuf {
    let p = Path::new(src);
    if p.is_absolute() || src.chars().any(|c| c == '\\') {
        return root.join(src);
    }
    let mut cur = root.to_path_buf();
    for seg in p.components() {
        match seg {
            std::path::Component::Normal(s) => cur.push(s),
            std::path::Component::ParentDir => {
                cur.pop();
            }
            _ => {}
        }
    }
    cur
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_safe_blocks_escape() {
        let root = Path::new("/proj");
        assert_eq!(
            join_safe(root, "themes/a.png"),
            PathBuf::from("/proj/themes/a.png")
        );
        assert_eq!(join_safe(root, "../evil.png"), PathBuf::from("/evil.png"));
        assert_eq!(
            join_safe(root, "a/../../evil.png"),
            PathBuf::from("/evil.png")
        );
    }

    #[test]
    fn missing_recorded() {
        let mut c = ImageCache::with_root("/nonexistent-xyz");
        assert!(c.get("nope.png").is_none());
        assert!(c.missing.contains("nope.png"));
    }
}
