//! 共享文本栈（TODO 2.4）：字体库 + 整形（cosmic-text）+ 字形光栅化（SwashCache）
//! + 合成到 tiny-skia Pixmap。
//!
//! 规则：字号/行数/省略/对齐由 core 写入 `TextNode`（`docs/scene-ir.md` §7）；
//! 本模块只按参数整形与光栅化；字形缓存复用 `cosmic_text::SwashCache`
//! 内部 HashMap（宿主可 `evict` 控制上限）。

use std::path::Path;

use std::collections::{HashMap, VecDeque};

use cosmic_text::{Attrs, Buffer, CacheKey, Family, FontSystem, Metrics, Shaping};

/// 工程/捆绑字体库（cosmic-text `FontSystem` 封装）。
#[derive(Debug)]
pub struct FontStore {
    fs: FontSystem,
    /// 载入纪元（每次 load 递增；shaping 缓存随之失效）。
    epoch: u64,
}

impl FontStore {
    /// 字体集纪元（缓存失效判定）。
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
}

impl Default for FontStore {
    fn default() -> Self {
        // 空库起步（不吸系统字体，渲染确定性）；宿主显式加载捆绑/工程字体
        Self {
            fs: FontSystem::new_with_locale_and_db("und".into(), fontdb::Database::new()),
            epoch: 0,
        }
    }
}

impl FontStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// 载入字体字节（工程 `fonts/` 或捆绑字体）；解析失败由 fontdb 容错。
    pub fn load_font_data(&mut self, data: Vec<u8>) {
        self.fs.db_mut().load_font_data(data);
        self.epoch += 1;
    }

    /// 载入字体文件（路径规则见 `docs/font-policy.md` §2）。
    pub fn load_font_file(&mut self, path: &Path) -> std::io::Result<()> {
        self.fs.db_mut().load_font_file(path)?;
        self.epoch += 1;
        Ok(())
    }

    /// 字体族名 → 字体 id（回退链由 cosmic-text 内部处理）。
    pub fn resolve(&self) -> &FontSystem {
        &self.fs
    }

    /// 可变借用（整形入口）。
    pub fn system_mut(&mut self) -> &mut FontSystem {
        &mut self.fs
    }

    /// 是否尚未加载任何字体。
    pub fn is_empty(&mut self) -> bool {
        self.fs.db_mut().faces().next().is_none()
    }

    /// 加载默认字体族：`Family::Name("Noto Sans SC")`；未加载时回退 SansSerif。
    pub fn default_family(node_family: Option<&str>) -> Family<'static> {
        match node_family {
            // 借用转 'static：cosmic-text 内部按名匹配
            Some(f) if !f.is_empty() => Family::Name(leak_name(f)),
            _ => Family::SansSerif,
        }
    }
}

/// 族名常驻（整形按名匹配；场景字体族数量有限，常驻可接受）。
fn leak_name(s: &str) -> &'static str {
    if s.is_empty() {
        return "";
    }
    // 小对象常驻：Box::leak + String 拷贝（构建期一次性）
    Box::leak(s.to_string().into_boxed_str())
}

// ── Shaping 缓存（TODO 2.5；`docs/preview-pipeline.md` §4）──

/// 单字形整形结果（相对文本原点的整数偏移；`CacheKey` 子像素 binning
/// 保证整数平移不换 key，可在任意整数原点直接重扫）。
#[derive(Debug, Clone)]
pub struct ShapedGlyph {
    pub cache_key: CacheKey,
    pub x: i32,
    pub y: i32,
}

/// 一行整形结果。
#[derive(Debug, Clone)]
pub struct ShapedRun {
    pub glyphs: Vec<ShapedGlyph>,
}

/// 整形缓存键（文本 + 排版参数；原点无关，位置在 blit 时叠加）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ShapeKey {
    pub text: String,
    pub family: Option<String>,
    pub size_px: u32,
    pub bold: bool,
    pub align: u8,
    pub wrap: bool,
    pub ellipsize: bool,
    pub max_lines: u8,
    pub w_px: u32,
    pub h_px: u32,
    /// 纵向锚点（y_off 已含在整形内）。
    pub v_align: u8,
}

/// shaping 缓存（真正 LRU：最近使用在尾，超限驱逐最久未用；字体纪元变化整体失效）。
#[derive(Debug, Default)]
pub struct ShapeCache {
    entries: HashMap<ShapeKey, Vec<ShapedRun>>,
    /// 最近使用顺序（尾 = 最近使用）。
    order: VecDeque<ShapeKey>,
    /// 上次快照的字体纪元。
    epoch: u64,
    /// 命中/未命中计数（性能测试与诊断）。
    pub hits: u64,
    pub misses: u64,
}

