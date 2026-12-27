//! 手势/动作解析与键级合并（`docs/gesture-model.md`、`docs/action-registry.md`、
//! `docs/config-merge-rules.md` §3–§4）。
//!
//! 源码对照：`KeyBinding.kt`（数据结构/合并）、`KeysConfigHelper.kt`
//! （`parseKeyAction` :386 / `parseLongPress` :328 / `parseKeyBinding` :254 /
//! `parseKeyboardActionsYamlText` :2333 / `mergeKeyBinding` / `mergeGestureMaps`）。

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::color::{parse_key_color, KeyColor};
use crate::warning::{code, ParseWarning};

/// GestureAction 全集（`docs/action-registry.md` §1；`commit_literal_digit` 为内部动作）。
pub const GESTURE_ACTIONS: &[&str] = &[
    "commit",
    "send_rime",
    "command",
    "select_all",
    "copy",
    "cut",
    "paste",
    "undo",
    "line_start",
    "line_end",
    "cursor_left",
    "cursor_right",
    "tab",
    "none",
    "repeat",
    "switch_route",
    "toggle_symbols",
    "toggle_shift",
    "voice",
    "toggle_ascii",
    "cycle_schema",
    "delete",
    "enter",
    "newline",
    "space",
    "select_candidate",
    "commit_literal_digit",
    "clear_all",
    "undo_clear",
    "repeat_space",
];

/// command 命令闭集（`KeyboardGestureRouting.SUPPORTED_COMMAND_NAMES`，9 项）。
pub const COMMAND_VALUES: &[&str] = &[
    "clear_composition",
    "show_ime_picker",
    "mode_change",
    "mode_change_number",
    "mode_change_common_symbol",
    "shift_single",
    "shift_caps",
    "emoji",
    "symbol",
];

/// `switch_route` 面板路由值。
pub const SWITCH_ROUTE_VALUES: &[&str] = &["emoji", "symbol", "clipboard"];

/// long_press 气泡最多候选数。
pub const MAX_LONG_PRESS_VALUES: usize = 10;

/// 7 个手势槽位字段名（顺序与 Xime 一致）。
pub const GESTURE_SLOTS: &[&str] = &[
    "tap",
    "double_tap",
    "long_press",
    "swipe_up",
    "swipe_down",
    "swipe_left",
    "swipe_right",
];

/// 外观/声音字段（style-only 判定用）。
pub const STYLE_FIELDS: &[&str] = &[
    "corner_radius",
    "background",
    "background_dark",
    "text_color",
    "text_color_dark",
    "sound",
    "icon",
];

/// long_press 单项直写认可的字段。
const LONG_PRESS_DIRECT_FIELDS: &[&str] = &["action", "value", "label", "icon", "use"];

/// 双击生效的键 id（仅 shift 系列）。
const DOUBLE_TAP_KEYS: &[&str] = &["shift", "shift_left", "shift_right"];

/// 标签显示位置。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisplayMode {
    /// 画在键面。
    Key,
    /// 不画键面，留给气泡。
    Bubble,
    /// 都画（未知值回退）。
    #[default]
    Both,
}

impl DisplayMode {
    pub fn from_value(s: &str) -> Self {
        match s {
            "key" => DisplayMode::Key,
            "bubble" => DisplayMode::Bubble,
            _ => DisplayMode::Both,
        }
    }
}

/// 一个手势槽位的动作。
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct KeyAction {
    /// 动作名（保留 YAML 原值；未知动作告警后预览按无操作降级）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    /// 动作参数（commit 文本 / command 名）。
    #[serde(default)]
    pub value: String,
    /// 显示标签（数组 label 以 `\n` join）。
    #[serde(default)]
    pub label: String,
    /// 图标名（`@` 前缀或 `icon` 字段）。
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub display: DisplayMode,
    /// 运行时是否弹气泡（与 display 无关）。
    #[serde(default = "default_true")]
    pub bubble: bool,
    /// YAML 是否显式写了 `action`（区分显式 commit 与槽位默认 commit）。
    #[serde(default)]
    pub explicit_action: bool,
    /// 长按是否连发（`repeat: true`）。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repeat: bool,
    /// 是否为 `{ use: 预设 }` 引用（解析后保留来源名，便于编辑器回显）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
}

