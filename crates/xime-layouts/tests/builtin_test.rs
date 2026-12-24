//! 内置模板库测试（TODO 3.1）：清单校验、15 模板索引/解析、资源与
//! 预览图划分、版本兼容性、基座合并解析全通过。

use xime_config_core::{bases, parser, resolved};
use xime_layouts::builtin::{builtin_library, BuiltinLibrary};
use xime_versions::Catalog;

fn lib() -> &'static BuiltinLibrary {
    builtin_library()
}

/// 清单 sha256 全量校验 + 索引规模。
#[test]
fn manifest_and_index() {
    let lib = lib();
    let errors = lib.verify_manifest();
    assert!(errors.is_empty(), "清单校验失败: {errors:?}");
    assert_eq!(lib.templates.len(), 15, "模板数");
    assert_eq!(
        lib.source_commit, "2e7b31cb4297c9acf1fd43ceba28af4d795341c6",
        "来源 commit 应与 SOURCE.json 一致"
    );
    assert_eq!(lib.license, "GPL-3.0");
    // id 有序无重复
    let mut ids: Vec<_> = lib.templates.iter().map(|t| t.id.as_str()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 15);
}

/// 全部模板 yaml 可解析且含 keyboard 段。
#[test]
fn all_templates_parse() {
    let lib = lib();
    for t in &lib.templates {
        let value = lib
            .config_value(t)
            .unwrap_or_else(|| panic!("{} 解析失败", t.id));
        assert!(value["keyboard"].is_object(), "{} 无 keyboard 段", t.id);
        assert!(!t.config_path.is_empty());
        assert!(!t.title.is_empty(), "{} 无标题", t.id);
        // 覆盖范围非空（keyboard.* 段推导）
        assert!(!t.keyboard_scope.is_empty(), "{} 覆盖范围为空", t.id);
    }
}

/// 资源与预览图划分（piano 音效 / 预览图不进白名单）。
#[test]
fn assets_and_previews() {
    let lib = lib();
    let piano = lib.get("piano").expect("piano");
    let oggs: Vec<_> = piano
        .assets
        .iter()
        .filter(|p| p.contains("sounds/") && p.ends_with(".ogg"))
        .collect();
    assert_eq!(oggs.len(), 33, "piano 音效数: {}", oggs.len());
    assert!(
        piano
            .assets
            .iter()
            .all(|p| p.contains("sounds/") || p.contains("themes/") || p.contains("fonts/")),
        "资源均在白名单目录"
    );
    assert!(!piano.preview_images.is_empty(), "piano 应有预览图");
    // 预览图不进资源清单
    assert!(piano
        .assets
        .iter()
        .all(|a| !piano.preview_images.contains(a)));
    // 无资源的模板
    let lg = lib.get("liquidglass").expect("liquidglass");
    assert!(lg.assets.is_empty(), "liquidglass 应无白名单资源");
    assert!(!lg.preview_images.is_empty());
    // 第三方 LICENSE
    let nr = lib.get("number_rows").expect("number_rows");
    assert!(nr.license.is_some(), "number_rows 应带 LICENSE");
    // 资源可按路径读取（assets 已是快照根相对路径）
    let first = &piano.assets[0];
    assert!(lib.file_bytes(first).is_some());
}

/// 覆盖范围推导（wetype：26 键 + 九键 + 面板）。
#[test]
fn scope_derivation() {
    let lib = lib();
    let wetype = lib.get("wetype").expect("wetype");
    for expected in ["qwerty", "qwerty_en", "t9"] {
        assert!(
            wetype.keyboard_scope.contains(&expected.to_string()),
            "wetype 应覆盖 {expected}: {:?}",
            wetype.keyboard_scope
        );
    }
    let fcitx5 = lib.get("fcitx5").expect("fcitx5");
    assert!(fcitx5.keyboard_scope.contains(&"qwerty".to_string()));
}

/// 版本兼容矩阵（min_app_version 推导 + 判定）。
#[test]
fn compatibility_matrix() {
    let lib = lib();
    // 约束解析
    assert_eq!(
        lib.get("liquidglass").unwrap().min_app_version.as_deref(),
        Some("3.6.1")
    );
    assert_eq!(
        lib.get("flypy").unwrap().min_app_version.as_deref(),
        Some("2.4.2")
    );
    assert_eq!(
        lib.get("adcd").unwrap().min_app_version.as_deref(),
        Some("3.4.0")
    );
    // 无约束模板恒兼容
    let colorful = lib.get("colorful").expect("colorful");
    assert_eq!(colorful.min_app_version, None);
    assert!(colorful.compatible_with("2.4.0"));
    assert!(colorful.compatible_with("3.7.2"));
    // 有约束
    let lg = lib.get("liquidglass").unwrap();
    assert!(lg.compatible_with("3.6.1"), "3.6.1 边界应兼容");
    assert!(!lg.compatible_with("3.5.0"));
    assert!(lg.compatible_with("3.7.2"));
    let flypy = lib.get("flypy").unwrap();
    assert!(flypy.compatible_with("2.5.0"));
    assert!(!flypy.compatible_with("2.4.0"));
    // 未知高版本近似不影响判定
    assert!(lg.compatible_with("9.9.9"));
}

/// 15 模板 × 基座合并解析：merge + resolve 全部出结果且无结构性降级警告。
#[test]
fn all_templates_resolve_with_base() {
    let lib = lib();
    let catalog = Catalog::builtin();
    // 结构性降级码（模板写错才会出现；未知动作/段类型/预设等）。
    // unknown-gesture-field 不计：no_bubble 的 delete 项带 `repeat: true`
    // 冗余标注（上游也只认 action=delete 内置重复），warning 为合法真阳性。
    const STRUCTURAL: &[&str] = &[
        xime_config_core::warning::code::UNKNOWN_ACTION,
        xime_config_core::warning::code::UNKNOWN_COMMAND,
        xime_config_core::warning::code::UNKNOWN_PRESET,
        xime_config_core::warning::code::UNKNOWN_SECTION_TYPE,
    ];
    for t in &lib.templates {
        let value = lib.config_value(t).expect("config");
        let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).expect("基座");
        let merged = xime_config_core::merge::merge_document(&base, &value);
        let cfg = resolved::resolve_document(
            &merged,
            &value,
            &catalog,
            &resolved::ResolveOptions {
                target_version: Some("3.7.2".into()),
                is_tablet: false,
            },
        );
        assert!(
            cfg.keyboard.sections.len() >= 5,
            "{} 段数 {} 异常",
            t.id,
            cfg.keyboard.sections.len()
        );
        let degraded: Vec<_> = cfg
            .warnings
            .iter()
            .filter(|w| STRUCTURAL.contains(&w.code.as_str()))
            .collect();
        assert!(
            degraded.is_empty(),
            "{} 结构性降级: {:?}",
            t.id,
            degraded
                .iter()
                .map(|w| (w.code.as_str(), w.path.as_str(), w.message.as_str()))
                .collect::<Vec<_>>()
        );
        if !cfg.warnings.is_empty() {
            eprintln!(
                "{}: {} 警告 {:?}",
                t.id,
                cfg.warnings.len(),
                cfg.warnings
                    .iter()
                    .map(|w| w.code.as_str())
                    .collect::<Vec<_>>()
            );
        }
    }
}
