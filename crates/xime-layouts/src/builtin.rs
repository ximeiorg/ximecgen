//! 内置模板库（TODO 3.1；计划 §3.3.1）。
//!
//! `fixtures/xime-layouts/` 快照（上游 Xime-layouts commit 7712351，GPL-3.0）随
//! crate 编译内嵌（`include_dir!`，桌面/Web 离线可用）；索引元数据（标题/风格标签/
//! 主色）为静态表，键盘覆盖范围/最低版本从各模板 yaml 推导。

use std::sync::OnceLock;

use include_dir::{include_dir, Dir};
use serde_json::Value;

use crate::{Template, TemplateSource, BUILTIN_LICENSE, DEFAULT_SOURCE_COMMIT};

/// 内嵌快照（模板目录 + MANIFEST.json + SOURCE.json）。
static SNAPSHOT: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../../fixtures/xime-layouts");

/// 索引元数据（上游 README 表格 + 模板头部注释）。
struct Meta {
    id: &'static str,
    title: &'static str,
    description: &'static str,
    tags: &'static [&'static str],
    /// 主色（0xRRGGBB，卡片展示；玻璃/内置主题无主色）。
    primary_color: Option<u32>,
}

const META: &[Meta] = &[
    Meta {
        id: "adcd",
        title: "字母顺序 26 键",
        description: "abcdef… 字母顺序 26 键布局；含平板变体；上滑数字跟随字母位置",
        tags: &["布局", "26 键", "平板"],
        primary_color: None,
    },
    Meta {
        id: "colorful",
        title: "彩色斜向彩虹",
        description: "十种颜色沿斜向色带铺开（q-a-z / w-s-x / e-d-c…）；亮暗两套配色与配套文字色",
        tags: &["配色", "26 键", "九键", "笔画", "手写"],
        primary_color: Some(0xFF8A80),
    },
    Meta {
        id: "comma_period",
        title: "逗号 / 句号分列",
        description: "控制行改为 ?123 ， 空格 。 地球 回车；逗号在空格左、句号在空格右（中英各一套）",
        tags: &["布局", "26 键"],
        primary_color: None,
    },
    Meta {
        id: "fcitx5",
        title: "Fcitx5 for Android",
        description: "alt 行 1-0 / @*+-=/ #() / ':\"?!~`；5 列数字小键盘；6 套主题（来自 ThemePreset.kt）",
        tags: &["主题", "布局", "26 键"],
        primary_color: Some(0x4285F4),
    },
    Meta {
        id: "christmas",
        title: "圣诞颂",
        description: "奶油白键帽 + 圣诞红强调，亮暗双套渐变底板；逗号与句号分离、回车键显示圣诞树",
        tags: &["配色", "26 键", "九键", "笔画", "手写"],
        primary_color: Some(0xC40123),
    },
    Meta {
        id: "frizon",
        title: "FRIZON 几何科技",
        description: "简洁几何科技风：九宫格键帽背景图 + 渐变底板 + 蓝主色；亮暗双套",
        tags: &["主题", "26 键", "九键", "笔画", "手写", "九宫格"],
        primary_color: Some(0x2563EB),
    },
    Meta {
        id: "flypy",
        title: "小鹤双拼助记",
        description: "26 键 compact；下滑直接显示小鹤韵母（iu / ei / …）",
        tags: &["手势", "26 键"],
        primary_color: None,
    },
    Meta {
        id: "gboard",
        title: "Gboard",
        description: "几何按实机截图换算；?123 与换行圆键；7 套 Gboard 主题（APK 配色表）",
        tags: &["主题", "26 键", "九键"],
        primary_color: Some(0x4DB6AC),
    },
    Meta {
        id: "goat",
        title: "羊年新春",
        description: "2027 丁未羊年春节主题：朱砂红 / 青草羊年两套配色，各带底板图 + 九宫格键帽背景图；亮暗双套",
        tags: &["主题", "26 键", "九键", "笔画", "手写", "九宫格"],
        primary_color: Some(0xC6282E),
    },
    Meta {
        id: "jelly",
        title: "果冻软糖",
        description: "厚描边果冻键帽 + 柔光内晕 + 粉彩柔焦底板；18 工具栏图标 + 7 个按键图标 + JellyPop 圆体字；亮暗双套",
        tags: &["主题", "26 键", "九键", "笔画", "手写", "九宫格", "字体", "图标"],
        primary_color: Some(0xE08A72),
    },
    Meta {
        id: "liquidglass",
        title: "液态玻璃",
        description: "半透明底板（alpha 58）+ 窗口模糊 80 + 玻璃键帽 rim 高光；亮暗双套",
        tags: &["玻璃", "26 键", "九键"],
        primary_color: None,
    },
    Meta {
        id: "liquidglass-round",
        title: "液态玻璃 · 圆角",
        description: "同 liquidglass，键盘顶部两角圆角（corner_radius 24dp）",
        tags: &["玻璃", "布局"],
        primary_color: None,
    },
    Meta {
        id: "modernia",
        title: "翡翠摩登",
        description: "装饰艺术绿金主题：底板背景图 + 九宫格键帽背景图；Modernia 装饰艺术字体；亮暗双套",
        tags: &["主题", "26 键", "九键", "笔画", "手写", "九宫格", "字体"],
        primary_color: Some(0x0F5B4F),
    },
    Meta {
        id: "msdouble",
        title: "第二行加「；」",
        description: "第二行 10 键（多一个「；」）；下滑显示五笔字根",
        tags: &["布局", "26 键"],
        primary_color: Some(0x8F73E2),
    },
    Meta {
        id: "newyear",
        title: "元旦 2027",
        description: "红金新年主题：底板背景图 + 键帽九宫格背景图（四角梅花）+「2027」像素灯笼 logo + 18 个新年工具栏图标；亮暗双套",
        tags: &["主题", "26 键", "九键", "笔画", "手写"],
        primary_color: Some(0xC62828),
    },
    Meta {
        id: "no_bubble",
        title: "无气泡",
        description: "关掉按压缩放气泡与上/下滑内容气泡；长按气泡保留",
        tags: &["手势", "全键盘"],
        primary_color: None,
    },
    Meta {
        id: "number_rows",
        title: "顶部数字行",
        description: "5 行布局；最上面一行 1-0 点按上屏、长按出符号",
        tags: &["布局", "26 键"],
        primary_color: None,
    },
    Meta {
        id: "pixel",
        title: "像素街机",
        description: "8-bit 复古：单色像素 SVG 候选栏 logo/工具栏图标与功能键图标（随主题色着色），随包附 Fusion Pixel 字体子集（OFL-1.1）；亮暖纸/暗深蓝双套",
        tags: &["主题", "26 键", "字体", "九键", "笔画", "手写"],
        primary_color: Some(0xD9480F),
    },
    Meta {
        id: "piano",
        title: "钢琴键盘",
        description: "26 字母键按 C4–C#6 半音阶配钢琴音（33 个 OGG）；白键象牙白、黑键深色；亮枫木/深胡桃双套",
        tags: &["音效", "主题", "26 键", "九键"],
        primary_color: Some(0xC79A5B),
    },
    Meta {
        id: "pudding",
        title: "焦糖布丁",
        description: "暖奶茶色胶囊键帽 + 焦糖 space 字标空格键；18 工具栏图标 + 7 个按键图标 + PuddingPop 双字体；亮暗双套",
        tags: &["主题", "26 键", "九键", "笔画", "手写", "字体", "图标"],
        primary_color: Some(0xC08558),
    },
    Meta {
        id: "snow",
        title: "初雪",
        description: "冬天下雪主题：上沿自然积雪 + 屋檐式积雪键帽（普通键 / 功能键两套雪形，功能键专用键帽图）；四菱形雪帽 logo；亮暗双套",
        tags: &["主题", "26 键", "九键", "笔画", "手写", "九宫格"],
        primary_color: Some(0x3F8FDB),
    },
    Meta {
        id: "sougou",
        title: "搜狗输入法",
        description: "亮色按截图实测；搜狗橙/搜狗蓝两套主题",
        tags: &["主题", "26 键"],
        primary_color: Some(0xFB6D12),
    },
    Meta {
        id: "stitch",
        title: "十字绣",
        description: "亚麻绣布十字绣风：底板背景图 + 九宫格键帽背景图；HovdenStitch 绣线字体；亮暗双套",
        tags: &["主题", "26 键", "九键", "笔画", "手写", "九宫格", "字体"],
        primary_color: Some(0xA84338),
    },
    Meta {
        id: "versa",
        title: "VERSA",
        description: "黄黑复古工业风：黄底板 + 九宫格键帽背景图 + 粗体几何 Versa 字体；亮暗双套",
        tags: &["主题", "26 键", "九键", "笔画", "手写", "九宫格", "字体"],
        primary_color: Some(0xD84315),
    },
    Meta {
        id: "wetype",
        title: "微信输入法",
        description: "微信绿；亮/暗双套配色全键盘",
        tags: &["主题", "26 键", "九键"],
        primary_color: Some(0x07C160),
    },
    Meta {
        id: "wind",
        title: "清风",
        description: "Facon 风感主题：底板背景图 + 九宫格键帽背景图；亮暗双套",
        tags: &["主题", "26 键", "九键", "笔画", "手写", "九宫格", "字体"],
        primary_color: Some(0x0E8FA3),
    },
    Meta {
        id: "wubi_compact",
        title: "五笔紧凑",
        description: "26 键 compact；下滑显示五笔字根；键帽留白更紧",
        tags: &["布局", "26 键"],
        primary_color: None,
    },
];