fn default_true() -> bool {
    true
}

impl KeyAction {
    /// 展示文本（label 优先，回退 value）。
    pub fn display_text(&self) -> &str {
        if self.label.is_empty() {
            &self.value
        } else {
            &self.label
        }
    }

    /// 键面/滑动提示文案：**只取显式 `label`**（value 是内部动作/命令名，
    /// 如 `clear_composition`/`mode_change`，不上键面不作提示；键面无 label
    /// 时回退功能键默认文案或 id，见 layout-geometry §6）。
    ///
    /// 与 [`display_text`](Self::display_text) 的分工：气泡/角标允许 value 回退
    /// （T9 数字角标、合并键气泡），键面与滑动提示不允许。
    pub fn hint_text(&self) -> &str {
        &self.label
    }
}

/// 长按配置（`{ display?, values }` 或单项直写）。
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct LongPressAction {
    /// 只支持 bubble（key/both 告警回退）。
    #[serde(default)]
    pub display: DisplayMode,
    #[serde(default)]
    pub values: Vec<KeyAction>,
}

/// 一个键的完整绑定。
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct KeyBinding {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tap: Option<KeyAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub double_tap: Option<KeyAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub long_press: Option<LongPressAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swipe_up: Option<KeyAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swipe_down: Option<KeyAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swipe_left: Option<KeyAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swipe_right: Option<KeyAction>,
    /// 布局宽度权重（null = 功能键内置默认、字母键 1）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// 按键圆角（dp）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radius: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<KeyColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_dark: Option<KeyColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_color: Option<KeyColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_color_dark: Option<KeyColor>,
    /// 键帽图标（内置图标名 / 相对 rime/ 路径；外观覆盖字段，Q-35）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// 按键音效（内置名 / none / 相对 rime/ 路径）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
}

impl KeyBinding {
    /// 是否只写了外观/声音字段（7 槽位 + width 全空）。
    pub fn is_style_only(&self) -> bool {
        self.tap.is_none()
            && self.double_tap.is_none()
            && self.long_press.is_none()
            && self.swipe_up.is_none()
            && self.swipe_down.is_none()
            && self.swipe_left.is_none()
            && self.swipe_right.is_none()
            && self.width.is_none()
            && (self.corner_radius.is_some()
                || self.background.is_some()
                || self.background_dark.is_some()
                || self.text_color.is_some()
                || self.text_color_dark.is_some()
                || self.icon.is_some()
                || self.sound.is_some())
    }
}

/// 手势解析上下文：预设表 + 告警收集。
pub struct GestureCtx<'a> {
    pub presets: &'a BTreeMap<String, KeyAction>,
    pub warnings: Vec<ParseWarning>,
}

/// 槽位默认动作：tap = send_rime，其余 = commit。
pub fn slot_default_action(slot: &str) -> &'static str {
    if slot == "tap" {
        "send_rime"
    } else {
        "commit"
    }
}

/// 解析 `keyboard.actions` 预设表（预设内不可嵌套 `{use}`，缺省动作 commit）。
pub fn parse_presets(
    actions: Option<&Value>,
    path_prefix: &str,
    warnings: &mut Vec<ParseWarning>,
) -> BTreeMap<String, KeyAction> {
    let mut out = BTreeMap::new();
    let Some(Value::Object(map)) = actions else {
        return out;
    };
    let empty: BTreeMap<String, KeyAction> = BTreeMap::new();
    for (name, node) in map {
        let path = format!("{path_prefix}/{name}");
        let mut ctx = GestureCtx {
            presets: &empty,
            warnings: Vec::new(),
        };
        let action = parse_key_action(node, "preset", &mut ctx, &path);
        warnings.append(&mut ctx.warnings);
        out.insert(name.clone(), action);
    }
    out
}

