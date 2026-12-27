//! 资源图片缓存（`themes/` 背景图、键面图；`Fill::Image` / `Node::Image`）。
//!
//! 宿主侧注入字节（WASM）或按根目录懒加载（桌面/CLI）；缺失记录避免重复 IO。

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use image::RgbaImage;

use crate::nine_patch::DecodedKeyBg;

/// 图片缓存上限（LRU 驱逐）。
pub const IMAGE_CACHE_LIMIT: usize = 24;

#[derive(Debug, Default)]
pub struct ImageCache {
    root: Option<PathBuf>,
    map: HashMap<String, RgbaImage>,
    /// 最近使用顺序（尾 = 最近）。
    order: VecDeque<String>,
    missing: std::collections::HashSet<String>,
    /// 键帽背景图解码缓存（Q-37：九宫格 + 蒙版；LRU 同限）。
    key_bg: HashMap<String, Arc<DecodedKeyBg>>,
    key_bg_order: VecDeque<String>,
    key_bg_missing: std::collections::HashSet<String>,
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

    /// 设置/切换资源根（清空已有缓存与 missing 记录）。
    pub fn set_root(&mut self, root: impl Into<PathBuf>) {
        self.root = Some(root.into());
        self.map.clear();
        self.order.clear();
        self.missing.clear();
        self.key_bg.clear();
        self.key_bg_order.clear();
        self.key_bg_missing.clear();
    }

    fn touch(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.to_string());
    }

    fn evict_if_needed(&mut self) {
        while self.map.len() > IMAGE_CACHE_LIMIT {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.map.remove(&oldest);
        }
    }

    /// 预注入字节（WASM / 测试）。
    pub fn insert(&mut self, src: &str, img: RgbaImage) {
        self.map.insert(src.to_string(), img);
        self.touch(src);
        self.evict_if_needed();
    }

    /// 取图（懒加载：`root/src`；缺 `root` 只查预注入）。
    pub fn get(&mut self, src: &str) -> Option<&RgbaImage> {
        if !self.map.contains_key(src) && !self.missing.contains(src) {
            if let Some(root) = &self.root {
                let Some(path) = join_safe(root, src) else {
                    self.missing.insert(src.to_string());
                    return None;
                };
                match load_rgba(&path) {
                    Some(img) => {
                        self.map.insert(src.to_string(), img);
                        self.touch(src);
                        self.evict_if_needed();
                    }
                    None => {
                        self.missing.insert(src.to_string());
                    }
                }
            }
        }
        if self.map.contains_key(src) {
            self.touch(src);
        }
        self.map.get(src)
    }

    /// 键帽背景图（懒解码：九宫格解析 + 填充/阴影蒙版；`.9.png` 按扩展名判定）。
    /// 返回 Arc：调用方持解码结果时仍可 `&mut self` 绘制（免借用冲突）。
    pub fn get_key_bg(&mut self, src: &str) -> Option<Arc<DecodedKeyBg>> {
        if !self.key_bg.contains_key(src) && !self.key_bg_missing.contains(src) {
            let Some(root) = &self.root else {
                return None;
            };
            let Some(path) = join_safe(root, src) else {
                self.key_bg_missing.insert(src.to_string());
                return None;
            };
            let is_nine = src.to_ascii_lowercase().ends_with(".9.png");
            let decoded =
                load_rgba(&path).and_then(|img| crate::nine_patch::decode_key_bg(&img, is_nine));
            match decoded {
                Some(d) => {
                    self.key_bg.insert(src.to_string(), Arc::new(d));
                    self.key_bg_order.push_back(src.to_string());
                    while self.key_bg.len() > IMAGE_CACHE_LIMIT {
                        if let Some(oldest) = self.key_bg_order.pop_front() {
                            self.key_bg.remove(&oldest);
                        }
                    }
                }
                None => {
                    self.key_bg_missing.insert(src.to_string());
                }
            }
        }
        if self.key_bg.contains_key(src) {
            if let Some(pos) = self.key_bg_order.iter().position(|k| k == src) {
                self.key_bg_order.remove(pos);
            }
            self.key_bg_order.push_back(src.to_string());
        }
        self.key_bg.get(src).cloned()
    }

    /// 缓存条数（测试/诊断）。
    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// 按扩展名加载：`.svg` 走 resvg 光栅化，其余交给 image crate。
fn load_rgba(path: &Path) -> Option<RgbaImage> {
    let is_svg = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if is_svg {
        let bytes = std::fs::read(path).ok()?;
        return crate::svg::rasterize_svg(&bytes);
    }
    image::open(path).ok().map(|img| img.to_rgba8())
}

/// 防穿越拼接：拒绝绝对路径、反斜杠、空段、`.`/`..`（返回 None）。
fn join_safe(root: &Path, src: &str) -> Option<PathBuf> {
    if src.is_empty() || src.starts_with('/') || src.contains('\\') {
        return None;
    }
    let mut cur = root.to_path_buf();
    for seg in src.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return None;
        }
        cur.push(seg);
    }
    Some(cur)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_safe_blocks_escape() {
        let root = Path::new("/proj");
        assert_eq!(
            join_safe(root, "themes/a.png"),
            Some(PathBuf::from("/proj/themes/a.png"))
        );
        assert_eq!(join_safe(root, "../evil.png"), None);
        assert_eq!(join_safe(root, "a/../../evil.png"), None);
        assert_eq!(join_safe(root, "/etc/passwd"), None);
        assert_eq!(join_safe(root, "themes\\..\\evil.png"), None);
    }

    #[test]
    fn missing_recorded() {
        let mut c = ImageCache::with_root("/nonexistent-xyz");
        assert!(c.get("nope.png").is_none());
        assert!(c.missing.contains("nope.png"));
    }

    #[test]
    fn svg_loaded_via_resvg() {
        let dir = std::env::temp_dir().join("ximecgen-svg-cache-test");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("icon.svg"),
            br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><rect width="24" height="24" fill="#3F8FDB"/></svg>"##,
        )
        .unwrap();
        let mut c = ImageCache::with_root(&dir);
        let img = c.get("icon.svg").expect("svg 经 resvg 加载");
        assert_eq!(img.width(), 96);
        assert_eq!(img.get_pixel(48, 48).0[2], 0xDB);
    }
}