/// 内置库（进程级单例：索引 + 快照访问）。
#[derive(Debug)]
pub struct BuiltinLibrary {
    pub templates: Vec<Template>,
    /// 上游来源 commit（GPL-3.0 归属）。
    pub source_commit: String,
    pub license: String,
}

impl BuiltinLibrary {
    pub fn get(&self, id: &str) -> Option<&Template> {
        self.templates.iter().find(|t| t.id == id)
    }

    /// 快照内文件（相对路径，含 MANIFEST/SOURCE）。
    pub fn file_bytes(&self, rel: &str) -> Option<&'static [u8]> {
        SNAPSHOT.get_file(rel).map(|f| f.contents())
    }

    pub fn config_text(&self, t: &Template) -> Option<&'static str> {
        self.file_bytes(&t.config_path)
            .and_then(|b| std::str::from_utf8(b).ok())
    }

    /// 模板 custom 解析为 Value。
    pub fn config_value(&self, t: &Template) -> Option<Value> {
        self.config_text(t)
            .and_then(|text| xime_config_core::parser::yaml_to_value(text).ok())
    }

    /// 清单校验：MANIFEST.json 记录 vs 快照实际（缺文件/尺寸/sha256）。
    pub fn verify_manifest(&self) -> Vec<String> {
        let Some(manifest) = self.file_bytes("MANIFEST.json") else {
            return vec!["MANIFEST.json 缺失".into()];
        };
        let Ok(value) = serde_json::from_slice::<Value>(manifest) else {
            return vec!["MANIFEST.json 解析失败".into()];
        };
        let mut errors = Vec::new();
        let Some(files) = value["files"].as_object() else {
            return vec!["MANIFEST.json 无 files 记录".into()];
        };
        for (path, entry) in files {
            let want_bytes = entry["bytes"].as_u64().unwrap_or(0);
            let want_sha = entry["sha256"].as_str().unwrap_or("");
            let Some(contents) = self.file_bytes(path) else {
                errors.push(format!("{path}: 快照缺失"));
                continue;
            };
            if contents.len() as u64 != want_bytes {
                errors.push(format!(
                    "{path}: 尺寸 {} ≠ 记录 {want_bytes}",
                    contents.len()
                ));
                continue;
            }
            if sha256_hex(contents) != want_sha {
                errors.push(format!("{path}: sha256 不匹配"));
            }
        }
        errors
    }
}