/// 解析单个手势槽位为 [`KeyAction`]。
///
/// - 字符串简写：槽位默认动作 + value=原文 + `@` 前缀提取 icon；
/// - 对象：`{use}` 预设引用 / `{label, action, value, icon, display, bubble, composition}`；
/// - 未知动作告警（保留原值，预览按无操作降级）；`action: command` 校验命令闭集。
pub fn parse_key_action(node: &Value, slot: &str, ctx: &mut GestureCtx, path: &str) -> KeyAction {
    match node {
        Value::String(text) => {
            let (icon, clean) = split_icon(text);
            KeyAction {
                action: Some(slot_default_action(slot).to_string()),
                value: text.clone(),
                label: clean.to_string(),
                icon: icon.unwrap_or("").to_string(),
                // 字符串简写走数据类默认（display=both）；对象分支默认 key
                display: DisplayMode::Both,
                bubble: true,
                repeat: false,
                explicit_action: false,
                preset: None,
            }
        }
        Value::Object(map) => {
            // { use: 预设名 }
            if let Some(Value::String(use_name)) = map.get("use") {
                if !use_name.is_empty() {
                    return match ctx.presets.get(use_name) {
                        Some(preset) => {
                            let mut a = preset.clone();
                            a.preset = Some(use_name.clone());
                            a
                        }
                        None => {
                            ctx.warnings.push(
                                ParseWarning::new(
                                    code::UNKNOWN_PRESET,
                                    path,
                                    format!("引用了未知动作预设 `{use_name}`，返回空动作"),
                                )
                                .with_hint("检查 keyboard.actions 中是否定义了该预设"),
                            );
                            KeyAction::default()
                        }
                    };
                }
            }
            let mut label = String::new();
            let mut icon_name = String::new();
            let mut action: Option<String> = Some(slot_default_action(slot).to_string());
            let mut explicit_action = false;
            let mut literal_composition = false;
            let mut value = String::new();
            let mut display = "key".to_string();
            let mut bubble = true;
            let mut repeat = false;
            for (k, v) in map {
                match k.as_str() {
                    "label" => {
                        label = match v {
                            Value::Array(items) => items
                                .iter()
                                .filter_map(|i| i.as_str())
                                .collect::<Vec<_>>()
                                .join("\n"),
                            other => other.as_str().unwrap_or("").to_string(),
                        };
                    }
                    "action" => {
                        explicit_action = true;
                        match v.as_str() {
                            None | Some("") | Some("null") => action = None,
                            Some(a) => {
                                if !GESTURE_ACTIONS.contains(&a) {
                                    ctx.warnings.push(
                                        ParseWarning::new(
                                            code::UNKNOWN_ACTION,
                                            &format!("{path}/action"),
                                            format!("未知 action `{a}`，该手势不生效"),
                                        )
                                        .with_hint("见 docs/action-registry.md 动作全集"),
                                    );
                                }
                                action = Some(a.to_string());
                            }
                        }
                    }
                    "value" => value = v.as_str().unwrap_or("").to_string(),
                    "composition" => literal_composition = v.as_str() == Some("literal"),
                    "display" => display = v.as_str().unwrap_or("key").to_string(),
                    "bubble" => bubble = v.as_bool().unwrap_or(true),
                    "repeat" => repeat = v.as_bool().unwrap_or(false),
                    "icon" => {
                        if let Some(s) = v.as_str() {
                            let s = s.trim();
                            if !s.is_empty() {
                                icon_name = s.strip_prefix('@').unwrap_or(s).to_string();
                            }
                        }
                    }
                    other => {
                        ctx.warnings.push(ParseWarning::new(
                            code::UNKNOWN_GESTURE_FIELD,
                            &format!("{path}/{other}"),
                            format!("手势对象含未知字段 `{other}`（多为拼写错误），已忽略"),
                        ));
                    }
                }
            }
            // label @ 前缀 → icon
            let (label_icon, clean_label) = split_icon(&label);
            let icon = if icon_name.is_empty() {
                label_icon.unwrap_or("").to_string()
            } else {
                icon_name
            };
            let clean_label = if label_icon.is_some() {
                ""
            } else {
                clean_label
            };
            let commit_value = if value.is_empty() {
                clean_label.to_string()
            } else {
                value.clone()
            };
            // COMMIT_LITERAL_DIGIT 推导（内部动作）
            if action.as_deref() == Some("commit")
                && literal_composition
                && commit_value.chars().count() == 1
                && commit_value
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_digit())
            {
                action = Some("commit_literal_digit".to_string());
            }
            // command 闭集校验
            if action.as_deref() == Some("command")
                && !value.is_empty()
                && !COMMAND_VALUES.contains(&value.as_str())
            {
                ctx.warnings.push(
                    ParseWarning::new(
                        code::UNKNOWN_COMMAND,
                        &format!("{path}/value"),
                        format!("未知命令 `{value}`，预览按无操作降级"),
                    )
                    .with_hint("见 docs/action-registry.md §2 命令闭集"),
                );
            }
            KeyAction {
                action,
                value,
                label: clean_label.to_string(),
                icon,
                display: DisplayMode::from_value(&display),
                bubble,
                repeat,
                explicit_action,
                preset: None,
            }
        }
        _ => KeyAction {
            action: None,
            ..Default::default()
        },
    }
}

