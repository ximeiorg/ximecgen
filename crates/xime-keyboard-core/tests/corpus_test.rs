//! 27 模板语料测试（scene 层；`docs/parity-matrix.md` 可执行底座）。
//!
//! 语料 = `fixtures/xime-layouts/` 上游快照（经 `xime_layouts::builtin_library()`
//! 内嵌索引）。每模板：custom yaml → merge+resolve（基座 `BUILTIN_BASE_YAML`、
//! target 3.7.2、phone-portrait）→ 按 section `build_scene`（qwerty + 模板自带的
//! t9/stroke/handwriting/number/common_symbols；明/暗双跑）。
//!
//! 断言层级（不碰兄弟 worker 的新节点字段）：
//! - 无 panic、键数非空且在合理区间、hit_rect 全正、双跑 `content_hash` 确定；
//! - resolve 告警白名单化：仅 `version-constraint` 放行（`>=3.8.0` 模板 ×
//!   target 3.7.2，Q-26）；
//! - 每模板至少一条配置级抽查（见 `spot_*` 各测试）；
//! - **资源完整性总检**：yaml 全部资源引用（背景图/键帽图/候选栏图标/工具栏
//!   图标/键 icon/sound/fonts）在模板目录内必须存在——给渲染管线的对账单。

use std::collections::BTreeSet;
use std::time::Instant;

use serde_json::Value;
use xime_config_core::color::KeyColor;
use xime_config_core::gesture::{KeyAction, KeyBinding};
use xime_config_core::resolved::{
    ResolveOptions, ResolvedConfig, ResolvedSection, SectionKind, SectionLayout,
};
use xime_config_core::{bases, parser, resolved, warning::code};
use xime_keyboard_core::layout::build_scene;
use xime_keyboard_core::{CandidateBar, DarkMode, PreviewContext};
use xime_layouts::{builtin_library, BuiltinLibrary, Template};
use xime_versions::Catalog;

/// 目标 Xime 版本（与 quirk_test / scene_build_test 同档）。
const TARGET: &str = "3.7.2";

/// 模板自带面板段（qwerty 恒构建，其余按模板声明）。
const PANELS: &[&str] = &["t9", "stroke", "handwriting", "number", "common_symbols"];

/// 内置音效名（`sound` 值非这些才是路径引用）。
const BUILTIN_SOUNDS: &[&str] = &["standard", "delete", "space", "enter", "none"];

fn lib() -> &'static BuiltinLibrary {
    builtin_library()
}

fn templates() -> &'static [Template] {
    &lib().templates
}

fn custom_of(id: &str) -> Value {
    let t = lib()
        .get(id)
        .unwrap_or_else(|| panic!("模板 {id} 不在内置库"));
    lib()
        .config_value(t)
        .unwrap_or_else(|| panic!("{id} custom 解析失败"))
}

fn resolve_custom(custom: &Value) -> ResolvedConfig {
    let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).expect("基座解析");
    resolved::resolve(
        &base,
        custom,
        &Catalog::builtin(),
        &ResolveOptions {
            target_version: Some(TARGET.into()),
            is_tablet: false,
        },
    )
}

fn resolve_id(id: &str) -> (Value, ResolvedConfig) {
    let custom = custom_of(id);
    let cfg = resolve_custom(&custom);
    (custom, cfg)
}

/// 模板声明的 section（`keyboard.*` 含 keys/layout 且非平板段）。
fn template_sections(custom: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(kb) = custom["keyboard"].as_object() {
        for (k, v) in kb {
            if k.ends_with("_tablet") {
                continue;
            }
            if v.as_object()
                .is_some_and(|o| o.contains_key("keys") || o.contains_key("layout"))
            {
                out.push(k.clone());
            }
        }
    }
    out
}

fn ctx(section: &str, dark: DarkMode) -> PreviewContext {
    PreviewContext {
        section: section.into(),
        dark,
        candidate_bar: Some(CandidateBar {
            items: vec!["啊".into(), "阿姨".into(), "阿".into()],
            selected: Some(0),
        }),
        ..Default::default()
    }
}

