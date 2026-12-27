//! 对配置 JSON 树做结构校验。这里是 xime.yaml schema 知识的唯一存放点：
//! 新增/修改字段时只需要改这个文件与 UI 层。
use crate::gesture::STYLE_FIELDS;
use crate::legacy;
use crate::model::{ValidationError, ValidationResult};
use serde_json::Value;

// 真相源在 gesture.rs（`xcg doc actions` 也用它）：这里 re-export，避免两份列表漂移。
pub use crate::gesture::{COMMAND_VALUES, GESTURE_ACTIONS, SWITCH_ROUTE_VALUES};

/// 特化键盘（t9 等）内置键 id：组件与行为内置、无需在 keys 中定义
/// （功能键 + 九键数字键 "0"~"9"，未配置时走内置行为；shift/comma/mode_change
/// 为标准功能键，3.0 起在 keys 定义，旧配置缺省时同样走内置行为）。
pub const BUILTIN_FUNCTION_KEYS: &[&str] = &[
    "candidates",
    "symbol",
    "number",
    "space",
    "earth",
    "delete",
    "clear",
    "enter",
    "shift",
    "comma",
    "mode_change",
    "0",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
];

/// 手势类型（键级字段）。Xime 3.0 支持点按/双击/长按/四向滑动/列宽。
pub const GESTURE_FIELDS: &[&str] = &[
    "tap",
    "double_tap",
    "long_press",
    "swipe_up",
    "swipe_down",
    "swipe_left",
    "swipe_right",
];

const DISPLAY_MODES: &[&str] = &["key", "bubble", "both"];
const BACKGROUND_FITS: &[&str] = &[
    "cover",
    "contain",
    "fill",
    "fit_width",
    "fit_height",
    "none",
];
const BACKGROUND_TYPES: &[&str] = &["solid", "gradient", "image"];

const SCHEME_COLOR_FIELDS: &[&str] = &[
    "primary_color",
    "keyboard_bg_color",
    "keyboard_bg_color_dark",
    "key_bg_color",
    "key_bg_color_dark",
    "special_key_bg_color",
    "special_key_bg_color_dark",
    "candidate_bar_bg_color",
    "candidate_bar_bg_color_dark",
    "key_text_color",
    "key_text_color_dark",
    "candidate_text_color",
    "candidate_text_color_dark",
    "candidate_selected_text_color",
    "candidate_selected_text_color_dark",
    "candidate_selected_bg_color",
    "candidate_selected_bg_color_dark",
];

const KEYBOARD_COLOR_FIELDS: &[&str] = &[
    "key_bg_color",
    "key_bg_color_dark",
    "special_key_bg_color",
    "special_key_bg_color_dark",
    "candidate_bar_bg_color",
    "candidate_bar_bg_color_dark",
    "key_text_color",
    "key_text_color_dark",
    "candidate_text_color",
    "candidate_text_color_dark",
    "keyboard_bg_color",
    "keyboard_bg_color_dark",
];

pub fn validate(config: &Value) -> ValidationResult {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    if !config.is_object() {
        errors.push(err("", "根节点必须是映射"));
        return finish(errors, warnings, Vec::new());
    }

    validate_metadata(config, &mut errors, &mut warnings);
    validate_index(config, &mut errors, &mut warnings);
    validate_style(config, &mut errors, &mut warnings);
    validate_color_schemes(config, &mut errors, &mut warnings);
    validate_keyboard(config, &mut errors, &mut warnings);
    validate_generic_schemas(config, &mut errors, &mut warnings);

    let hints = legacy::legacy_hints(config);
    finish(errors, warnings, hints)
}

/// 顶层 `correction.schemas` / `fuzzy_pinyin.schemas`（并集追加语义；仅结构校验）。
fn validate_generic_schemas(
    config: &Value,
    errors: &mut Vec<ValidationError>,
    warnings: &mut Vec<ValidationError>,
) {
    for section in ["correction", "fuzzy_pinyin"] {
        let Some(v) = config.get(section) else {
            continue;
        };
        let Some(obj) = v.as_object() else {
            if !v.is_null() {
                errors.push(err(section, format!("{section} 必须是映射")));
            }
            continue;
        };
        if let Some(schemas) = obj.get("schemas") {
            match schemas.as_array() {
                Some(list) => {
                    for (i, item) in list.iter().enumerate() {
                        if item.as_str().map(|s| !s.is_empty()) != Some(true) {
                            errors.push(err(
                                &format!("{section}/schemas/{i}"),
                                "schema id 必须是非空字符串",
                            ));
                        }
                    }
                }
                None => errors.push(err(
                    &format!("{section}/schemas"),
                    "schemas 必须是字符串数组",
                )),
            }
        }
        for (k, _) in obj {
            if k != "schemas" {
                warn(
                    warnings,
                    &format!("{section}/{k}"),
                    format!("{section}/{k} 是未知字段（仅 schemas 有效）"),
                );
            }
        }
    }
}

fn finish(
    mut errors: Vec<ValidationError>,
    mut warnings: Vec<ValidationError>,
    mut hints: Vec<ValidationError>,
) -> ValidationResult {
    errors.sort_by(|a, b| a.path.cmp(&b.path));
    warnings.sort_by(|a, b| (&a.path, &a.message).cmp(&(&b.path, &b.message)));
    warnings.dedup_by(|a, b| a.path == b.path && a.message == b.message);
    hints.sort_by(|a, b| a.path.cmp(&b.path));
    ValidationResult {
        valid: errors.is_empty(),
        errors,
        warnings,
        hints,
    }
}

fn err(path: &str, message: impl Into<String>) -> ValidationError {
    ValidationError {
        path: path.into(),
        message: message.into(),
        severity: "error".into(),
    }
}