/// `@` 前缀提取 icon。
fn split_icon(text: &str) -> (Option<&str>, &str) {
    if let Some(rest) = text.strip_prefix('@') {
        (Some(rest), "")
    } else {
        (None, text)
    }
}

/// 解析 `long_press`：列表形式 / 单项直写 / 数组简写（告警 → null）。
pub fn parse_long_press(node: &Value, ctx: &mut GestureCtx, path: &str) -> Option<LongPressAction> {
    let Value::Object(map) = node else {
        if node.is_array() {
            ctx.warnings.push(
                ParseWarning::new(
                    code::LONG_PRESS_ARRAY,
                    path,
                    "long_press 需写成 { display, values: [...] } 形式，数组简写已不再支持",
                )
                .with_hint("v2.x 旧写法迁移（config-quirks Q-10/Q-18）"),
            );
        }
        return None;
    };
    let values_node = match map.get("values") {
        Some(v) => v,
        // 不写 values：单项直写（action/value/label/icon/use 任一存在）
        None => return parse_long_press_direct(map, ctx, path),
    };
    let Value::Array(items) = values_node else {
        // values 非列表：同样视为单项直写
        return parse_long_press_direct(map, ctx, path);
    };
    // display：只支持 bubble
    let mut display = map
        .get("display")
        .and_then(|v| v.as_str())
        .map(DisplayMode::from_value)
        .unwrap_or(DisplayMode::Bubble);
    if display != DisplayMode::Bubble {
        ctx.warnings.push(ParseWarning::new(
            code::LONG_PRESS_DISPLAY,
            &format!("{path}/display"),
            "long_press 的 display 只支持 bubble：键面绘制未实现，已按 bubble 处理",
        ));
        display = DisplayMode::Bubble;
    }
    if items.len() > MAX_LONG_PRESS_VALUES {
        ctx.warnings.push(ParseWarning::new(
            code::LONG_PRESS_TRUNCATED,
            &format!("{path}/values"),
            format!(
                "long_press.values 最多 {MAX_LONG_PRESS_VALUES} 项，已忽略多余 {} 项",
                items.len() - MAX_LONG_PRESS_VALUES
            ),
        ));
    }
    let values: Vec<KeyAction> = items
        .iter()
        .take(MAX_LONG_PRESS_VALUES)
        .enumerate()
        .map(|(i, item)| parse_key_action(item, "long_press", ctx, &format!("{path}/values/{i}")))
        .collect();
    if values.iter().any(|a| a.display_text().is_empty()) {
        ctx.warnings.push(ParseWarning::new(
            code::LONG_PRESS_EMPTY_ITEM,
            &format!("{path}/values"),
            "long_press 存在既无 label 也无 value 的项：无法在气泡中展示，也不会生效",
        ));
    }
    if values.len() > 1 && values.iter().any(|a| !a.bubble) {
        ctx.warnings.push(ParseWarning::new(
            code::LONG_PRESS_MULTI_BUBBLE,
            &format!("{path}/values"),
            "long_press 多项时不支持 bubble: false（会让该项无法选中），已忽略",
        ));
    }
    Some(LongPressAction { display, values })
}