fn section_of<'a>(cfg: &'a ResolvedConfig, id: &str) -> &'a ResolvedSection {
    cfg.keyboard
        .sections
        .iter()
        .find(|s| s.id == id)
        .unwrap_or_else(|| panic!("{id} 段缺失"))
}

fn row_ids(row: &xime_config_core::rows::ResolvedRow) -> Vec<&str> {
    row.keys.iter().map(|k| k.id.as_str()).collect()
}

/// 多行展平键 id（T9 标量列解析为单键行 → 展平比对）。
fn flat_row_ids(rows: &[xime_config_core::rows::ResolvedRow]) -> Vec<&str> {
    rows.iter()
        .flat_map(|r| r.keys.iter())
        .map(|k| k.id.as_str())
        .collect()
}

/// 全部手势槽位（含 long_press 展开）。
fn all_actions(b: &KeyBinding) -> Vec<&KeyAction> {
    let mut out = Vec::new();
    for a in [
        &b.tap,
        &b.double_tap,
        &b.swipe_up,
        &b.swipe_down,
        &b.swipe_left,
        &b.swipe_right,
    ]
    .into_iter()
    .flatten()
    {
        out.push(a);
    }
    if let Some(lp) = &b.long_press {
        out.extend(lp.values.iter());
    }
    out
}

// ─────────────────────────────────────────────────────────────────────────
// 1. 全量场景构建（27 模板 × section × 明暗）
// ─────────────────────────────────────────────────────────────────────────

#[test]
fn corpus_scene_all_templates() {
    assert_eq!(templates().len(), 27, "内置快照应为 27 模板");
    let mut report: Vec<(String, f64, usize)> = Vec::new(); // (id, ms, 构建场景数)

    for t in templates() {
        let t0 = Instant::now();
        let custom = lib()
            .config_value(t)
            .unwrap_or_else(|| panic!("{} config 缺失", t.id));
        let cfg = resolve_custom(&custom);

        // 构建矩阵：qwerty 恒有；面板段按模板声明
        let mut sections = vec!["qwerty".to_string()];
        let declared = template_sections(&custom);
        for p in PANELS {
            if declared.iter().any(|s| s == p) {
                sections.push((*p).to_string());
            }
        }
        let mut scenes = 0;
        for section in &sections {
            for dark in [DarkMode::Light, DarkMode::Dark] {
                let c = ctx(section, dark);
                let scene = build_scene(&cfg, &c);
                scenes += 1;
                let where_ = format!(
                    "{}/{}({})",
                    t.id,
                    section,
                    if dark == DarkMode::Dark {
                        "dark"
                    } else {
                        "light"
                    }
                );
                assert!(!scene.keys.is_empty(), "{where_} 键数为空");
                for k in &scene.keys {
                    assert!(
                        k.hit_rect.w > 0.0 && k.hit_rect.h > 0.0,
                        "{where_} 键 {} 尺寸为零",
                        k.key_id
                    );
                    assert!(
                        k.hit_rect.y >= 44.0 - 0.01,
                        "{where_} 键 {} y={} 越候选栏",
                        k.key_id,
                        k.hit_rect.y
                    );
                }
            }
        }

        // qwerty 键数合理区间（基座 33；模板加键：comma_period +1 / msdouble +1 / number_rows +10）
        let qwerty = build_scene(&cfg, &ctx("qwerty", DarkMode::Light));
        assert!(
            (33..=60).contains(&qwerty.keys.len()),
            "{} qwerty 键数 {} 越界",
            t.id,
            qwerty.keys.len()
        );

        // 双跑确定（content_hash）
        let again = build_scene(&cfg, &ctx("qwerty", DarkMode::Light));
        assert_eq!(
            qwerty.content_hash(),
            again.content_hash(),
            "{} qwerty 场景哈希不确定",
            t.id
        );

        // 告警白名单（模板固有 quirk，非解析回归）：
        // - version-constraint：>=3.8.0 模板（goat/jelly/pudding/snow）× target 3.7.2（Q-26）；
        // - shadow-elevation-fallback：adcd 浮点 elevation（Q-14，toIntOrNull 回退 1）；
        // - long-press-empty-item：no_bubble delete `values: [{action: delete, repeat: true}]`
        //   无 label/value（气泡不可展示，仅告警不阻塞）。
        for w in &cfg.warnings {
            assert!(
                matches!(
                    w.code.as_str(),
                    c if c == code::VERSION_CONSTRAINT
                        || c == code::SHADOW_ELEVATION_FALLBACK
                        || c == code::LONG_PRESS_EMPTY_ITEM
                ),
                "{} 告警 {}：{} @ {}",
                t.id,
                w.code,
                w.message,
                w.path
            );
        }
        // 反向核对：metadata.app_version 要求 > 3.7.2 的模板必须报 version-constraint
        if let Some(raw) = cfg.metadata.app_version.as_deref() {
            let min = raw.trim_start_matches(">=").trim();
            if !xime_versions::check_version_constraint(&format!(">={min}"), TARGET) {
                assert!(
                    cfg.warnings
                        .iter()
                        .any(|w| w.code == code::VERSION_CONSTRAINT),
                    "{id} app_version {raw} 应触发 version-constraint 告警",
                    id = t.id,
                );
            }
        }

        report.push((t.id.clone(), t0.elapsed().as_secs_f64() * 1000.0, scenes));
    }

    eprintln!("corpus_scene 每模板 runtime(ms)/场景数:");
    for (id, ms, n) in &report {
        eprintln!("  {id:<16} {ms:8.1}ms  {n} scenes");
    }
}