/// 内置库单例（快照编译期内嵌，索引首用构建）。
pub fn builtin_library() -> &'static BuiltinLibrary {
    static LIB: OnceLock<BuiltinLibrary> = OnceLock::new();
    LIB.get_or_init(build_library)
}

fn build_library() -> BuiltinLibrary {
    let source_commit = SNAPSHOT
        .get_file("SOURCE.json")
        .and_then(|f| serde_json::from_slice::<Value>(f.contents()).ok())
        .and_then(|v| v["source"]["commit"].as_str().map(str::to_string))
        .unwrap_or_else(|| DEFAULT_SOURCE_COMMIT.to_string());

    let mut templates = Vec::new();
    let mut dirs: Vec<_> = SNAPSHOT.dirs().collect();
    dirs.sort_by_key(|d| d.path());
    for dir in dirs {
        let id = dir.path().to_string_lossy().to_string();
        let Some(meta) = META.iter().find(|m| m.id == id) else {
            continue; // 快照根杂项（不应有）
        };
        let config_path = format!("{id}/xime.custom.yaml");
        // 子目录内 get_file/get_dir 按全路径比较，统一用 file_name 匹配
        let by_name = |name: &str| {
            dir.files()
                .find(|f| f.path().file_name().is_some_and(|n| n == name))
        };
        let sub_dir = |name: &str| {
            dir.dirs()
                .find(|d| d.path().file_name().is_some_and(|n| n == name))
        };
        let Some(config_file) = by_name("xime.custom.yaml") else {
            continue;
        };
        let config = std::str::from_utf8(config_file.contents())
            .ok()
            .and_then(|text| xime_config_core::parser::yaml_to_value(text).ok())
            .unwrap_or_else(|| serde_json::Value::Null);

        // 资源清单：sounds/ themes/ fonts/ 白名单目录
        let mut assets = Vec::new();
        for sub in ["sounds", "themes", "fonts"] {
            if let Some(sd) = sub_dir(sub) {
                collect_files(sd, &mut assets);
            }
        }
        assets.sort();

        // 预览图：根级与 images/、screenshots/ 下 jpg/png（只进索引不进布局包）
        let is_preview = |name: &str| {
            let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
            matches!(ext.as_str(), "jpg" | "jpeg" | "png")
        };
        let mut previews: Vec<String> = dir
            .files()
            .map(|f| f.path().to_string_lossy().to_string())
            .filter(|name| is_preview(name) && !assets.contains(name))
            .collect();
        for sub in ["images", "screenshots"] {
            if let Some(d) = sub_dir(sub) {
                collect_files(d, &mut previews);
            }
        }
        previews.sort();

        // metadata.app_version → 最低版本
        let app_version_raw = config
            .pointer("/metadata/app_version")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let min_app_version = app_version_raw.as_deref().map(parse_min_version);

        // 覆盖范围：keyboard.* 段（含 keys/layout 的对象）；纯样式覆盖模板
        // （如 liquidglass 只写 background/key/shadow）无段级覆盖 → "*" 全默认段
        let mut keyboard_scope = Vec::new();
        if let Some(keyboard) = config["keyboard"].as_object() {
            for (k, v) in keyboard {
                let Some(obj) = v.as_object() else { continue };
                if obj.contains_key("keys") || obj.contains_key("layout") {
                    keyboard_scope.push(k.clone());
                }
            }
        }
        if keyboard_scope.is_empty() {
            keyboard_scope.push("*".into());
        }

        templates.push(Template {
            id: id.clone(),
            title: meta.title.into(),
            description: meta.description.into(),
            tags: meta.tags.iter().map(|s| s.to_string()).collect(),
            primary_color: meta.primary_color,
            keyboard_scope,
            source: TemplateSource::Builtin,
            preview_image: previews.first().cloned(),
            preview_images: previews,
            config_path,
            assets,
            app_version_raw,
            min_app_version,
            license: by_name("LICENSE").map(|f| String::from_utf8_lossy(f.contents()).into_owned()),
        });
    }
    templates.sort_by(|a, b| a.id.cmp(&b.id));
    BuiltinLibrary {
        templates,
        source_commit,
        license: BUILTIN_LICENSE.to_string(),
    }
}

/// 递归收集目录文件（相对根路径）。
fn collect_files(dir: &Dir<'_>, out: &mut Vec<String>) {
    for f in dir.files() {
        out.push(f.path().to_string_lossy().to_string());
    }
    for sub in dir.dirs() {
        collect_files(sub, out);
    }
}

/// `">=3.6.1"` / `">= 3.6.1"` → `3.6.1`（其他约束原样返回）。
fn parse_min_version(constraint: &str) -> String {
    constraint
        .trim()
        .trim_start_matches(">=")
        .trim_start_matches('>')
        .trim()
        .to_string()
}

/// sha256 → hex（与 xime-versions 目录校验同法）。
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    let mut s = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(s, "{b:02x}");
    }
    s
}