/// long_press 单项直写（不写 values）。
fn parse_long_press_direct(
    map: &Map<String, Value>,
    ctx: &mut GestureCtx,
    path: &str,
) -> Option<LongPressAction> {
    let has_direct = map
        .keys()
        .any(|k| LONG_PRESS_DIRECT_FIELDS.contains(&k.as_str()));
    if !has_direct {
        return None;
    }
    let action = parse_key_action(&Value::Object(map.clone()), "long_press", ctx, path);
    Some(LongPressAction {
        display: DisplayMode::Bubble,
        values: vec![action],
    })
}

/// 解析一个 `keys.<id>` 对象为 [`KeyBinding`]。
pub fn parse_key_binding(map: &Value, ctx: &mut GestureCtx, path: &str) -> KeyBinding {
    let mut binding = KeyBinding::default();
    let Value::Object(map) = map else {
        return binding;
    };
    for (k, v) in map {
        match k.as_str() {
            "tap" => {
                binding.tap = Some(parse_key_action(v, "tap", ctx, &format!("{path}/tap")));
            }
            "double_tap" => {
                binding.double_tap = Some(parse_key_action(
                    v,
                    "double_tap",
                    ctx,
                    &format!("{path}/double_tap"),
                ));
            }
            "long_press" => {
                binding.long_press = parse_long_press(v, ctx, &format!("{path}/long_press"));
            }
            "swipe_up" => {
                binding.swipe_up = Some(parse_key_action(
                    v,
                    "swipe_up",
                    ctx,
                    &format!("{path}/swipe_up"),
                ));
            }
            "swipe_down" => {
                binding.swipe_down = Some(parse_key_action(
                    v,
                    "swipe_down",
                    ctx,
                    &format!("{path}/swipe_down"),
                ));
            }
            "swipe_left" => {
                binding.swipe_left = Some(parse_key_action(
                    v,
                    "swipe_left",
                    ctx,
                    &format!("{path}/swipe_left"),
                ));
            }
            "swipe_right" => {
                binding.swipe_right = Some(parse_key_action(
                    v,
                    "swipe_right",
                    ctx,
                    &format!("{path}/swipe_right"),
                ));
            }
            "width" => {
                if let Some(w) = v.as_f64() {
                    if w > 0.0 {
                        binding.width = Some(w);
                    } else {
                        ctx.warnings.push(ParseWarning::new(
                            code::WIDTH_NON_POSITIVE,
                            &format!("{path}/width"),
                            format!("width = {w} ≤ 0，已忽略（沿用默认宽度）"),
                        ));
                    }
                }
            }
            "corner_radius" => {
                binding.corner_radius = v.as_i64();
            }
            "background" => {
                binding.background = parse_color_field(v, ctx, &format!("{path}/background"))
            }
            "background_dark" => {
                binding.background_dark =
                    parse_color_field(v, ctx, &format!("{path}/background_dark"))
            }
            "text_color" => {
                binding.text_color = parse_color_field(v, ctx, &format!("{path}/text_color"))
            }
            "text_color_dark" => {
                binding.text_color_dark =
                    parse_color_field(v, ctx, &format!("{path}/text_color_dark"))
            }
            "icon" => {
                let s = v.as_str().unwrap_or("").trim();
                if !s.is_empty() {
                    binding.icon = Some(s.to_string());
                }
            }
            "sound" => {
                let s = v.as_str().unwrap_or("").trim();
                if !s.is_empty() {
                    binding.sound = Some(s.to_string());
                }
            }
            _ => {} // 键级未知字段静默忽略（与 Xime when 无 else 一致）
        }
    }
    binding
}