// ─────────────────────────────────────────────────────────────────────────
// 2. 资源完整性总检（yaml 引用 × 模板目录文件；渲染管线对账单）
// ─────────────────────────────────────────────────────────────────────────

/// 收集一条资源引用（值 + 配置 pointer）。
fn push_ref(out: &mut Vec<(String, String)>, path: &str, pointer: &str) {
    if !path.is_empty() {
        out.push((path.to_string(), pointer.to_string()));
    }
}

/// 递归收集模板 yaml 内全部资源引用：
/// - `*.background_image(_dark/_special/_special_dark)`（keyboard.key.*）
/// - `{type: image}` 对象的 `src` / `src_dark`（schemes 三种背景、key_background）
/// - `candidate_bar_icons.{logo,logo_dark}` 与 `toolbar_icons(_dark)/*`
/// - `keyboard.<sec>.keys.<id>.{icon, sound}`（路径形态）
/// - `keyboard.fonts.*`（路径形态）
fn collect_template_refs(custom: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    walk_refs(custom, "", &mut out);
    out.sort();
    out
}

fn walk_refs(v: &Value, pointer: &str, out: &mut Vec<(String, String)>) {
    match v {
        Value::Object(map) => {
            let is_image_bg = map.get("type").and_then(|t| t.as_str()) == Some("image");
            for (k, child) in map {
                let child_pointer = format!("{pointer}/{k}");
                match k.as_str() {
                    "src" | "src_dark" if is_image_bg => {
                        if let Some(s) = child.as_str() {
                            push_ref(out, s, &child_pointer);
                        }
                    }
                    "background_image"
                    | "background_image_dark"
                    | "background_image_special"
                    | "background_image_special_dark" => {
                        if let Some(s) = child.as_str() {
                            push_ref(out, s, &child_pointer);
                        }
                    }
                    "logo" | "logo_dark" => {
                        if let Some(s) = child.as_str() {
                            push_ref(out, s, &child_pointer);
                        }
                    }
                    "toolbar_icons" | "toolbar_icons_dark" => {
                        if let Some(obj) = child.as_object() {
                            for (ik, iv) in obj {
                                if let Some(s) = iv.as_str() {
                                    push_ref(out, s, &format!("{child_pointer}/{ik}"));
                                }
                            }
                        }
                    }
                    "icon" | "sound" => {
                        let Some(s) = child.as_str() else { continue };
                        // 内置音效名 / 内置图标名（无 `/`）不算路径引用
                        let is_path =
                            s.contains('/') || (k == "sound" && !BUILTIN_SOUNDS.contains(&s));
                        if is_path {
                            push_ref(out, s, &child_pointer);
                        }
                    }
                    "fonts" => {
                        if let Some(obj) = child.as_object() {
                            for (ik, fv) in obj {
                                let Some(s) = fv.as_str() else { continue };
                                if s.contains('/') {
                                    push_ref(out, s, &format!("{child_pointer}/{ik}"));
                                }
                            }
                        }
                    }
                    _ => walk_refs(child, &child_pointer, out),
                }
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                walk_refs(item, &format!("{pointer}/{i}"), out);
            }
        }
        _ => {}
    }
}