fn warn(warnings: &mut Vec<ValidationError>, path: &str, message: impl Into<String>) {
    warnings.push(ValidationError {
        path: path.to_string(),
        message: message.into(),
        severity: "warning".into(),
    });
}

fn validate_metadata(
    config: &Value,
    errors: &mut Vec<ValidationError>,
    warnings: &mut Vec<ValidationError>,
) {
    let Some(meta) = config.get("metadata") else {
        // xime.custom.yaml 常常只覆盖部分段，缺失时 Xime 走内置默认值
        warn(
            warnings,
            "metadata",
            "配置中没有 metadata 段，将使用内置默认值",
        );
        return;
    };
    if !meta.is_object() {
        errors.push(err("metadata", "metadata 必须是映射"));
        return;
    }

    match meta.get("app_name") {
        Some(Value::String(s)) if !s.trim().is_empty() => {}
        Some(_) => errors.push(err("metadata/app_name", "应用名必须是非空字符串")),
        None => errors.push(err("metadata/app_name", "缺少应用名")),
    }

    if let Some(v) = meta.get("app_version") {
        match v.as_str() {
            Some(s) if is_version_constraint(s) => {}
            Some(s) => errors.push(err(
                "metadata/app_version",
                format!("版本约束格式非法: {}（示例 >=2.5.0）", s),
            )),
            None => errors.push(err("metadata/app_version", "版本约束必须是字符串")),
        }
    }

    if let Some(p) = meta.get("platform") {
        // 多选超集：标量字符串（Xime 原生形态）或数组（多选落盘）
        let vals: Vec<&str> = match p {
            Value::Array(items) => items.iter().filter_map(|v| v.as_str()).collect(),
            other => other.as_str().into_iter().collect(),
        };
        let unknown: Vec<&str> = vals
            .iter()
            .copied()
            .filter(|s| *s != "android" && *s != "harmonyos")
            .collect();
        if !unknown.is_empty() {
            warn(
                warnings,
                "metadata/platform",
                format!(
                    "metadata/platform 通常为 android / harmonyos，当前含 {}",
                    unknown.join(", ")
                ),
            );
        }
    }

    if let Some(v) = meta.get("config_version") {
        if v.as_u64().is_none() {
            errors.push(err("metadata/config_version", "配置版本必须是整数"));
        }
    }

    if let Some(t) = meta.get("modified_time").and_then(Value::as_str) {
        if !t.is_empty() && !is_date(t) {
            warn(
                warnings,
                "metadata/modified_time",
                format!("metadata/modified_time 建议 YYYY-MM-DD 格式，当前为 {}", t),
            );
        }
    }
}

fn is_version_constraint(s: &str) -> bool {
    let body = s
        .strip_prefix(">=")
        .or_else(|| s.strip_prefix("<="))
        .or_else(|| s.strip_prefix('>'))
        .or_else(|| s.strip_prefix('<'))
        .or_else(|| s.strip_prefix('^'))
        .or_else(|| s.strip_prefix('~'))
        .unwrap_or(s);
    !body.is_empty()
        && body
            .split('.')
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
}

fn is_date(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && s.chars().filter(|c| *c != '-').all(|c| c.is_ascii_digit())
}

fn validate_index(
    config: &Value,
    errors: &mut Vec<ValidationError>,
    warnings: &mut Vec<ValidationError>,
) {
    let Some(index) = config.get("xime_index") else {
        return;
    };
    let Some(urls) = index.get("base_urls") else {
        return;
    };
    let Some(list) = urls.as_array() else {
        errors.push(err("xime_index/base_urls", "base_urls 必须是字符串数组"));
        return;
    };
    if list.is_empty() {
        warn(
            warnings,
            "xime_index/base_urls",
            "xime_index/base_urls 为空，市场下载将不可用",
        );
    }
    for (i, url) in list.iter().enumerate() {
        match url.as_str() {
            Some("") => errors.push(err(&format!("xime_index/base_urls/{}", i), "URL 不能为空")),
            Some(s) if !s.ends_with('/') => warn(
                warnings,
                &format!("xime_index/base_urls/{i}"),
                format!("xime_index/base_urls/{} 末尾建议带 /：{}", i, s),
            ),
            Some(_) => {}
            None => errors.push(err(&format!("xime_index/base_urls/{}", i), "必须是字符串")),
        }
    }
}

fn validate_style(
    config: &Value,
    errors: &mut Vec<ValidationError>,
    warnings: &mut Vec<ValidationError>,
) {
    let Some(style) = config.get("style") else {
        return;
    };
    if !style.is_object() {
        errors.push(err("style", "style 必须是映射"));
        return;
    }

    match style.get("dark_mode") {
        Some(Value::Number(n)) if (0..=2).contains(&n.as_i64().unwrap_or(-1)) => {}
        Some(Value::Number(_)) => errors.push(err("style/dark_mode", "dark_mode 取值必须为 0/1/2")),
        Some(_) => errors.push(err("style/dark_mode", "dark_mode 必须是整数")),
        None => {}
    }

    match style.get("color_scheme") {
        Some(Value::String(s)) => {
            if s.is_empty() {
                errors.push(err("style/color_scheme", "主题 id 不能为空"));
            } else {
                warn(
                    warnings,
                    "style/color_scheme",
                    "style/color_scheme 建议改用 {light, dark} 对象写法以区分深浅模式",
                );
            }
        }
        Some(Value::Object(map)) => {
            for key in ["light", "dark"] {
                match map.get(key) {
                    Some(Value::String(s)) if !s.is_empty() => {}
                    Some(_) => errors.push(err(
                        &format!("style/color_scheme/{}", key),
                        "主题 id 必须是非空字符串",
                    )),
                    None => {}
                }
            }
        }
        Some(_) => errors.push(err(
            "style/color_scheme",
            "color_scheme 必须是字符串或 {light, dark} 映射",
        )),
        None => {}
    }

    match style.get("inherit_default_color_schemes") {
        Some(Value::Bool(_)) | Some(Value::Null) | None => {}
        Some(_) => errors.push(err(
            "style/inherit_default_color_schemes",
            "inherit_default_color_schemes 必须是布尔值",
        )),
    }
}