fn parse_color_field(v: &Value, ctx: &mut GestureCtx, path: &str) -> Option<KeyColor> {
    match parse_key_color(v) {
        Some(Some(c)) => Some(c),
        Some(None) => {
            ctx.warnings.push(ParseWarning::new(
                code::UNKNOWN_KEY_COLOR,
                path,
                "按键颜色无法识别（非 0x 十六进制或主题记号），视为未配置",
            ));
            None
        }
        None => None,
    }
}

/// 解析 `keyboard.<section>.keys` 整表。
pub fn parse_key_bindings(
    keys: Option<&Value>,
    section_id: &str,
    ctx: &mut GestureCtx,
) -> BTreeMap<String, KeyBinding> {
    let mut out = BTreeMap::new();
    let Some(Value::Object(map)) = keys else {
        return out;
    };
    for (id, node) in map {
        let path = format!("/keyboard/{section_id}/keys/{id}");
        let binding = parse_key_binding(node, ctx, &path);
        // double_tap 仅 shift 系列生效
        if binding.double_tap.is_some() && !DOUBLE_TAP_KEYS.contains(&id.as_str()) {
            ctx.warnings.push(
                ParseWarning::new(
                    code::DOUBLE_TAP_NON_SHIFT,
                    &format!("{path}/double_tap"),
                    format!("`{id}` 的 double_tap 不生效（仅 shift 系列读取双击）"),
                )
                .with_hint("config-quirks Q-11"),
            );
        }
        out.insert(id.clone(), binding);
    }
    out
}

/// 原始 JSON 层面的 style-only 判定（文档合并用）。
pub fn is_style_only_json(node: &Value) -> bool {
    let Some(map) = node.as_object() else {
        return false;
    };
    let has_behavior = GESTURE_SLOTS
        .iter()
        .chain(std::iter::once(&"width"))
        .any(|f| map.contains_key(*f));
    if has_behavior {
        return false;
    }
    STYLE_FIELDS.iter().any(|f| map.contains_key(*f))
}

/// 文档层键合并（style-only 保留 base 槽位/宽度，外观/声音逐字段覆盖；否则整键替换）。
pub fn merge_key_binding_json(base: Option<&Value>, custom: &Value) -> Value {
    let Some(base) = base else {
        return custom.clone();
    };
    if !is_style_only_json(custom) {
        return custom.clone();
    }
    let mut merged = base.as_object().cloned().unwrap_or_default();
    if let Some(obj) = custom.as_object() {
        for (k, v) in obj {
            if STYLE_FIELDS.contains(&k.as_str()) {
                merged.insert(k.clone(), v.clone());
            }
        }
    }
    Value::Object(merged)
}

/// 文档层 keys 表合并。
pub fn merge_key_bindings_json(base: Option<&Value>, custom: &Value) -> Value {
    let Some(custom_map) = custom.as_object() else {
        return custom.clone();
    };
    let mut out = base
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    for (id, node) in custom_map {
        let merged = merge_key_binding_json(out.get(id), node);
        out.insert(id.clone(), merged);
    }
    Value::Object(out)
}

/// 强类型键表合并（`mergeGestureMaps`）。
pub fn merge_bindings(
    base: &BTreeMap<String, KeyBinding>,
    custom: &BTreeMap<String, KeyBinding>,
) -> BTreeMap<String, KeyBinding> {
    let mut merged = base.clone();
    for (id, override_binding) in custom {
        merged.insert(
            id.clone(),
            merge_binding(base.get(id), override_binding.clone()),
        );
    }
    merged
}

/// 强类型单键合并（`mergeKeyBinding`）。
pub fn merge_binding(base: Option<&KeyBinding>, custom: KeyBinding) -> KeyBinding {
    let Some(base) = base else {
        return custom;
    };
    if !custom.is_style_only() {
        return custom;
    }
    KeyBinding {
        tap: base.tap.clone(),
        double_tap: base.double_tap.clone(),
        long_press: base.long_press.clone(),
        swipe_up: base.swipe_up.clone(),
        swipe_down: base.swipe_down.clone(),
        swipe_left: base.swipe_left.clone(),
        swipe_right: base.swipe_right.clone(),
        width: base.width,
        corner_radius: custom.corner_radius.or(base.corner_radius),
        background: custom.background.or(base.background.clone()),
        background_dark: custom.background_dark.or(base.background_dark.clone()),
        text_color: custom.text_color.or(base.text_color.clone()),
        text_color_dark: custom.text_color_dark.or(base.text_color_dark.clone()),
        icon: custom.icon.or(base.icon.clone()),
        sound: custom.sound.or(base.sound.clone()),
    }
}

