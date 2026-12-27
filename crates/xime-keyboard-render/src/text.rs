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
    /// 文件名干（小写）→ 族名：配置 `key_font: "fonts/JellyPop.ttf"` 是
    /// **路径**，整形按族名匹配——载入时登记新增 family，渲染时反查
    /// （TODO 4.3 `PreviewContext.fonts` 族名映射）。
    by_stem: HashMap<String, String>,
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
            by_stem: HashMap::new(),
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

    /// 载入字体文件（路径规则见 `docs/font-policy.md` §2）；新增 family
    /// 按文件名干登记（路径值 → 族名反查表）。
    pub fn load_font_file(&mut self, path: &Path) -> std::io::Result<()> {
        let before: std::collections::HashSet<String> = self.face_families();
        self.fs.db_mut().load_font_file(path)?;
        if let Some(stem) = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .filter(|s| !s.is_empty())
        {
            for name in self.face_families() {
                if !before.contains(&name) {
                    self.by_stem.entry(stem.clone()).or_insert(name);
                }
            }
        }
        self.epoch += 1;
        Ok(())
    }

    /// 当前库内全部族名（载入前后差分用）。
    fn face_families(&self) -> std::collections::HashSet<String> {
        self.fs
            .db()
            .faces()
            .flat_map(|f| f.families.iter())
            .map(|(n, _)| n.clone())
            .collect()
    }

    /// 节点字体字段 → `Family`：族名直用；**路径形**（含 `/` 或字体扩展名）
    /// 按文件名干反查载入时登记的族名，未命中回退原名（cosmic 内部再回退）。
    pub fn family_for(&self, node: Option<&str>) -> Family<'static> {
        let raw = node.map(str::trim).filter(|s| !s.is_empty());
        match raw {
            Some(s) if looks_like_font_path(s) => {
                let stem = Path::new(s)
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                match self.by_stem.get(&stem) {
                    Some(f) => Family::Name(leak_name(f)),
                    None => Family::Name(leak_name(s)),
                }
            }
            Some(s) => Family::Name(leak_name(s)),
            None => Family::SansSerif,
        }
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

/// 路径形判定：含分隔符或以字体扩展名结尾（配置 `key_font` 等按
/// `docs/font-policy.md` §2 为路径写法）。
fn looks_like_font_path(s: &str) -> bool {
    s.contains('/')
        || s.contains('\\')
        || [".ttf", ".otf", ".ttc", ".woff", ".woff2"]
            .iter()
            .any(|e| s.len() > e.len() && s[s.len() - e.len()..].eq_ignore_ascii_case(e))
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

    /// 路径形字体值 → 文件名干反查载入族名（jelly 模板真字体）。
    #[test]
    fn font_path_maps_to_family_by_stem() {
        let mut store = FontStore::new();
        let font = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/xime-layouts/jelly/fonts/JellyPop.ttf");
        store.load_font_file(&font).unwrap();
        // 载入登记：文件名干（小写）→ 真实族名（"Jelly Pop"）
        assert_eq!(
            store.by_stem.get("jellypop").map(String::as_str),
            Some("Jelly Pop")
        );
        // 路径值命中 → Name（非 SansSerif 回退）
        assert!(matches!(
            store.family_for(Some("fonts/JellyPop.ttf")),
            Family::Name(_)
        ));
        // 未命中干 → 原值兜底（仍是 Name）
        assert!(matches!(
            store.family_for(Some("fonts/Missing.ttf")),
            Family::Name(_)
        ));
        // 空/None → SansSerif
        assert!(matches!(store.family_for(None), Family::SansSerif));
        assert!(matches!(store.family_for(Some("  ")), Family::SansSerif));
    }

    #[test]
    fn looks_like_font_path_cases() {
        assert!(looks_like_font_path("fonts/JellyPop.ttf"));
        assert!(looks_like_font_path("rime/fonts/x.otf"));
        assert!(looks_like_font_path("X.TTF"));
        assert!(looks_like_font_path("a\\b.woff2"));
        assert!(!looks_like_font_path("Noto Sans SC"));
        assert!(!looks_like_font_path(".ttf")); // 只有扩展名无干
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