fn validate_color_schemes(
    config: &Value,
    errors: &mut Vec<ValidationError>,
    warnings: &mut Vec<ValidationError>,
) {
    let Some(schemes) = config.get("color_schemes") else {
        warn(
            warnings,
            "color_schemes",
            "配置中没有 color_schemes，将全部使用内置主题",
        );
        return;
    };
    let Some(map) = schemes.as_object() else {
        errors.push(err("color_schemes", "color_schemes 必须是映射"));
        return;
    };
    if map.is_empty() {
        warn(warnings, "color_schemes", "color_schemes 为空");
    }

    for (id, entry) in map {
        let prefix = format!("color_schemes/{}", id);
        let Some(obj) = entry.as_object() else {
            errors.push(err(&prefix, "配色方案必须是映射"));
            continue;
        };

        match obj.get("name") {
            Some(Value::String(s)) if !s.is_empty() => {}
            _ => errors.push(err(&format!("{}/name", prefix), "缺少方案显示名")),
        }

        let dynamic = obj.get("dynamic_color").and_then(Value::as_bool);
        match obj.get("dynamic_color") {
            Some(Value::Bool(_)) => {}
            Some(_) => errors.push(err(
                &format!("{}/dynamic_color", prefix),
                "dynamic_color 必须是布尔值",
            )),
            None => {}
        }
        if dynamic == Some(true) {
            continue; // 动态配色忽略静态颜色字段
        }

        for &field in SCHEME_COLOR_FIELDS {
            let path = format!("{}/{}", prefix, field);
            match obj.get(field) {
                Some(Value::Null) | None => {}
                Some(v) => check_color_value(&path, v, errors),
            }
        }

        for field in [
            "keyboard_background",
            "key_background",
            "candidate_bar_background",
        ] {
            let path = format!("{}/{}", prefix, field);
            match obj.get(field) {
                Some(Value::Null) | None => {}
                Some(bg) => validate_background(&path, bg, errors, warnings),
            }
        }
    }
}

fn check_color_value(path: &str, v: &Value, errors: &mut Vec<ValidationError>) {
    match v.as_u64() {
        Some(n) if n <= 0xFFFF_FFFF => {}
        Some(_) => errors.push(err(path, "颜色值超出 0xFFFFFFFF 范围")),
        None => errors.push(err(
            path,
            format!("颜色必须是整数（0x 字面量或十进制），当前为 {}", v),
        )),
    }
}