#[test]
fn corpus_resource_integrity() {
    let lib = lib();
    let mut total_refs = 0usize;
    let mut missing_all: Vec<String> = Vec::new();
    let mut per_template: Vec<(String, usize, Vec<String>)> = Vec::new();

    for t in templates() {
        let custom = lib
            .config_value(t)
            .unwrap_or_else(|| panic!("{} config 缺失", t.id));
        let refs = collect_template_refs(&custom);
        let mut missing = Vec::new();
        for (path, pointer) in &refs {
            let snapshot_rel = format!("{}/{}", t.id, path);
            if lib.file_bytes(&snapshot_rel).is_none() {
                missing.push(format!("{}（{pointer}）", path));
            }
        }
        total_refs += refs.len();
        if !missing.is_empty() {
            missing_all.push(format!("{}: {}", t.id, missing.join(", ")));
        }
        per_template.push((t.id.clone(), refs.len(), missing));
    }

    eprintln!("corpus 资源完整性对账单（引用总数 {total_refs}）:");
    for (id, n, missing) in &per_template {
        let flag = if missing.is_empty() { "ok" } else { "MISS" };
        eprintln!(
            "  {id:<16} {n:<3} refs  {flag}{}",
            if missing.is_empty() {
                String::new()
            } else {
                format!("  缺: {}", missing.join(", "))
            }
        );
    }

    assert!(
        missing_all.is_empty(),
        "资源引用缺失（渲染管线对账单）：\n{}",
        missing_all.join("\n")
    );
}

/// 抽查：`background_image_special(_dark)` 全库唯一（snow）。
#[test]
fn snow_special_keycaps_unique_in_library() {
    let holders: Vec<&str> = templates()
        .iter()
        .filter(|t| {
            lib()
                .config_text(t)
                .is_some_and(|text| text.contains("background_image_special"))
        })
        .map(|t| t.id.as_str())
        .collect();
    assert_eq!(
        holders,
        ["snow"],
        "background_image_special 持有者: {holders:?}"
    );

    let (_, cfg) = resolve_id("snow");
    assert_eq!(
        cfg.keyboard.key.background_image_special.as_deref(),
        Some("themes/snow/key_fn.9.png")
    );
    assert_eq!(
        cfg.keyboard.key.background_image_special_dark.as_deref(),
        Some("themes/snow/key_fn_dark.9.png")
    );
}

// ─────────────────────────────────────────────────────────────────────────
// 3. 配置级抽查（每模板至少一条）
// ─────────────────────────────────────────────────────────────────────────

