use crate::model::{FieldDescriptor, FieldType, ValidationRule};
use serde_json::Value;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("YAML 解析错误: {0}")]
    YamlParse(String),

    #[error("JSON 解析错误: {0}")]
    JsonParse(String),

    #[error("YAML 序列化错误: {0}")]
    YamlSerialize(String),

    #[error("校验错误: {0}")]
    Validation(String),
}

impl ConfigError {
    /// 单行摘要：首个非空行。saphyr 解析错误带多行代码框（错误行 + `-->`
    /// 定位 + 上下行摘录）；UI 错误条/状态栏/校验行只显一行，完整版走
    /// 校验页签与 CLI `--json`。
    pub fn summary(&self) -> String {
        self.to_string()
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim()
            .to_string()
    }
}

/// 与 Xime 输入法的 kaml（snakeyaml-engine，YAML 1.2 core schema）对齐的解析选项：
/// 只有 true/false 是布尔，`y`/`n`/`yes`/`no`/`on`/`off` 保持字符串——
/// 布局行里的键位 id `y`、`n` 才不会被误判成布尔值。
fn yaml_options() -> serde_saphyr::Options {
    serde_saphyr::options! {
        strict_booleans: true,
        duplicate_keys: serde_saphyr::DuplicateKeyPolicy::LastWins,
    }
}

/// YAML 文本 → serde_json::Value（保留字段顺序与全部未知字段，无类型化模型丢数据问题）。
pub fn yaml_to_value(yaml_str: &str) -> Result<Value, ConfigError> {
    let value: Value = serde_saphyr::from_str_with_options(yaml_str, yaml_options())
        .map_err(|e| ConfigError::YamlParse(e.to_string()))?;
    match value {
        Value::Object(_) => Ok(value),
        Value::Null => Err(ConfigError::YamlParse("配置为空".into())),
        _ => Err(ConfigError::YamlParse("根节点必须是映射".into())),
    }
}

pub fn yaml_to_json(yaml_str: &str) -> Result<String, ConfigError> {
    let value = yaml_to_value(yaml_str)?;
    serde_json::to_string(&value).map_err(|e| ConfigError::JsonParse(e.to_string()))
}

pub fn json_to_value(json_str: &str) -> Result<Value, ConfigError> {
    serde_json::from_str(json_str).map_err(|e| ConfigError::JsonParse(e.to_string()))
}

/// 配置 JSON → YAML 文本（仅在导入/导出边界调用）。
/// 保持 saphyr 默认 2 空格缩进：其 emitter 在 indent_step≠2 时对嵌套序列
/// （如 layout.rows 的二维数组）会输出错误缩进，只能用默认值保证正确性。
pub fn value_to_yaml(value: &Value) -> Result<String, ConfigError> {
    let mut yaml =
        serde_saphyr::to_string(value).map_err(|e| ConfigError::YamlSerialize(e.to_string()))?;
    if !yaml.ends_with('\n') {
        yaml.push('\n');
    }
    Ok(hex_color_values(&flow_sequences(&yaml)))
}