fn validate_background(
    path: &str,
    bg: &Value,
    errors: &mut Vec<ValidationError>,
    warnings: &mut Vec<ValidationError>,
) {
    let Some(obj) = bg.as_object() else {
        errors.push(err(path, "背景配置必须是映射"));
        return;
    };
    match obj.get("type").and_then(Value::as_str) {
        Some(t) if BACKGROUND_TYPES.contains(&t) => {}
        Some(t) => {
            errors.push(err(
                &format!("{}/type", path),
                format!("未知背景类型: {}（可选 solid/gradient/image）", t),
            ));
            return;
        }
        None => {
            errors.push(err(&format!("{}/type", path), "缺少背景类型 type"));
            return;
        }
    }

    let kind = obj.get("type").and_then(Value::as_str).unwrap_or("");
    for dark_key in ["color_dark", "colors_dark", "overlay_alpha_dark"] {
        if dark_key != expected_dark_key(kind) && obj.get(dark_key).is_some() {
            warn(
                warnings,
                &format!("{path}/{dark_key}"),
                format!("{}/{} 对当前背景类型无效果", path, dark_key),
            );
        }
    }

    match kind {
        "solid" => match obj.get("color") {
            Some(v) => check_color_value(&format!("{}/color", path), v, errors),
            None => errors.push(err(&format!("{}/color", path), "solid 背景缺少 color")),
        },
        "gradient" => {
            match obj.get("colors").and_then(Value::as_array) {
                Some(list) if list.len() >= 2 => {
                    for (i, c) in list.iter().enumerate() {
                        check_color_value(&format!("{}/colors/{}", path, i), c, errors);
                    }
                }
                Some(_) => errors.push(err(
                    &format!("{}/colors", path),
                    "渐变至少需要 2 个颜色断点",
                )),
                None => errors.push(err(
                    &format!("{}/colors", path),
                    "gradient 背景缺少 colors 数组",
                )),
            }
            if let Some(list) = obj.get("colors_dark").and_then(Value::as_array) {
                for (i, c) in list.iter().enumerate() {
                    check_color_value(&format!("{}/colors_dark/{}", path, i), c, errors);
                }
            }
            match obj.get("angle") {
                Some(Value::Number(n)) => {
                    let a = n.as_f64().unwrap_or(f64::NAN);
                    if !(0.0..=360.0).contains(&a) {
                        warn(
                            warnings,
                            &format!("{path}/angle"),
                            format!("{}/angle 建议取 0~360，当前为 {}", path, a),
                        );
                    }
                }
                Some(_) => errors.push(err(&format!("{}/angle", path), "angle 必须是数字")),
                None => {}
            }
        }
        "image" => {
            match obj.get("src") {
                Some(Value::String(s)) if !s.is_empty() => {}
                Some(_) => errors.push(err(&format!("{}/src", path), "src 必须是非空字符串")),
                None => errors.push(err(&format!("{}/src", path), "image 背景缺少 src")),
            }
            if let Some(f) = obj.get("fit") {
                match f.as_str() {
                    Some(s) if BACKGROUND_FITS.contains(&s) => {}
                    Some(s) => errors.push(err(
                        &format!("{}/fit", path),
                        format!("未知 fit 模式: {}", s),
                    )),
                    None => errors.push(err(&format!("{}/fit", path), "fit 必须是字符串")),
                }
            }
            for key in ["overlay_alpha", "overlay_alpha_dark"] {
                if let Some(a) = obj.get(key) {
                    match a.as_f64() {
                        Some(v) if (0.0..=1.0).contains(&v) => {}
                        Some(_) => errors.push(err(
                            &format!("{}/{}", path, key),
                            "遮罩透明度取值必须为 0~1",
                        )),
                        None => {
                            errors.push(err(&format!("{}/{}", path, key), "遮罩透明度必须是数字"))
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

fn expected_dark_key(kind: &str) -> &'static str {
    match kind {
        "solid" => "color_dark",
        "gradient" => "colors_dark",
        _ => "overlay_alpha_dark",
    }
}

fn validate_keyboard(
    config: &Value,
    errors: &mut Vec<ValidationError>,
    warnings: &mut Vec<ValidationError>,
) {
    let Some(keyboard) = config.get("keyboard") else {
        warn(
            warnings,
            "keyboard",
            "配置中没有 keyboard 段，将使用内置默认值",
        );
        return;
    };
    let Some(kb) = keyboard.as_object() else {
        errors.push(err("keyboard", "keyboard 必须是映射"));
        return;
    };

    // ── keyboard.actions：可复用动作预设（手势对象 {use: 预设名} 引用）──
    // 未定义 actions 时 presets 为空表——手势里的 use 引用一律无法解析，同样要告警
    let mut presets: Vec<String> = Vec::new();
    if let Some(actions) = kb.get("actions") {
        match actions.as_object() {
            Some(map) => {
                presets = map.keys().cloned().collect();
                for (name, def) in map {
                    let path = format!("keyboard/actions/{}", name);
                    if def
                        .as_object()
                        .and_then(|o| o.get("use"))
                        .and_then(Value::as_str)
                        .is_some()
                    {
                        warn(
                            warnings,
                            &path,
                            format!("{path}：动作预设内不能再用 use 引用其他预设（解析时 presets 为空）"),
                        );
                    }
                    validate_gesture(&path, def, errors, warnings);
                }
            }
            None => errors.push(err(
                "keyboard/actions",
                "actions 必须是映射（预设名 → 动作定义）",
            )),
        }
    }
    // use 引用存在性：所有非全局段（含自定义段 / *_tablet / 面板）手势里的 {use: xxx}
    const GLOBAL_KEYS: &[&str] = &["colors", "key", "shadow", "background", "fonts", "actions"];
    for (layout_name, section) in kb {
        if GLOBAL_KEYS.contains(&layout_name.as_str()) {
            continue;
        }
        let Some(keys) = section.get("keys").and_then(Value::as_object) else {
            continue;
        };
        for (key_id, binding) in keys {
            let Some(bind_obj) = binding.as_object() else {
                continue;
            };
            for slot in [
                "tap",
                "double_tap",
                "swipe_up",
                "swipe_down",
                "swipe_left",
                "swipe_right",
            ] {
                if let Some(use_name) = bind_obj
                    .get(slot)
                    .and_then(|g| g.get("use"))
                    .and_then(Value::as_str)
                {
                    if !presets.iter().any(|n| n == use_name) {
                        warn(warnings, &format!("keyboard/{layout_name}/keys/{key_id}/{slot}"), format!(
                            "keyboard/{layout_name}/keys/{key_id}/{slot}：引用了未知动作预设 \"{use_name}\"（keyboard.actions 未定义），该手势将不生效"
                        ));
                    }
                }
            }
            // long_press 单项直写 {use} 或 values 列表项 {use}
            if let Some(lp) = bind_obj.get("long_press") {
                if let Some(use_name) = lp.get("use").and_then(Value::as_str) {
                    if !presets.iter().any(|n| n == use_name) {
                        warn(warnings, &format!("keyboard/{layout_name}/keys/{key_id}/long_press"), format!(
                            "keyboard/{layout_name}/keys/{key_id}/long_press：引用了未知动作预设 \"{use_name}\"，该动作不生效"
                        ));
                    }
                }
                if let Some(values) = lp.get("values").and_then(Value::as_array) {
                    for (i, item) in values.iter().enumerate() {
                        if let Some(use_name) = item.get("use").and_then(Value::as_str) {
                            if !presets.iter().any(|n| n == use_name) {
                                warn(warnings, &format!("keyboard/{layout_name}/keys/{key_id}/long_press/values/{i}"), format!(
                                    "keyboard/{layout_name}/keys/{key_id}/long_press/values/{i}：引用了未知动作预设 \"{use_name}\"，该项不生效"
                                ));
                            }
                        }
                    }
                }
            }
        }
    }

    if let Some(glass) = kb.get("background") {
        if let Some(obj) = glass.as_object() {
            for (k, v) in obj {
                let path = format!("keyboard/background/{}", k);
                match k.as_str() {
                    "alpha" | "alpha_dark" => check_number_in(&path, v, 10.0, 100.0, errors),
                    "blur_radius" => check_number_in(&path, v, 0.0, 150.0, errors),
                    "corner_radius" => check_number_in(&path, v, 0.0, 96.0, errors),
                    other => warn(warnings, &path, format!("{path} 是未知字段（{other}）")),
                }
            }
        } else if !glass.is_null() {
            errors.push(err("keyboard/background", "background 必须是映射"));
        }
    }

    if let Some(colors) = kb.get("colors") {
        if let Some(map) = colors.as_object() {
            for &field in KEYBOARD_COLOR_FIELDS {
                let path = format!("keyboard/colors/{}", field);
                match map.get(field) {
                    Some(Value::Null) | None => {}
                    Some(v) => check_color_value(&path, v, errors),
                }
            }
        } else if !colors.is_null() {
            errors.push(err("keyboard/colors", "colors 必须是映射"));
        }
    }

    if let Some(key) = kb.get("key") {
        if let Some(obj) = key.as_object() {
            for (name, v) in obj {
                let path = format!("keyboard/key/{}", name);
                match name.as_str() {
                    "corner_radius" => check_number_in(&path, v, 0.0, 64.0, errors),
                    "spacing_x" | "spacing_y" => check_number_in(&path, v, 0.0, 24.0, errors),
                    "alpha" | "alpha_dark" => check_number_in(&path, v, 10.0, 100.0, errors),
                    "rim" => check_number_in(&path, v, 0.0, 1.0, errors),
                    "background_image"
                    | "background_image_dark"
                    | "background_image_special"
                    | "background_image_special_dark" => {
                        if !v.is_string() && !v.is_null() {
                            errors.push(err(
                                &path,
                                "键帽背景图必须是字符串（.9.png 相对 rime/ 路径）",
                            ));
                        }
                    }
                    name if is_keyboard_override(name) => {
                        if let Some(over) = v.as_object() {
                            for (k, sv) in over {
                                match k.as_str() {
                                    "corner_radius" => check_number_in(
                                        &format!("{}/{}", path, k),
                                        sv,
                                        0.0,
                                        64.0,
                                        errors,
                                    ),
                                    "spacing_x" | "spacing_y" => check_number_in(
                                        &format!("{}/{}", path, k),
                                        sv,
                                        0.0,
                                        24.0,
                                        errors,
                                    ),
                                    other => warn(
                                        warnings,
                                        &format!("{path}/{other}"),
                                        format!("{}/{} 是未知的键覆盖字段", path, other),
                                    ),
                                }
                            }
                        } else {
                            errors.push(err(&path, "键覆盖必须是映射"));
                        }
                    }
                    other => warn(
                        warnings,
                        &format!("keyboard/key/{other}"),
                        format!("keyboard/key/{other} 是未知字段"),
                    ),
                }
            }
        } else if !key.is_null() {
            errors.push(err("keyboard/key", "key 必须是映射"));
        }
    }

    if let Some(shadow) = kb.get("shadow") {
        if let Some(obj) = shadow.as_object() {
            if let Some(v) = obj.get("enabled") {
                if !v.is_boolean() {
                    errors.push(err("keyboard/shadow/enabled", "enabled 必须是布尔值"));
                }
            }
            for name in ["elevation", "shape_radius"] {
                if let Some(v) = obj.get(name) {
                    check_number_in(&format!("keyboard/shadow/{}", name), v, 0.0, 64.0, errors);
                }
            }
        } else if !shadow.is_null() {
            errors.push(err("keyboard/shadow", "shadow 必须是映射"));
        }
    }

    if let Some(fonts) = kb.get("fonts") {
        if let Some(obj) = fonts.as_object() {
            for (name, v) in obj {
                if !v.is_string() {
                    errors.push(err(
                        &format!("keyboard/fonts/{}", name),
                        "字体路径必须是字符串",
                    ));
                }
            }
        } else if !fonts.is_null() {
            errors.push(err("keyboard/fonts", "fonts 必须是映射"));
        }
    }

    // 布局 section：标准段 + 面板段 + *_tablet + 任意自定义段（非全局键且值为映射）
    for (layout_name, layout) in kb {
        if GLOBAL_KEYS.contains(&layout_name.as_str()) || !layout.is_object() {
            continue;
        }
        validate_layout(
            &format!("keyboard/{}", layout_name),
            layout,
            errors,
            warnings,
        );
    }
    if kb.get("qwerty").is_none() && kb.get("qwerty_en").is_none() {
        warn(
            warnings,
            "keyboard",
            "keyboard 未定义 qwerty / qwerty_en 布局",
        );
    }
}

/// `keyboard.key.<名>` 覆盖对象：六个键盘名 + `<名>_tablet` 平板整体替换。
fn is_keyboard_override(name: &str) -> bool {
    const NAMES: &[&str] = &[
        "qwerty",
        "qwerty_en",
        "t9",
        "number",
        "common_symbols",
        "symbol",
        "stroke",
        "handwriting",
    ];
    NAMES.contains(&name)
        || name
            .strip_suffix("_tablet")
            .is_some_and(|base| NAMES.contains(&base))
}

fn check_number_in(path: &str, v: &Value, min: f64, max: f64, errors: &mut Vec<ValidationError>) {
    match v.as_f64() {
        Some(n) if (min..=max).contains(&n) => {}
        Some(n) => errors.push(err(
            path,
            format!("取值应在 {}~{} 之间，当前为 {}", min, max, n),
        )),
        None => errors.push(err(path, format!("必须是数字，当前为 {}", v))),
    }
}

fn validate_layout(
    prefix: &str,
    layout: &Value,
    errors: &mut Vec<ValidationError>,
    warnings: &mut Vec<ValidationError>,
) {
    let Some(obj) = layout.as_object() else {
        errors.push(err(prefix, "布局必须是映射"));
        return;
    };

    // 段类型（缺省按段名推断）
    if let Some(t) = obj.get("type") {
        match t.as_str() {
            Some("full" | "t9" | "stroke" | "handwriting" | "columns") => {}
            Some(s) => errors.push(err(
                &format!("{}/type", prefix),
                format!("未知段类型: {s}（可选 full/t9/stroke/handwriting/columns）"),
            )),
            None => errors.push(err(&format!("{}/type", prefix), "type 必须是字符串")),
        }
    }

    if let Some(bl) = obj.get("button_layout") {
        match bl.as_str() {
            Some(s) if s == "standard" || s == "compact" => {}
            Some(s) => errors.push(err(
                &format!("{}/button_layout", prefix),
                format!("未知布局模式: {}（可选 standard/compact）", s),
            )),
            None => errors.push(err(
                &format!("{}/button_layout", prefix),
                "button_layout 必须是字符串",
            )),
        }
    }

    // schemas：声明使用此布局的输入方案（schema_id 数组），可选
    if let Some(schemas) = obj.get("schemas") {
        match schemas.as_array() {
            Some(list) => {
                for (i, sc) in list.iter().enumerate() {
                    if sc.as_str().map(|v| !v.is_empty()) != Some(true) {
                        errors.push(err(
                            &format!("{}/schemas/{}", prefix, i),
                            "schema id 必须是非空字符串",
                        ));
                    }
                }
            }
            None => errors.push(err(
                &format!("{}/schemas", prefix),
                "schemas 必须是字符串数组",
            )),
        }
    }

    // side_symbols（t9 / stroke / 自定义段；任意字符串数组）
    if let Some(symbols) = obj.get("side_symbols") {
        match symbols.as_array() {
            Some(list) => {
                for (i, item) in list.iter().enumerate() {
                    if item.as_str().is_none() {
                        errors.push(err(
                            &format!("{}/side_symbols/{}", prefix, i),
                            "快捷符号必须是字符串",
                        ));
                    }
                }
            }
            None => errors.push(err(
                &format!("{}/side_symbols", prefix),
                "side_symbols 必须是字符串数组",
            )),
        }
    }

    if let Some(keys) = obj.get("keys") {
        match keys.as_object() {
            Some(map) => {
                for (key_id, binding) in map {
                    validate_key_binding(
                        &format!("{}/keys/{}", prefix, key_id),
                        binding,
                        errors,
                        warnings,
                    );
                }
            }
            None => errors.push(err(&format!("{}/keys", prefix), "keys 必须是映射")),
        }
    }

    // layout：full: rows/columns/row_align；面板/T9: left/rows/right
    let Some(layout_val) = obj.get("layout") else {
        return;
    };
    let Some(lobj) = layout_val.as_object() else {
        if !layout_val.is_null() {
            errors.push(err(&format!("{}/layout", prefix), "layout 必须是映射"));
        }
        return;
    };

    if let Some(cols) = lobj.get("columns") {
        match cols.as_f64() {
            Some(n) if n > 0.0 => {}
            Some(_) => warn(
                warnings,
                &format!("{prefix}/layout/columns"),
                format!("{}/layout/columns ≤ 0，按未配置忽略", prefix),
            ),
            None => errors.push(err(
                &format!("{}/layout/columns", prefix),
                "columns 必须是数字",
            )),
        }
    }
    if let Some(align) = lobj.get("row_align") {
        match align.as_str() {
            Some(s) if s == "uniform" || s == "stretch" => {}
            Some(s) => errors.push(err(
                &format!("{}/layout/row_align", prefix),
                format!("未知对齐: {s}（可选 uniform/stretch）"),
            )),
            None => errors.push(err(
                &format!("{}/layout/row_align", prefix),
                "row_align 必须是字符串",
            )),
        }
    }

    for side in ["left", "right"] {
        let Some(side_val) = lobj.get(side) else {
            continue;
        };
        let Some(items) = side_val.as_array() else {
            errors.push(err(
                &format!("{}/layout/{}", prefix, side),
                format!("{side} 必须是数组（键柱/单键）"),
            ));
            continue;
        };
        for (i, item) in items.iter().enumerate() {
            match item {
                Value::String(s) if !s.is_empty() => {}
                Value::Number(_) => {}
                Value::Array(group) if !group.is_empty() => {
                    for (gi, g) in group.iter().enumerate() {
                        if g.as_str().map(|v| !v.is_empty()) != Some(true) && !g.is_number() {
                            errors.push(err(
                                &format!("{}/layout/{}/{}/{}", prefix, side, i, gi),
                                "键柱内必须是字符串",
                            ));
                        }
                    }
                }
                _ => errors.push(err(
                    &format!("{}/layout/{}/{}", prefix, side, i),
                    "键柱/单键必须是字符串或非空字符串数组",
                )),
            }
        }
    }

    let Some(rows_val) = lobj.get("rows") else {
        return;
    };
    let Some(rows) = rows_val.as_array() else {
        errors.push(err(&format!("{}/layout/rows", prefix), "rows 必须是数组"));
        return;
    };
    if rows.len() > 5 {
        warn(
            warnings,
            &format!("{prefix}/layout/rows"),
            format!("{}/layout/rows 超过 5 行，多出的行会被忽略", prefix),
        );
    }
    for (ri, row) in rows.iter().enumerate() {
        // 标量行（"- z, [x, c], v"）：字符串直接合法
        if row.is_string() {
            continue;
        }
        // 对象行：{ keys, align?, width? }
        if let Some(robj) = row.as_object() {
            if let Some(align) = robj.get("align") {
                match align.as_str() {
                    Some(s) if s == "uniform" || s == "stretch" => {}
                    Some(s) => errors.push(err(
                        &format!("{}/layout/rows/{}/align", prefix, ri),
                        format!("未知对齐: {s}（可选 uniform/stretch）"),
                    )),
                    None => errors.push(err(
                        &format!("{}/layout/rows/{}/align", prefix, ri),
                        "align 必须是字符串",
                    )),
                }
            }
            if let Some(width) = robj.get("width") {
                match width.as_f64() {
                    Some(n) if (0.0..=1.0).contains(&n) => {}
                    _ => warn(
                        warnings,
                        &format!("{prefix}/layout/rows/{ri}/width"),
                        format!("{}/layout/rows/{}/width 超出 0..1，将夹取", prefix, ri),
                    ),
                }
            }
            match robj.get("keys") {
                Some(Value::Array(items)) => {
                    validate_row_items(prefix, ri, items, errors);
                }
                Some(Value::String(_)) => {}
                _ => errors.push(err(
                    &format!("{}/layout/rows/{}", prefix, ri),
                    "对象行必须有 keys（数组/标量）",
                )),
            }
            continue;
        }
        let Some(key_ids) = row.as_array() else {
            errors.push(err(
                &format!("{}/layout/rows/{}", prefix, ri),
                "行必须是键位数组/标量行/对象行",
            ));
            continue;
        };
        validate_row_items(prefix, ri, key_ids, errors);
    }
}

/// 行内元素：标量键 id 或合并键组（子数组）。
fn validate_row_items(
    prefix: &str,
    ri: usize,
    key_ids: &[Value],
    errors: &mut Vec<ValidationError>,
) {
    for (ki, id) in key_ids.iter().enumerate() {
        match id {
            Value::Array(group) => {
                if group.is_empty() {
                    errors.push(err(
                        &format!("{}/layout/rows/{}/{}", prefix, ri, ki),
                        "合并键组不能为空",
                    ));
                }
                for g in group.iter() {
                    if g.as_str().map(|s| !s.is_empty()) != Some(true) && !g.is_number() {
                        errors.push(err(
                            &format!("{}/layout/rows/{}/{}", prefix, ri, ki),
                            "合并键组内必须是字符串",
                        ));
                    }
                }
            }
            Value::String(s) if !s.is_empty() => {
                let _ = s;
            }
            Value::Number(_) => {}
            _ => errors.push(err(
                &format!("{}/layout/rows/{}/{}", prefix, ri, ki),
                "键位必须是字符串",
            )),
        }
    }
}

fn validate_key_binding(
    prefix: &str,
    binding: &Value,
    errors: &mut Vec<ValidationError>,
    warnings: &mut Vec<ValidationError>,
) {
    let Some(obj) = binding.as_object() else {
        errors.push(err(prefix, "按键定义必须是映射"));
        return;
    };

    // Xime 3.0：tap / double_tap / 四向滑动都是手势，long_press 单独是 {display, values}
    for gesture in GESTURE_FIELDS.iter().filter(|g| **g != "long_press") {
        if let Some(v) = obj.get(*gesture) {
            validate_gesture(&format!("{}/{}", prefix, gesture), v, errors, warnings);
        }
    }

    // 键级可选 width：列宽比例（数字）
    if let Some(w) = obj.get("width") {
        match w.as_f64() {
            Some(n) if n > 0.0 && n <= 10.0 => {}
            _ => errors.push(err(
                &format!("{}/width", prefix),
                "width 必须是 0~10 之间的数字（列宽比例）",
            )),
        }
    }

    if let Some(lp) = obj.get("long_press") {
        match lp {
            Value::Array(_) => {
                warn(
                    warnings,
                    &format!("{prefix}/long_press"),
                    format!(
                        "{}：long_press 建议使用 {{display, values}} 对象写法",
                        prefix
                    ),
                );
                validate_long_press_values(
                    prefix,
                    &Value::Object([("values".to_string(), lp.clone())].into_iter().collect()),
                    errors,
                    warnings,
                );
            }
            Value::Object(_) => validate_long_press_values(prefix, lp, errors, warnings),
            _ => errors.push(err(
                &format!("{}/long_press", prefix),
                "long_press 必须是数组或对象",
            )),
        }
    }

    // 按键级外观/声音（v3.5+/v3.7+）：corner_radius / background(_dark) / text_color(_dark) / sound
    if let Some(cr) = obj.get("corner_radius") {
        check_number_in(&format!("{}/corner_radius", prefix), cr, 0.0, 64.0, errors);
    }
    for field in [
        "background",
        "background_dark",
        "text_color",
        "text_color_dark",
    ] {
        if let Some(v) = obj.get(field) {
            let ok = match v {
                Value::Number(n) => (0..=0xFFFF_FFFFu64).contains(&n.as_u64().unwrap_or(u64::MAX)),
                Value::String(s) => !s.trim().is_empty(),
                _ => false,
            };
            if !ok {
                errors.push(err(
                    &format!("{}/{}", prefix, field),
                    "颜色必须是 0xRRGGBB / 0xAARRGGBB / 主题 token 字符串",
                ));
            }
        }
    }
    if let Some(sound) = obj.get("sound") {
        if sound.as_str().is_none() && !sound.is_null() {
            errors.push(err(
                &format!("{}/sound", prefix),
                "sound 必须是字符串（内置名 / none / 相对路径）",
            ));
        }
    }
    if let Some(icon) = obj.get("icon") {
        if icon.as_str().is_none() && !icon.is_null() {
            errors.push(err(
                &format!("{}/icon", prefix),
                "icon 必须是字符串（相对 rime/ 的单色 SVG/PNG/WebP 路径）",
            ));
        }
    }

    // 未知按键字段提示（如 2.x 遗留的 when_composing / sticky / repeat）
    for k in obj.keys() {
        if !GESTURE_FIELDS.contains(&k.as_str())
            && k != "width"
            && !STYLE_FIELDS.contains(&k.as_str())
        {
            warn(warnings, &format!("{prefix}/{k}"), format!("{}/{} 是未知的按键字段（Xime 3.0 已移除 when_composing/sticky/repeat 等旧字段）", prefix, k));
        }
    }
}

fn validate_long_press_values(
    prefix: &str,
    lp: &Value,
    errors: &mut Vec<ValidationError>,
    warnings: &mut Vec<ValidationError>,
) {
    if let Some(d) = lp.get("display") {
        match d.as_str() {
            Some(s) if DISPLAY_MODES.contains(&s) => {}
            Some(s) => errors.push(err(
                &format!("{}/long_press/display", prefix),
                format!("未知 display 模式: {}", s),
            )),
            None => errors.push(err(
                &format!("{}/long_press/display", prefix),
                "display 必须是字符串",
            )),
        }
    }
    if let Some(values) = lp.get("values").and_then(Value::as_array) {
        if values.len() > 10 {
            warn(
                warnings,
                &format!("{prefix}/long_press/values"),
                format!("{}/long_press/values 超过 10 项，超出部分会被忽略", prefix),
            );
        }
        for (i, v) in values.iter().enumerate() {
            validate_gesture(
                &format!("{}/long_press/values/{}", prefix, i),
                v,
                errors,
                warnings,
            );
        }
    }
}

fn validate_gesture(
    path: &str,
    gesture: &Value,
    errors: &mut Vec<ValidationError>,
    warnings: &mut Vec<ValidationError>,
) {
    match gesture {
        // 简单字符串 = 按槽位默认动作（tap 为 send_rime，swipe/长按为 commit），显示也是它
        Value::String(_) => {}
        Value::Object(map) => {
            // use 引用 keyboard.actions 预设：其余字段被忽略（由调用方校验预设存在性）
            if let Some(use_name) = map.get("use").and_then(Value::as_str) {
                if use_name.is_empty() {
                    errors.push(err(path, "use 不能为空（引用 keyboard.actions 预设名）"));
                }
                return;
            }
            if let Some(label) = map.get("label") {
                // label 支持字符串或字符串数组（数组按多行显示，解析为 join("\n")）
                match label {
                    Value::String(_) => {}
                    Value::Array(items) if items.iter().all(|i| i.is_string()) => {}
                    _ => errors.push(err(path, "label 必须是字符串或字符串数组（多行显示）")),
                }
            }
            if let Some(icon) = map.get("icon") {
                if !icon.is_string() {
                    errors.push(err(path, "icon 必须是字符串"));
                }
            }
            // repeat：长按项按住连发标记（如 delete 长按重复删）
            if let Some(r) = map.get("repeat") {
                if !r.is_boolean() {
                    errors.push(err(path, "repeat 必须是布尔值（长按连发标记）"));
                }
            }
            if let Some(action) = map.get("action") {
                if action.is_null() {
                    // 显式 null = 无动作（如笔画键 `tap: {action: null, bubble: false}`）
                } else {
                    match action.as_str() {
                        Some(a) if GESTURE_ACTIONS.contains(&a) => match a {
                            "command" => match map.get("value").and_then(Value::as_str) {
                                Some(v) if COMMAND_VALUES.contains(&v) => {}
                                Some(v) => warn(
                                    warnings,
                                    &format!("{path}/value"),
                                    format!(
                                        "{}：未知 command 值 {}（内置命令: {}）",
                                        path,
                                        v,
                                        COMMAND_VALUES.join(", ")
                                    ),
                                ),
                                None => {
                                    errors.push(err(path, "action=command 时必须提供 value 命令名"))
                                }
                            },
                            "switch_route" => match map.get("value").and_then(Value::as_str) {
                                Some(v) if SWITCH_ROUTE_VALUES.contains(&v) => {}
                                Some(v) => warn(
                                    warnings,
                                    &format!("{path}/value"),
                                    format!(
                                        "{}：未知 switch_route 值 {}（可选 {}）",
                                        path,
                                        v,
                                        SWITCH_ROUTE_VALUES.join(", ")
                                    ),
                                ),
                                None => warn(
                                    warnings,
                                    path,
                                    format!("{}：switch_route 未指定 value 面板", path),
                                ),
                            },
                            "repeat_space" => {
                                if let Some(v) = map.get("value") {
                                    if v.as_f64().is_none()
                                        && v.as_str().map(|s| s.parse::<i64>().is_ok())
                                            != Some(true)
                                    {
                                        errors.push(err(
                                            path,
                                            "repeat_space 的 value 必须是数字（次数，默认 5）",
                                        ));
                                    }
                                }
                            }
                            _ => {}
                        },
                        // Xime 对未知动作按“仅显示不执行”降级处理，因此这里给警告而非错误
                        Some(a) => warn(
                            warnings,
                            &format!("{path}/action"),
                            format!(
                                "{}：未知动作 {}（可选 {}），该手势将只显示不执行",
                                path,
                                a,
                                GESTURE_ACTIONS.join("/")
                            ),
                        ),
                        None => errors.push(err(path, "action 必须是字符串")),
                    }
                }
            }
            if let Some(d) = map.get("display") {
                match d.as_str() {
                    Some(s) if DISPLAY_MODES.contains(&s) => {}
                    Some(s) => errors.push(err(
                        path,
                        format!("未知 display 模式: {}（可选 key/bubble/both）", s),
                    )),
                    None => errors.push(err(path, "display 必须是字符串")),
                }
            }
            // bubble：独立控制运行时是否弹气泡（默认 true），与 display 互不影响
            if let Some(b) = map.get("bubble") {
                if !b.is_boolean() {
                    errors.push(err(path, "bubble 必须是布尔值"));
                }
            }
        }
        _ => errors.push(err(
            path,
            "手势必须是字符串或 {label, action, value, display} 对象",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// metadata.platform：标量 android 静默；harmonyos/数组放行；未知值告警。
    #[test]
    fn platform_scalar_array_warns() {
        let platform_warns = |p: Value| {
            let cfg = json!({"metadata": {"platform": p}});
            validate(&cfg)
                .warnings
                .into_iter()
                .filter(|w| w.message.contains("metadata/platform"))
                .collect::<Vec<_>>()
        };
        assert!(platform_warns(json!("android")).is_empty());
        assert!(platform_warns(json!("harmonyos")).is_empty());
        assert!(platform_warns(json!(["android", "harmonyos"])).is_empty());
        assert_eq!(platform_warns(json!("ios")).len(), 1);
        let w = platform_warns(json!(["android", "ios"]));
        assert!(w.iter().any(|x| x.message.contains("ios")), "{w:?}");
    }
}