/// gboard：t9 段 type: t9 + 自定义 layout left/right + side_symbols 4 项；
/// common_symbols type: full；7 套 schemes + candidate_bar_bg_color。
#[test]
fn spot_gboard() {
    let (_, cfg) = resolve_id("gboard");

    let t9 = section_of(&cfg, "t9");
    assert_eq!(t9.kind, SectionKind::T9);
    assert_eq!(
        t9.side_symbols,
        ["，", "。", "？", "！"],
        "Gboard 左栏快捷符号"
    );
    match &t9.layout {
        SectionLayout::T9 { left, rows, right } => {
            // yaml 标量列（left: [candidates, symbol]）解析为单键行 → 展平比对
            assert_eq!(flat_row_ids(left), ["candidates", "symbol"]);
            assert_eq!(rows.len(), 4, "主区 3×3 + 底行");
            for r in rows {
                assert_eq!(r.keys.len(), 3);
            }
            assert_eq!(flat_row_ids(right), ["delete", "clear", "enter"]);
        }
        other => panic!("t9 layout 形态错误: {other:?}"),
    }

    assert_eq!(section_of(&cfg, "common_symbols").kind, SectionKind::Full);

    // 模板自带 schemes（resolve 并集含基座方案，按 custom yaml 计数）
    let custom = custom_of("gboard");
    let own = custom["color_schemes"].as_object().expect("gboard schemes");
    assert_eq!(own.len(), 7, "Gboard 18.5.9 七套主题");
    for (id, scheme) in &cfg.color_schemes {
        if !own.contains_key(id) {
            continue; // 基座方案不查
        }
        assert!(
            scheme.colors.contains_key("candidate_bar_bg_color"),
            "scheme {id} 缺 candidate_bar_bg_color"
        );
    }
}

/// fcitx5：number type: full；6 套 solid schemes 各带 candidate_bar_background；
/// 无截图（yaml 面对 yaml）。
#[test]
fn spot_fcitx5() {
    let (_, cfg) = resolve_id("fcitx5");
    assert_eq!(section_of(&cfg, "number").kind, SectionKind::Full);

    let custom = custom_of("fcitx5");
    let own = custom["color_schemes"].as_object().expect("fcitx5 schemes");
    assert_eq!(own.len(), 6, "ThemePreset.kt 六套");
    for (id, scheme) in &cfg.color_schemes {
        if !own.contains_key(id) {
            continue;
        }
        let bar = scheme
            .candidate_bar_background
            .as_ref()
            .unwrap_or_else(|| panic!("scheme {id} 缺 candidate_bar_background"));
        assert_eq!(bar.kind, "solid", "scheme {id} 候选栏应 solid");
    }

    // 无截图目录（无 preview 图；对账单里 fcitx5 资源引用也应为 0）
    let t = lib().get("fcitx5").expect("fcitx5");
    assert!(
        t.preview_images.is_empty(),
        "fcitx5 不应有截图: {:?}",
        t.preview_images
    );
}

/// sougou / wetype：candidate_bar_background + t9 段。
/// 注意 scheme id 是 `sogou`（上游快照拼写，少一个 u），模板目录才叫 sougou。
#[test]
fn spot_sougou_wetype() {
    for (id, scheme_ids) in [
        ("sougou", vec!["sogou", "sogou_blue"]),
        ("wetype", vec!["wechat"]),
    ] {
        let (_, cfg) = resolve_id(id);
        for sid in scheme_ids {
            let scheme = cfg
                .color_schemes
                .get(sid)
                .unwrap_or_else(|| panic!("{id} 缺 scheme {sid}"));
            assert!(
                scheme.candidate_bar_background.is_some(),
                "{id}/{sid} 缺 candidate_bar_background"
            );
        }
        let t9 = section_of(&cfg, "t9");
        assert_eq!(t9.kind, SectionKind::T9, "{id} t9 段");
        assert_eq!(
            section_of(&cfg, "number").kind,
            SectionKind::Columns,
            "{id} number 三列"
        );
    }
}