/// 序列折叠为 flow 风格（模板同款）：
/// `- - a\n  - b` → `  - [a, b]`；T9 合并键三维 → `- [[q, w], [e, r]]`。
/// 仅折**纯标量/可递归折叠**的项；映射项 / 块标量 / 含冒号值安全退出（原样）。
/// 输出项缩进 +2（对齐模板 `rows:` 下 `- [` 手写风格）。
fn flow_sequences(yaml: &str) -> String {
    let lines: Vec<&str> = yaml.split('\n').collect();
    let mut out = String::with_capacity(yaml.len());
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if i + 1 == lines.len() && line.is_empty() {
            break; // split 尾随空元素
        }
        if let Some((ind, rest)) = dash_head(line) {
            // 项跨度：本行 + 后续更深缩进线（直到下一个同级项/更浅线）
            let mut j = i + 1;
            while j < lines.len() {
                let l = lines[j];
                if l.is_empty() {
                    break;
                }
                let lws = l.len() - l.trim_start().len();
                if lws > ind.len() {
                    j += 1;
                } else {
                    break;
                }
            }
            if let Some(flow) = fold_item(ind, rest, &lines[i + 1..j]) {
                out.push_str(&format!("{ind}  - {flow}\n"));
                i = j;
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
        i += 1;
    }
    out
}

/// `{I}- …` 头行 → (indent, dash 后内容)。
fn dash_head(line: &str) -> Option<(&str, &str)> {
    let ws = line.len() - line.trim_start().len();
    let ind = &line[..ws];
    let rest = line[ws..].strip_prefix("- ")?;
    Some((ind, rest))
}

/// 折叠单项：`rest`（已剥一层 `- `）+ 更深续行。
/// `- x` 开头 = 嵌套序列（首成员同行内联）；标量且无续行 = 叶子；其余退出。
fn fold_item(ind: &str, rest: &str, cont: &[&str]) -> Option<String> {
    let Some(inline) = rest.strip_prefix("- ") else {
        return if cont.is_empty() && simple_scalar(rest) {
            Some(rest.to_string())
        } else {
            None
        };
    };
    {
        let inner = format!("{ind}  ");
        // 首内联成员的续行 = 开头连续「比 inner 更深」的行
        let mut k = 0;
        while k < cont.len() {
            let lws = cont[k].len() - cont[k].trim_start().len();
            if lws > inner.len() {
                k += 1;
            } else {
                break;
            }
        }
        let mut items = vec![fold_item(&inner, inline, &cont[..k])?];
        // 后续成员：恰好 inner 缩进 + "- "（各自可带更深续行）
        let mut j = k;
        while j < cont.len() {
            let Some(r2) = cont[j]
                .strip_prefix(inner.as_str())
                .and_then(|r| r.strip_prefix("- "))
            else {
                break;
            };
            j += 1;
            let mut m = j;
            while m < cont.len() {
                let lws = cont[m].len() - cont[m].trim_start().len();
                if lws > inner.len() {
                    m += 1;
                } else {
                    break;
                }
            }
            items.push(fold_item(&inner, r2, &cont[j..m])?);
            j = m;
        }
        Some(format!("[{}]", items.join(", ")))
    }
}

/// flow 项安全性：非空、非嵌套序列、非映射（无 ": "/":" 结尾）、非块标量。
fn simple_scalar(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with("- ")
        && !s.contains(": ")
        && !s.ends_with(':')
        && !s.starts_with('|')
        && !s.starts_with('>')
}

/// 颜色键（键名含 `color`：`color`/`color_dark`/`*_color`/`*_color_dark`）
/// 十进制 → `0x` 十六进制——与基座 YAML 同风格（`primary_color: 0x8F73E2`），
/// 人眼可读；回读同一整数。仅转换 0..=0xFFFFFFFF 的整数（`dynamic_color: true`、
/// `color_scheme: 名称` 等解析失败原样保留）。
fn hex_color_values(yaml: &str) -> String {
    let mut out = String::with_capacity(yaml.len());
    for line in yaml.split_inclusive('\n') {
        let Some(idx) = line.find(": ") else {
            out.push_str(line);
            continue;
        };
        let key = &line[..idx];
        let val = &line[idx + 2..];
        if !key.contains("color") {
            out.push_str(line);
            continue;
        }
        let trimmed = val.trim_end_matches(['\n', '\r', ' ']);
        let Ok(n) = trimmed.parse::<u64>() else {
            out.push_str(line);
            continue;
        };
        if n > 0xFFFF_FFFF {
            out.push_str(line);
            continue;
        }
        out.push_str(&line[..idx + 2]);
        let hex = format!("0x{n:0width$X}", width = if n <= 0xFF_FFFF { 6 } else { 8 });
        out.push_str(&hex);
        out.push_str(&val[trimmed.len()..]);
    }
    out
}

pub fn json_to_yaml(json_str: &str) -> Result<String, ConfigError> {
    let value = json_to_value(json_str)?;
    value_to_yaml(&value)
}

/// 通用表单字段描述符。`section` 供 UI 分组；
/// 配色方案内的字段用 `{id}` 占位，UI 渲染时替换为具体方案 id。
pub fn get_field_descriptors() -> Vec<FieldDescriptor> {
    use FieldType::{Boolean, Color, Number, Select, StringList, Text};

    let mut fields = vec![
        // ── 元数据 ──
        FieldDescriptor::new(
            "/metadata/app_name",
            "应用名",
            "metadata",
            Text,
            "应用显示名称",
            "Xime",
        )
        .with_validation(ValidationRule::NonEmpty),
        FieldDescriptor::new(
            "/metadata/app_version",
            "版本约束",
            "metadata",
            Text,
            "支持的 Xime 版本，支持 >=/<=/>/</^/~ 前缀",
            ">=2.5.0",
        )
        .with_validation(ValidationRule::Version),
        FieldDescriptor::new(
            "/metadata/platform",
            "平台",
            "metadata",
            Select,
            "目标平台（可多选；多选落盘为数组）",
            "android",
        )
        .with_options(vec!["android".into(), "harmonyos".into()]),
        FieldDescriptor::new(
            "/metadata/config_version",
            "配置版本",
            "metadata",
            Number,
            "配置结构版本号",
            "1",
        )
        .with_validation(ValidationRule::RangeInt(1, 9999)),
        FieldDescriptor::new(
            "/metadata/generator",
            "生成器",
            "metadata",
            Text,
            "生成器标识",
            "Xime Config Generator",
        ),
        FieldDescriptor::new(
            "/metadata/modified_time",
            "修改时间",
            "metadata",
            Text,
            "YYYY-MM-DD",
            "",
        ),
        FieldDescriptor::new(
            "/xime_index/base_urls",
            "索引端点",
            "metadata",
            StringList,
            "市场下载端点，末尾建议 /；空/缺省回退基座",
            "https://index.ximei.me/",
        ),
        // ── 样式 ──
        FieldDescriptor::new(
            "/style/dark_mode",
            "显示模式",
            "style",
            Select,
            "数字 0/1/2 落盘（浅色 / 深色 / 跟随系统）",
            "2",
        )
        .with_options(vec!["0".into(), "1".into(), "2".into()]),
        FieldDescriptor::new(
            "/style/color_scheme/light",
            "浅色主题",
            "style",
            Text,
            "内置主题 id / color_schemes 中的 id / dynamic",
            "lavender_purple",
        ),
        FieldDescriptor::new(
            "/style/color_scheme/dark",
            "深色主题",
            "style",
            Text,
            "深色模式下使用的主题 id",
            "slate_gray",
        ),
        FieldDescriptor::new(
            "/style/inherit_default_color_schemes",
            "继承内置默认配色",
            "style",
            Boolean,
            "custom 声明 color_schemes 时主题设置是否同时保留内置默认配色（Xime 主题设置行为）",
            "false",
        ),
    ];

    // ── 样式（PC-only 字段；Android 解析器忽略但保留可编辑）──
    fields.push(FieldDescriptor::new(
        "/style/font_size",
        "基础字号（PC 生效）",
        "style",
        Number,
        "文档标注仅 PC 生效；Android 忽略",
        "14",
    ));
    fields.push(FieldDescriptor::new(
        "/style/candidate_count",
        "候选数量（PC 生效）",
        "style",
        Number,
        "示例 5",
        "5",
    ));
    fields.push(FieldDescriptor::new(
        "/style/show_code_hint",
        "显示编码提示（PC 生效）",
        "style",
        Boolean,
        "示例 true",
        "true",
    ));
    fields.push(FieldDescriptor::new(
        "/style/horizontal",
        "横向候选（PC 生效）",
        "style",
        Boolean,
        "示例 true",
        "true",
    ));
    fields.push(FieldDescriptor::new(
        "/correction/schemas",
        "邻键纠错方案",
        "advanced",
        StringList,
        "非视觉；并集追加（基座 ∪ custom）",
        "",
    ));
    fields.push(FieldDescriptor::new(
        "/fuzzy_pinyin/schemas",
        "模糊拼音方案",
        "advanced",
        StringList,
        "非视觉；并集追加（基座 ∪ custom）",
        "",
    ));

    // ── 候选栏图标自定义（顶层段，Q-34）──
    for (path, label, field_type, description, default) in [
        (
            "/candidate_bar_icons/logo",
            "候选栏 logo",
            Text,
            "相对 rime/ 路径（PNG/WebP/JPG/SVG）；高 22dp 宽按比例最长 2.5 倍；失败回退内置",
            "",
        ),
        (
            "/candidate_bar_icons/logo_dark",
            "候选栏 logo（暗色）",
            Text,
            "未配置复用 logo",
            "",
        ),
        (
            "/candidate_bar_icons/logo_background",
            "logo 圆形按钮底",
            Boolean,
            "自定义 logo 是否套圆形按钮底",
            "false",
        ),
        (
            "/candidate_bar_icons/toolbar_icon_tint",
            "工具栏图标随主题着色",
            Boolean,
            "false = 原图显示",
            "false",
        ),
        (
            "/candidate_bar_icons/toolbar_icons",
            "工具栏图标映射",
            Text,
            "按按钮 id 覆盖（emoji/clipboard/schema/…/hide_keyboard）；{id: 路径}，字段级按 id 合并",
            "",
        ),
        (
            "/candidate_bar_icons/toolbar_icons_dark",
            "工具栏图标映射（暗色）",
            Text,
            "可选，按 id 覆盖",
            "",
        ),
    ] {
        fields.push(FieldDescriptor::new(
            path,
            label,
            "candidate_bar",
            field_type,
            description,
            default,
        ));
    }

    // ── 键盘颜色（12 项）──
    let colors: &[(&str, &str, &str)] = &[
        ("key_bg_color", "按键底色（浅色）", "0xFFFFFF"),
        ("key_bg_color_dark", "按键底色（深色）", "0x60FFFFFF"),
        ("special_key_bg_color", "特殊键底色（浅色）", ""),
        ("special_key_bg_color_dark", "特殊键底色（深色）", ""),
        ("candidate_bar_bg_color", "候选栏底色（浅色）", ""),
        ("candidate_bar_bg_color_dark", "候选栏底色（深色）", ""),
        ("key_text_color", "按键文字色（浅色）", "0x202124"),
        ("key_text_color_dark", "按键文字色（深色）", "0xE8EAED"),
        ("candidate_text_color", "候选文字色（浅色）", "0x202124"),
        (
            "candidate_text_color_dark",
            "候选文字色（深色）",
            "0xE8EAED",
        ),
        ("keyboard_bg_color", "键盘背景后备色（浅色）", ""),
        ("keyboard_bg_color_dark", "键盘背景后备色（深色）", ""),
    ];
    for (name, label, default) in colors {
        fields.push(
            FieldDescriptor::new(
                &format!("/keyboard/colors/{}", name),
                label,
                "keyboard_colors",
                Color,
                "0xRRGGBB 或带 alpha 的 0xAARRGGBB",
                default,
            )
            .with_validation(ValidationRule::Color),
        );
    }

    // ── 键盘玻璃/底板（keyboard.background，v3.6.0+；内部类 KeyboardGlassConfig）──
    fields.push(
        FieldDescriptor::new(
            "/keyboard/background/alpha",
            "底板不透明度（亮色）",
            "keyboard_background",
            Number,
            "10–100%；对纯色/渐变/图片底一律生效",
            "100",
        )
        .with_validation(ValidationRule::RangeInt(10, 100)),
    );
    fields.push(
        FieldDescriptor::new(
            "/keyboard/background/alpha_dark",
            "底板不透明度（暗色）",
            "keyboard_background",
            Number,
            "10–100%；缺省沿用亮色 alpha",
            "",
        )
        .with_validation(ValidationRule::RangeInt(10, 100)),
    );
    fields.push(
        FieldDescriptor::new(
            "/keyboard/background/blur_radius",
            "窗口模糊半径 (px)",
            "keyboard_background",
            Number,
            "0–150；Android 12+ 且系统允许才生效",
            "0",
        )
        .with_validation(ValidationRule::RangeInt(0, 150)),
    );
    fields.push(
        FieldDescriptor::new(
            "/keyboard/background/corner_radius",
            "键盘顶部圆角 (dp)",
            "keyboard_background",
            Number,
            "0–96；仅顶部两角，底部贴屏幕边不圆角",
            "0",
        )
        .with_validation(ValidationRule::RangeInt(0, 96)),
    );

    // ── 按键形状 ──
    fields.push(
        FieldDescriptor::new(
            "/keyboard/key/corner_radius",
            "按键圆角半径 (dp)",
            "keyboard_key",
            Number,
            "按键圆角，默认 8",
            "8",
        )
        .with_validation(ValidationRule::RangeInt(0, 20)),
    );
    fields.push(
        FieldDescriptor::new(
            "/keyboard/key/spacing_x",
            "按键横向间距 (dp)",
            "keyboard_key",
            Number,
            "默认 2",
            "2",
        )
        .with_validation(ValidationRule::RangeFloat(0.0, 8.0)),
    );
    fields.push(
        FieldDescriptor::new(
            "/keyboard/key/spacing_y",
            "按键纵向间距 (dp)",
            "keyboard_key",
            Number,
            "默认 4.25，横屏 2",
            "4.25",
        )
        .with_validation(ValidationRule::RangeFloat(0.0, 10.0)),
    );

    fields.push(
        FieldDescriptor::new(
            "/keyboard/key/alpha",
            "键帽不透明度上限（亮色）",
            "keyboard_key",
            Number,
            "10–100%；只压低不抬高；<100 判定玻璃态（阴影禁用）",
            "100",
        )
        .with_validation(ValidationRule::RangeInt(10, 100)),
    );
    fields.push(
        FieldDescriptor::new(
            "/keyboard/key/alpha_dark",
            "键帽不透明度上限（暗色）",
            "keyboard_key",
            Number,
            "10–100%；缺省沿用 alpha",
            "",
        )
        .with_validation(ValidationRule::RangeInt(10, 100)),
    );
    fields.push(
        FieldDescriptor::new(
            "/keyboard/key/rim",
            "玻璃高光边强度",
            "keyboard_key",
            Number,
            "0–1；玻璃态上下两条高光边（左右留空）",
            "0",
        )
        .with_validation(ValidationRule::RangeFloat(0.0, 1.0)),
    );
    for (path, label, note) in [
        (
            "/keyboard/key/background_image",
            "键帽背景图",
            "相对 rime/ 的 .9.png 路径；先铺纯色键帽底再叠图，透明区露出底色",
        ),
        (
            "/keyboard/key/background_image_dark",
            "键帽背景图（暗色）",
            "暗色模式键帽背景图；未配置沿用 background_image",
        ),
        (
            "/keyboard/key/background_image_special",
            "功能键专用键帽图",
            "特殊功能键（shift/delete/enter 等）专用；未配置回退 background_image",
        ),
        (
            "/keyboard/key/background_image_special_dark",
            "功能键专用键帽图（暗色）",
            "未配置回退 background_image_special",
        ),
    ] {
        fields.push(FieldDescriptor::new(
            path,
            label,
            "keyboard_key",
            Text,
            note,
            "",
        ));
    }
    for kb in [
        "qwerty",
        "qwerty_en",
        "t9",
        "number",
        "common_symbols",
        "symbol",
        "stroke",
        "handwriting",
        "qwerty_tablet",
        "qwerty_en_tablet",
        "t9_tablet",
        "number_tablet",
        "common_symbols_tablet",
        "stroke_tablet",
        "handwriting_tablet",
    ] {
        for (field, label, default, rule) in [
            (
                "corner_radius",
                "按键圆角覆盖 (dp)",
                "8",
                ValidationRule::RangeInt(0, 64),
            ),
            (
                "spacing_x",
                "按键横向间距覆盖 (dp)",
                "2",
                ValidationRule::RangeFloat(0.0, 24.0),
            ),
            (
                "spacing_y",
                "按键纵向间距覆盖 (dp)",
                "4.25",
                ValidationRule::RangeFloat(0.0, 24.0),
            ),
        ] {
            fields.push(
                FieldDescriptor::new(
                    &format!("/keyboard/key/{kb}/{field}"),
                    &format!("{label}（{kb}）"),
                    "keyboard_key",
                    Number,
                    "按键盘覆盖；<名>_tablet 仅平板生效（整体替换基础条目）",
                    default,
                )
                .with_validation(rule),
            );
        }
    }

    // ── 阴影 ──
    fields.push(FieldDescriptor::new(
        "/keyboard/shadow/enabled",
        "启用按键阴影",
        "keyboard_shadow",
        Boolean,
        "是否绘制按键阴影",
        "true",
    ));
    fields.push(
        FieldDescriptor::new(
            "/keyboard/shadow/elevation",
            "阴影高度 (dp)",
            "keyboard_shadow",
            Number,
            "默认 0.5",
            "0.5",
        )
        .with_validation(ValidationRule::RangeFloat(0.0, 16.0)),
    );

    fields.push(
        FieldDescriptor::new(
            "/keyboard/shadow/shape_radius",
            "阴影圆角 (dp)",
            "keyboard_shadow",
            Number,
            "默认 8；未写 key.corner_radius 时回退作键圆角",
            "8",
        )
        .with_validation(ValidationRule::RangeInt(0, 64)),
    );

    // ── 字体 ──
    let fonts: &[(&str, &str)] = &[
        ("key_font", "按键字体"),
        ("key_label_font", "字根标签字体"),
        ("candidate_font", "候选字体"),
        ("comment_font", "注释字体"),
    ];
    for (name, label) in fonts {
        fields.push(FieldDescriptor::new(
            &format!("/keyboard/fonts/{}", name),
            label,
            "keyboard_fonts",
            Text,
            "空 = 系统默认；相对路径基于 rime/ 目录",
            "",
        ));
    }

    // ── 布局 ──
    fields.push(
        FieldDescriptor::new(
            "/keyboard/qwerty/button_layout",
            "中文 26 键布局模式",
            "keyboard_layout",
            Select,
            "standard=主文字居中，compact=主文字左上",
            "standard",
        )
        .with_options(vec!["standard".into(), "compact".into()]),
    );
    fields.push(
        FieldDescriptor::new(
            "/keyboard/qwerty_en/button_layout",
            "英文 26 键布局模式",
            "keyboard_layout",
            Select,
            "standard=主文字居中，compact=主文字左上",
            "standard",
        )
        .with_options(vec!["standard".into(), "compact".into()]),
    );
    fields.push(FieldDescriptor::new(
        "/keyboard/t9/side_symbols",
        "九键左侧快捷符号",
        "keyboard_layout",
        StringList,
        "长度不限，超过 4 个可滚动",
        "",
    ));

    // ── 键盘段模板（{section} 任意段名；{key} 键 id）──
    #[allow(clippy::type_complexity)]
    let sections: &[(&str, &str, FieldType, &str, &str, Option<Vec<String>>)] = &[
        (
            "/keyboard/{section}/type",
            "段类型",
            Select,
            "full/t9/stroke/handwriting/columns；缺省按段名推断",
            "",
            Some(vec![
                "full".into(),
                "t9".into(),
                "stroke".into(),
                "handwriting".into(),
                "columns".into(),
            ]),
        ),
        (
            "/keyboard/{section}/schemas",
            "绑定输入方案",
            StringList,
            "schema id 列表；并集追加（同一 schema 后声明者生效）",
            "",
            None,
        ),
        (
            "/keyboard/{section}/button_layout",
            "键面布局模式",
            Select,
            "仅 full 段：standard=居中 / compact=左上",
            "standard",
            Some(vec!["standard".into(), "compact".into()]),
        ),
        (
            "/keyboard/{section}/layout/columns",
            "参考列数",
            Number,
            "uniform 行宽 = 行键数 / columns",
            "",
            None,
        ),
        (
            "/keyboard/{section}/layout/row_align",
            "行对齐",
            Select,
            "uniform=按列宽居中 / stretch=铺满",
            "uniform",
            Some(vec!["uniform".into(), "stretch".into()]),
        ),
        (
            "/keyboard/{section}/layout/rows",
            "行布局",
            Text,
            "数组行/对象行 {keys,align,width}/标量行/合并键组 [[q,w]]；最多 5 行（可视化编辑走布局页签）",
            "",
            None,
        ),
        (
            "/keyboard/{section}/layout/left",
            "左列（columns/T9）",
            Text,
            "键柱/单键数组：标量=单键，子数组=纵向键柱",
            "",
            None,
        ),
        (
            "/keyboard/{section}/layout/right",
            "右列（columns/T9）",
            Text,
            "键柱/单键数组", 
            "",
            None,
        ),
        (
            "/keyboard/{section}/side_symbols",
            "左侧快捷符号（T9/笔画）",
            StringList,
            "整段替换；≤4 等分，>4 滚动",
            "",
            None,
        ),
        (
            "/keyboard/{section}/keys/{key}/tap",
            "点按",
            Text,
            "字符串简写 / {action,value,label,icon,display,bubble,composition,use}",
            "",
            None,
        ),
        (
            "/keyboard/{section}/keys/{key}/double_tap",
            "双击（仅 shift 生效）",
            Text,
            "同 tap；仅 shift 系列键双击生效",
            "",
            None,
        ),
        (
            "/keyboard/{section}/keys/{key}/long_press",
            "长按",
            Text,
            "{display?, values: [...]}（≤10 项）或单项直写 {action,value,label,icon,use} + bubble:false",
            "",
            None,
        ),
        (
            "/keyboard/{section}/keys/{key}/swipe_up",
            "上滑",
            Text,
            "同 tap；缺省 commit",
            "",
            None,
        ),
        (
            "/keyboard/{section}/keys/{key}/swipe_down",
            "下滑",
            Text,
            "同 tap；缺省 commit",
            "",
            None,
        ),
        (
            "/keyboard/{section}/keys/{key}/swipe_left",
            "左滑",
            Text,
            "同 tap；未配时横向滑动默认移光标",
            "",
            None,
        ),
        (
            "/keyboard/{section}/keys/{key}/swipe_right",
            "右滑",
            Text,
            "同 tap；未配时横向滑动默认移光标",
            "",
            None,
        ),
        (
            "/keyboard/{section}/keys/{key}/icon",
            "按键图标",
            Text,
            "内置图标名 / 相对 rime/ 路径（单色 SVG/PNG/WebP）；仅写 icon = 外观覆盖保留手势（Q-35）",
            "",
            None,
        ),
        (
            "/keyboard/{section}/keys/{key}/width",
            "键宽权重",
            Number,
            ">0 生效；≤0 忽略；缺省字母 1 / 功能键内置默认",
            "",
            None,
        ),
        (
            "/keyboard/{section}/keys/{key}/corner_radius",
            "按键圆角 (dp)",
            Number,
            "v3.5.0+；T9/笔画不支持",
            "",
            None,
        ),
        (
            "/keyboard/{section}/keys/{key}/background",
            "按键底色（浅色）",
            Color,
            "v3.5.0+；六位/八位 hex 或主题 token",
            "",
            None,
        ),
        (
            "/keyboard/{section}/keys/{key}/background_dark",
            "按键底色（深色）",
            Color,
            "v3.7.0+",
            "",
            None,
        ),
        (
            "/keyboard/{section}/keys/{key}/text_color",
            "按键文字色（浅色）",
            Color,
            "v3.7.0+",
            "",
            None,
        ),
        (
            "/keyboard/{section}/keys/{key}/text_color_dark",
            "按键文字色（深色）",
            Color,
            "v3.7.0+",
            "",
            None,
        ),
        (
            "/keyboard/{section}/keys/{key}/sound",
            "按键音效",
            Text,
            "内置名 / none / 相对 rime/ 路径",
            "",
            None,
        ),
    ];
    for (path, label, ft, desc, default, options) in sections {
        let mut d = FieldDescriptor::new(path, label, "keyboard_section", *ft, desc, default);
        if let Some(opts) = options {
            d = d.with_options(opts.clone());
        }
        if matches!(ft, Number) {
            d = d.with_validation(ValidationRule::RangeFloat(-1.0, 100.0));
        } else if matches!(ft, Color) {
            d = d.with_validation(ValidationRule::Color);
        }
        fields.push(d);
    }

    // ── 动作预设（keyboard.actions.<name>）──
    let actions = crate::gesture::GESTURE_ACTIONS;
    fields.push(
        FieldDescriptor::new(
            "/keyboard/actions/{name}/action",
            "动作",
            "keyboard_actions",
            Select,
            "GestureAction 全集；缺省 commit",
            "commit",
        )
        .with_options(actions.iter().map(|s| s.to_string()).collect()),
    );
    fields.push(FieldDescriptor::new(
        "/keyboard/actions/{name}/value",
        "动作值",
        "keyboard_actions",
        Text,
        "command 命令名 / commit 文本 / select_candidate 序号等",
        "",
    ));
    fields.push(FieldDescriptor::new(
        "/keyboard/actions/{name}/label",
        "显示标签",
        "keyboard_actions",
        Text,
        "字符串或字符串数组（多行）",
        "",
    ));
    fields.push(FieldDescriptor::new(
        "/keyboard/actions/{name}/icon",
        "图标",
        "keyboard_actions",
        Text,
        "@ 前缀内置图标 token",
        "",
    ));
    fields.push(
        FieldDescriptor::new(
            "/keyboard/actions/{name}/display",
            "绘制位置",
            "keyboard_actions",
            Select,
            "key=键面 / bubble=气泡 / both=都画",
            "",
        )
        .with_options(vec!["key".into(), "bubble".into(), "both".into()]),
    );
    fields.push(FieldDescriptor::new(
        "/keyboard/actions/{name}/bubble",
        "气泡开关",
        "keyboard_actions",
        Boolean,
        "默认 true；false 不弹气泡直接执行",
        "true",
    ));
    fields.push(
        FieldDescriptor::new(
            "/keyboard/actions/{name}/composition",
            "组合语义",
            "keyboard_actions",
            Select,
            "literal = 字面提交",
            "",
        )
        .with_options(vec!["literal".into()]),
    );

    // ── 配色方案字段（{id} 由 UI 替换为具体方案 id）──
    fields.push(
        FieldDescriptor::new(
            "/color_schemes/{id}/name",
            "方案名称",
            "color_scheme",
            Text,
            "主题显示名",
            "",
        )
        .with_validation(ValidationRule::NonEmpty),
    );
    fields.push(FieldDescriptor::new(
        "/color_schemes/{id}/dynamic_color",
        "动态配色",
        "color_scheme",
        Boolean,
        "开启后忽略静态颜色，随壁纸取色（Android 12+）",
        "false",
    ));
    let scheme_colors: &[(&str, &str)] = &[
        ("primary_color", "主题强调色"),
        ("keyboard_bg_color", "键盘背景后备色（浅色）"),
        ("keyboard_bg_color_dark", "键盘背景后备色（深色）"),
        ("key_bg_color", "按键底色（浅色）"),
        ("key_bg_color_dark", "按键底色（深色）"),
        ("special_key_bg_color", "特殊键底色（浅色）"),
        ("special_key_bg_color_dark", "特殊键底色（深色）"),
        ("candidate_bar_bg_color", "候选栏底色（浅色）"),
        ("candidate_bar_bg_color_dark", "候选栏底色（深色）"),
        ("key_text_color", "按键文字色（浅色）"),
        ("key_text_color_dark", "按键文字色（深色）"),
        ("candidate_text_color", "候选文字色（浅色）"),
        ("candidate_text_color_dark", "候选文字色（深色）"),
        ("candidate_selected_text_color", "候选选中文字色（浅色）"),
        (
            "candidate_selected_text_color_dark",
            "候选选中文字色（深色）",
        ),
        (
            "candidate_selected_bg_color",
            "候选选中底色（浅色，可带 alpha）",
        ),
        (
            "candidate_selected_bg_color_dark",
            "候选选中底色（深色，可带 alpha）",
        ),
    ];
    for (name, label) in scheme_colors {
        fields.push(
            FieldDescriptor::new(
                &format!("/color_schemes/{{id}}/{}", name),
                label,
                "color_scheme",
                Color,
                "0xRRGGBB 或带 alpha 的 0xAARRGGBB",
                "",
            )
            .with_validation(ValidationRule::Color),
        );
    }

    // ── 方案背景（BackgroundConfig：keyboard/key/candidate_bar × 11 字段）──
    for bg in [
        "keyboard_background",
        "key_background",
        "candidate_bar_background",
    ] {
        let base = format!("/color_schemes/{{id}}/{bg}");
        let mut push_bg = |name: &str,
                           label: &str,
                           ft: FieldType,
                           desc: &str,
                           default: &str,
                           options: Option<Vec<String>>| {
            let mut d = FieldDescriptor::new(
                &format!("{base}/{name}"),
                label,
                "color_scheme",
                ft,
                desc,
                default,
            );
            if let Some(opts) = options {
                d = d.with_options(opts);
            }
            fields.push(d);
        };
        push_bg(
            "type",
            "背景类型",
            Select,
            "solid / gradient / image",
            "solid",
            Some(vec!["solid".into(), "gradient".into(), "image".into()]),
        );
        push_bg(
            "color",
            "纯色（浅色）",
            Color,
            "solid 色值（忽略 alpha）",
            "",
            None,
        );
        push_bg(
            "color_dark",
            "纯色（深色）",
            Color,
            "缺省用 color",
            "",
            None,
        );
        push_bg(
            "colors",
            "渐变色标（浅色）",
            StringList,
            "≥2 个 hex 才生效",
            "",
            None,
        );
        push_bg(
            "colors_dark",
            "渐变色标（深色）",
            StringList,
            "缺省用 colors",
            "",
            None,
        );
        push_bg(
            "angle",
            "渐变角度（度）",
            Number,
            "0=左→右，90=下→上",
            "0",
            None,
        );
        push_bg(
            "src",
            "图片（浅色）",
            Text,
            "相对 rime/ 或 / 开头相对数据根",
            "",
            None,
        );
        push_bg("src_dark", "图片（深色）", Text, "缺省用 src", "", None);
        push_bg(
            "fit",
            "图片适配",
            Select,
            "cover/contain/fill/fit_width/fit_height/none",
            "cover",
            Some(vec![
                "cover".into(),
                "contain".into(),
                "fill".into(),
                "fit_width".into(),
                "fit_height".into(),
                "none".into(),
            ]),
        );
        push_bg(
            "overlay_alpha",
            "图片遮罩透明度（浅色）",
            Number,
            "0..1 黑色遮罩",
            "0",
            None,
        );
        push_bg(
            "overlay_alpha_dark",
            "图片遮罩透明度（深色）",
            Number,
            "缺省用 overlay_alpha",
            "",
            None,
        );
    }

    fields
}

/// 按 JSON Pointer 查描述符：`{...}` 段匹配任意单个非空段（`{id}`/`{section}`/`{key}`/`{name}`）。
pub fn descriptor_for_path<'a>(
    descriptors: &'a [FieldDescriptor],
    pointer: &str,
) -> Option<&'a FieldDescriptor> {
    descriptors
        .iter()
        .find(|d| pointer_matches_pattern(&d.path, pointer))
}

/// 描述符模式匹配（占位段 `{xxx}` 匹配一段任意非空值）。
pub fn pointer_matches_pattern(pattern: &str, pointer: &str) -> bool {
    let pat: Vec<&str> = pattern.split('/').collect();
    let ptr: Vec<&str> = pointer.split('/').collect();
    if pat.len() != ptr.len() {
        return false;
    }
    pat.iter().zip(ptr.iter()).all(|(p, v)| {
        let placeholder = p.starts_with('{') && p.ends_with('}') && p.len() > 2;
        if placeholder {
            !v.is_empty()
        } else {
            p == v
        }
    })
}