/// 解析入口便捷封装：keys 段 → (bindings, warnings)。
pub fn parse_section_gestures(
    section: &Value,
    section_id: &str,
    presets: &BTreeMap<String, KeyAction>,
) -> (BTreeMap<String, KeyBinding>, Vec<ParseWarning>) {
    let mut ctx = GestureCtx {
        presets,
        warnings: Vec::new(),
    };
    let bindings = parse_key_bindings(section.get("keys"), section_id, &mut ctx);
    (bindings, ctx.warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ctx_with(presets: BTreeMap<String, KeyAction>) -> GestureCtx<'static> {
        // leak 仅供测试
        let leaked: &'static BTreeMap<String, KeyAction> = Box::leak(Box::new(presets));
        GestureCtx {
            presets: leaked,
            warnings: Vec::new(),
        }
    }

    #[test]
    fn string_shorthand() {
        let mut ctx = ctx_with(BTreeMap::new());
        let a = parse_key_action(&json!("q"), "tap", &mut ctx, "/t");
        assert_eq!(a.action.as_deref(), Some("send_rime"));
        assert_eq!(a.value, "q");
        assert_eq!(a.label, "q");
        let a = parse_key_action(&json!("1"), "swipe_up", &mut ctx, "/t");
        assert_eq!(a.action.as_deref(), Some("commit"));
        let a = parse_key_action(&json!("@language"), "tap", &mut ctx, "/t");
        assert_eq!(a.icon, "language");
        assert_eq!(a.label, "");
        assert_eq!(a.value, "@language");
    }

    #[test]
    fn object_action_explicit() {
        let mut ctx = ctx_with(BTreeMap::new());
        let a = parse_key_action(
            &json!({"action": "command", "value": "shift_caps"}),
            "double_tap",
            &mut ctx,
            "/t",
        );
        assert_eq!(a.action.as_deref(), Some("command"));
        assert!(a.explicit_action);
        assert_eq!(a.display, DisplayMode::Key);
        assert!(ctx.warnings.is_empty());
    }

    #[test]
    fn unknown_action_warns() {
        let mut ctx = ctx_with(BTreeMap::new());
        let a = parse_key_action(&json!({"action": "fly"}), "tap", &mut ctx, "/k/tap");
        assert_eq!(a.action.as_deref(), Some("fly"));
        assert_eq!(ctx.warnings.len(), 1);
        assert_eq!(ctx.warnings[0].code, code::UNKNOWN_ACTION);
    }

    #[test]
    fn unknown_command_warns() {
        let mut ctx = ctx_with(BTreeMap::new());
        parse_key_action(
            &json!({"action": "command", "value": "nope"}),
            "tap",
            &mut ctx,
            "/k/tap",
        );
        assert!(ctx.warnings.iter().any(|w| w.code == code::UNKNOWN_COMMAND));
    }

    #[test]
    fn preset_use() {
        let mut presets = BTreeMap::new();
        presets.insert(
            "voice5".to_string(),
            KeyAction {
                action: Some("voice".into()),
                value: "5".into(),
                ..Default::default()
            },
        );
        let mut ctx = ctx_with(presets);
        let a = parse_key_action(&json!({"use": "voice5"}), "long_press", &mut ctx, "/k");
        assert_eq!(a.action.as_deref(), Some("voice"));
        assert_eq!(a.preset.as_deref(), Some("voice5"));
        let a = parse_key_action(&json!({"use": "ghost"}), "long_press", &mut ctx, "/k");
        assert_eq!(a.action, None);
        assert!(ctx.warnings.iter().any(|w| w.code == code::UNKNOWN_PRESET));
    }

    #[test]
    fn long_press_forms() {
        let mut ctx = ctx_with(BTreeMap::new());
        // 数组简写 → null + 告警
        let lp = parse_long_press(
            &json!([{ "action": "commit", "value": "q" }]),
            &mut ctx,
            "/k/long_press",
        );
        assert!(lp.is_none());
        assert!(ctx
            .warnings
            .iter()
            .any(|w| w.code == code::LONG_PRESS_ARRAY));
        // 列表形式 + display key → 回退 bubble
        let lp = parse_long_press(
            &json!({"display": "key", "values": [{"value": "q"}, {"value": "Q"}]}),
            &mut ctx,
            "/k/long_press",
        )
        .unwrap();
        assert_eq!(lp.display, DisplayMode::Bubble);
        assert_eq!(lp.values.len(), 2);
        assert!(ctx
            .warnings
            .iter()
            .any(|w| w.code == code::LONG_PRESS_DISPLAY));
        // 单项直写
        let lp = parse_long_press(
            &json!({"action": "voice", "bubble": false}),
            &mut ctx,
            "/k/long_press",
        )
        .unwrap();
        assert_eq!(lp.values.len(), 1);
        assert!(!lp.values[0].bubble);
    }

    #[test]
    fn long_press_truncate() {
        let mut ctx = ctx_with(BTreeMap::new());
        let items: Vec<Value> = (0..12).map(|i| json!({"value": format!("v{i}")})).collect();
        let lp = parse_long_press(&json!({"values": items}), &mut ctx, "/k/long_press").unwrap();
        assert_eq!(lp.values.len(), 10);
        assert!(ctx
            .warnings
            .iter()
            .any(|w| w.code == code::LONG_PRESS_TRUNCATED));
    }

    #[test]
    fn style_only_and_merge() {
        let base = json!({"tap": "q", "swipe_up": "1", "width": 1.4});
        let style_only = json!({"background": "accent"});
        assert!(is_style_only_json(&style_only));
        assert!(!is_style_only_json(
            &json!({"tap": "q", "background": "accent"})
        ));
        let merged = merge_key_binding_json(Some(&base), &style_only);
        assert_eq!(merged["tap"], json!("q"));
        assert_eq!(merged["width"], json!(1.4));
        assert_eq!(merged["background"], json!("accent"));
        // 整键替换
        let merged = merge_key_binding_json(Some(&base), &json!({"tap": "x"}));
        assert_eq!(merged["tap"], json!("x"));
        assert!(merged.get("width").is_none());
    }

    #[test]
    fn double_tap_non_shift() {
        let mut ctx = ctx_with(BTreeMap::new());
        let bindings = parse_key_bindings(
            Some(
                &json!({"a": {"double_tap": {"action": "commit", "value": "A"}}, "shift": {"double_tap": {"action": "command", "value": "shift_caps"}}}),
            ),
            "qwerty",
            &mut ctx,
        );
        assert_eq!(bindings.len(), 2);
        assert_eq!(ctx.warnings.len(), 1);
        assert_eq!(ctx.warnings[0].code, code::DOUBLE_TAP_NON_SHIFT);
    }

    #[test]
    fn width_non_positive_ignored() {
        let mut ctx = ctx_with(BTreeMap::new());
        let b = parse_key_binding(&json!({"width": 0, "tap": "q"}), &mut ctx, "/k");
        assert!(b.width.is_none());
        assert!(ctx
            .warnings
            .iter()
            .any(|w| w.code == code::WIDTH_NON_POSITIVE));
    }

    #[test]
    fn commit_literal_digit_derivation() {
        let mut ctx = ctx_with(BTreeMap::new());
        let a = parse_key_action(
            &json!({"action": "commit", "value": "5", "composition": "literal"}),
            "tap",
            &mut ctx,
            "/k",
        );
        assert_eq!(a.action.as_deref(), Some("commit_literal_digit"));
    }
}