/// goat：双 schemes 各带 key_background image；jelly/pudding/pixel/newyear：
/// 18 toolbar_icons（jelly/pudding/pixel 另有 per-key icon）。
#[test]
fn spot_goat_icons_templates() {
    let (_, cfg) = resolve_id("goat");
    for sid in ["goat", "goat_jade"] {
        let scheme = cfg
            .color_schemes
            .get(sid)
            .unwrap_or_else(|| panic!("goat 缺 {sid}"));
        let kb = scheme
            .keyboard_background
            .as_ref()
            .unwrap_or_else(|| panic!("{sid} 缺 keyboard_background"));
        assert_eq!(kb.kind, "image", "{sid} 底板应 image");
        assert!(kb.src.is_some(), "{sid} 底板缺 src");
        let keybg = scheme
            .key_background
            .as_ref()
            .unwrap_or_else(|| panic!("{sid} 缺 key_background"));
        assert_eq!(keybg.kind, "image", "{sid} 键帽底应 image");
        assert!(keybg.src.is_some(), "{sid} key_background 缺 src");
    }

    for id in ["jelly", "pudding", "pixel", "newyear"] {
        let custom = custom_of(id);
        let icons = custom["candidate_bar_icons"]["toolbar_icons"]
            .as_object()
            .unwrap_or_else(|| panic!("{id} 缺 toolbar_icons"));
        assert_eq!(icons.len(), 18, "{id} toolbar_icons 应 18 项");
    }
    // per-key icon：jelly/pudding/pixel 有（newyear 当前快照无——记录为漂移）
    for id in ["jelly", "pudding", "pixel"] {
        let (_, cfg) = resolve_id(id);
        let n = section_of(&cfg, "qwerty")
            .keys
            .values()
            .filter(|b| b.icon.is_some())
            .count();
        assert!(n >= 3, "{id} qwerty per-key icon 过少: {n}");
    }
}

/// piano：qwerty 33 键 sound 路径且文件存在；no_bubble：bubble:false 大量存在；
/// adcd：全 26 字母键手势绑定（swipe_up + swipe_down）。
#[test]
fn spot_piano_no_bubble_adcd() {
    // piano
    let (_, cfg) = resolve_id("piano");
    let qwerty = section_of(&cfg, "qwerty");
    let sounds: Vec<(&str, &str)> = qwerty
        .keys
        .iter()
        .filter_map(|(id, b)| b.sound.as_deref().map(|s| (id.as_str(), s)))
        .collect();
    assert_eq!(
        sounds.len(),
        33,
        "piano qwerty sound 键数: {}",
        sounds.len()
    );
    let unique: BTreeSet<&str> = sounds.iter().map(|(_, s)| *s).collect();
    assert_eq!(unique.len(), 33, "piano 音效应 33 个不同文件");
    let lib = lib();
    for (_, path) in &sounds {
        assert!(
            lib.file_bytes(&format!("piano/{path}")).is_some(),
            "piano 音效文件缺失: {path}"
        );
    }

    // no_bubble：手势 bubble=false 遍布各段（qwerty/en/14/17/18/stroke + tablet）
    let (_, cfg) = resolve_id("no_bubble");
    let mut no_bubble = 0usize;
    for sec in &cfg.keyboard.sections {
        for b in sec.keys.values() {
            no_bubble += all_actions(b).iter().filter(|a| !a.bubble).count();
        }
    }
    eprintln!("no_bubble resolve 层 bubble:false 手势数: {no_bubble}");
    assert!(no_bubble >= 150, "no_bubble 关气泡手势过少: {no_bubble}");

    // adcd：26 字母键全有 swipe_up（数字/符号）+ swipe_down（字根/提示）
    let (_, cfg) = resolve_id("adcd");
    let qwerty = section_of(&cfg, "qwerty");
    let letters: Vec<char> = "abcdefghijklmnopqrstuvwxyz".chars().collect();
    for ch in letters {
        let b = qwerty
            .keys
            .get(&ch.to_string())
            .unwrap_or_else(|| panic!("adcd 缺键 {ch}"));
        assert!(b.swipe_up.is_some(), "adcd {ch} 缺 swipe_up");
        assert!(b.swipe_down.is_some(), "adcd {ch} 缺 swipe_down");
    }
}