impl ShapeCache {
    const LIMIT: usize = 512;

    fn touch(&mut self, key: &ShapeKey) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.clone());
    }

    /// 取（自动处理字体纪元；命中刷新 LRU）。
    pub fn get(&mut self, key: &ShapeKey, fonts_epoch: u64) -> Option<&Vec<ShapedRun>> {
        if self.epoch != fonts_epoch {
            self.clear_all(fonts_epoch);
        }
        if self.entries.contains_key(key) {
            self.hits += 1;
            self.touch(key);
            return self.entries.get(key);
        }
        self.misses += 1;
        None
    }

    pub fn insert(&mut self, key: ShapeKey, runs: Vec<ShapedRun>) {
        if !self.entries.contains_key(&key) {
            while self.entries.len() >= Self::LIMIT {
                let Some(oldest) = self.order.pop_front() else {
                    break;
                };
                self.entries.remove(&oldest);
            }
        }
        self.touch(&key);
        self.entries.insert(key, runs);
    }

    pub fn clear_all(&mut self, fonts_epoch: u64) {
        self.entries.clear();
        self.order.clear();
        self.epoch = fonts_epoch;
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// 文本排版参数（core → 渲染器契约中转）。
#[derive(Debug, Clone)]
pub struct TextParams {
    pub family: Option<String>,
    pub size_px: f32,
    pub bold: bool,
}

impl TextParams {
    pub fn to_attrs<'a>(&'a self) -> Attrs<'a> {
        let family = self
            .family
            .as_deref()
            .map(Family::Name)
            .unwrap_or(Family::SansSerif);
        Attrs::new()
            .family(family)
            .weight(cosmic_text::Weight(if self.bold { 700 } else { 400 }))
    }

    pub fn to_metrics(&self) -> Metrics {
        Metrics::new(self.size_px, self.size_px * 1.4)
    }
}

/// 行高倍率（与 Xime 1.4 近似，2.4 真机核对后调整）。
pub const LINE_HEIGHT_FACTOR: f32 = 1.4;

/// 单行文本整形结果（供测试/度量）。
pub fn shape_metrics(
    fs: &mut FontSystem,
    text: &str,
    family: Option<&str>,
    size_px: f32,
    bold: bool,
) -> (f32, f32) {
    let mut buffer = Buffer::new(fs, Metrics::new(size_px, size_px * LINE_HEIGHT_FACTOR));
    buffer.set_size(None, None);
    let attrs = Attrs::new()
        .family(family.map(Family::Name).unwrap_or(Family::SansSerif))
        .weight(cosmic_text::Weight(if bold { 700 } else { 400 }));
    buffer.set_text(text, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(fs, false);
    let mut w = 0.0f32;
    let mut lines = 0usize;
    for run in buffer.layout_runs() {
        lines += 1;
        for g in run.glyphs {
            w = w.max(g.x + g.w);
        }
    }
    (w, lines as f32 * size_px * LINE_HEIGHT_FACTOR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_store_resolves_nothing() {
        let mut store = FontStore::new();
        assert!(store.is_empty());
    }

    #[test]
    fn text_params_contract() {
        let p = TextParams {
            family: Some("Noto Sans SC".into()),
            size_px: 66.0,
            bold: false,
        };
        let m = p.to_metrics();
        assert_eq!(m.font_size, 66.0);
        assert!(m.line_height > m.font_size);
        let _attrs = p.to_attrs();
    }

    #[test]
    fn family_helper() {
        assert!(matches!(
            FontStore::default_family(Some("Noto Sans SC")),
            Family::Name(_)
        ));
        assert!(matches!(FontStore::default_family(None), Family::SansSerif));
    }

    fn key(text: &str) -> ShapeKey {
        ShapeKey {
            text: text.into(),
            family: None,
            size_px: 16,
            bold: false,
            align: 0,
            wrap: false,
            ellipsize: false,
            max_lines: 1,
            w_px: 100,
            h_px: 20,
            v_align: 0,
        }
    }

    #[test]
    fn shape_cache_evicts_least_recently_used() {
        let mut cache = ShapeCache::default();
        for i in 0..ShapeCache::LIMIT {
            cache.insert(key(&i.to_string()), Vec::new());
        }
        assert!(cache.get(&key("0"), 0).is_some());
        cache.insert(key("new"), Vec::new());
        assert_eq!(cache.len(), ShapeCache::LIMIT);
        assert!(cache.get(&key("1"), 0).is_none(), "最久未用应被驱逐");
        assert!(cache.get(&key("0"), 0).is_some(), "刚命中的不应被驱逐");
        assert!(cache.get(&key("new"), 0).is_some());
        assert!(cache.get(&key("0"), 1).is_none());
        assert_eq!(cache.len(), 0);
    }
}