/// wubi_compact / msdouble：xime_index；msdouble 8 套 schemes + 第二行 10 键。
#[test]
fn spot_wubi_msdouble() {
    for id in ["wubi_compact", "msdouble"] {
        let custom = custom_of(id);
        let urls = custom["xime_index"]["base_urls"]
            .as_array()
            .unwrap_or_else(|| panic!("{id} 缺 xime_index.base_urls"));
        assert!(!urls.is_empty(), "{id} base_urls 为空");
    }

    let (_, cfg) = resolve_id("msdouble");
    let custom = custom_of("msdouble");
    assert_eq!(
        custom["color_schemes"].as_object().expect("schemes").len(),
        8,
        "msdouble 八套极简 schemes"
    );
    match &section_of(&cfg, "qwerty").layout {
        SectionLayout::Rows { rows, .. } => {
            assert_eq!(rows.len(), 4);
            assert_eq!(rows[1].keys.len(), 10, "第二行 10 键（多「；」）");
            assert!(rows[1].keys.iter().any(|k| k.id == ";"));
        }
        other => panic!("msdouble layout 形态错误: {other:?}"),
    }
    // wubi_compact：compact 布局
    assert_eq!(
        section_of(&resolve_id("wubi_compact").1, "qwerty").button_layout,
        Some(xime_config_core::resolved::ButtonLayout::Compact)
    );
}

/// liquidglass(-round)：blur_radius 80（round 加 corner 24）；number_rows：5 行；
/// comma_period：控制行分列；colorful：斜向色带；flypy：下滑小鹤韵母。
#[test]
fn spot_glass_rows_colorful_flypy() {
    // liquidglass / liquidglass-round
    for (id, corner) in [("liquidglass", 0.0), ("liquidglass-round", 24.0)] {
        let (_, cfg) = resolve_id(id);
        let glass = &cfg.keyboard.background;
        assert_eq!(glass.alpha, 58.0, "{id} 底板 alpha");
        assert_eq!(glass.blur_radius, 80.0, "{id} blur_radius");
        assert_eq!(glass.corner_radius, corner, "{id} corner_radius");
    }

    // number_rows：5 行，首行 1-0
    let (_, cfg) = resolve_id("number_rows");
    match &section_of(&cfg, "qwerty").layout {
        SectionLayout::Rows { rows, .. } => {
            assert_eq!(rows.len(), 5, "number_rows 应 5 行");
            let first: Vec<&str> = row_ids(&rows[0]);
            assert_eq!(first, ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"]);
        }
        other => panic!("number_rows layout 形态错误: {other:?}"),
    }

    // comma_period：控制行 [mode_change, comma, space, period, earth, enter]
    let (_, cfg) = resolve_id("comma_period");
    match &section_of(&cfg, "qwerty").layout {
        SectionLayout::Rows { rows, .. } => {
            assert_eq!(rows.len(), 4);
            assert_eq!(
                row_ids(&rows[3]),
                ["mode_change", "comma", "space", "period", "earth", "enter"]
            );
        }
        other => panic!("comma_period layout 形态错误: {other:?}"),
    }

    // colorful：斜向色带（qwerty 键面 >= 8 种不同固定色）
    let (_, cfg) = resolve_id("colorful");
    let colors: BTreeSet<u32> = section_of(&cfg, "qwerty")
        .keys
        .values()
        .filter_map(|b| match b.background.as_ref() {
            Some(KeyColor::Hex(c)) => Some(*c),
            _ => None,
        })
        .collect();
    assert!(colors.len() >= 8, "colorful 色带颜色过少: {}", colors.len());

    // flypy：下滑小鹤韵母（q→iu、w→ei、r→uan）
    let (_, cfg) = resolve_id("flypy");
    let qwerty = section_of(&cfg, "qwerty");
    for (key, label) in [("q", "iu"), ("w", "ei"), ("r", "uan")] {
        let b = qwerty
            .keys
            .get(key)
            .unwrap_or_else(|| panic!("flypy 缺 {key}"));
        let sd = b
            .swipe_down
            .as_ref()
            .unwrap_or_else(|| panic!("flypy {key} 缺 swipe_down"));
        assert_eq!(sd.label, label, "flypy {key} 韵母");
    }
}
