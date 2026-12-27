//! 工作台根实体：`Workspace` 结构/构造/订阅 + 菜单动作注册 + 预览管道 +
//! 撤销栈 + 根渲染（titlebar/三栏/状态栏）。计划 §3.10.1。
//!
//! 子模块（`app/`，均为 `Workspace` 的分区 `impl`，`use super::*` 共享导入；
//! 子模块可见父私有字段，跨模块方法 `pub(super)`）：
//! - `stage`：预览舞台渲染/工具条/输出区 + ToolPick 落点 + 模式切换
//! - `inspector`：检查器六页签骨架 + 配色/外观页签
//! - `formui`：表单引擎接线（输入框懒建/订阅 + pointer 写回 + 徽标 + 跳转）
//! - `layout`：布局与手势分区（行/chip 编辑 + 按键检查器七手势槽）
//! - `matrix`：版本矩阵查看器（搜索/分类/两版本对比/跳转）
//! - `dialogs`：关于/快捷键/恢复/设置/命令面板 UI/未保存确认
//! - `start`：启动屏 + 模板库/详情 + 最近工程
//! - `left`：左栏页签 + 工程树 + 资源管理
//! - `export`：导出对话框（兼容报告/清理）+ YAML/.xly 导出
//! - `project`：工程生命周期 + 确认流 + 恢复缓冲 + 模板套用 + 预览窗口
//! - `assets`：资源替换/删除 + .yaml/.xly 导入
//! - `palette`：命令面板注册表 + 过滤 + 执行
//! - `router`：页面路由——底页（启动屏/工作台）+ 覆盖层栈（设置/矩阵/导出/…）

use std::path::PathBuf;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::base::{h_resizable, resizable_panel, ElementExt, IndexPath, StyledExt};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::color_picker::{ColorPickerEvent, ColorPickerState};
use gpui_kit::component::input::{
    Editor, EditorState, Input, InputEvent, InputState, MoveDown, MoveUp,
};
use gpui_kit::component::menu::{ContextMenuExt, PopupMenu, PopupMenuItem};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::theme::{Theme, ThemeColor, ThemeMode};
use gpui_kit::component::{Icon, Sizable, TitleBar};
use gpui_kit::{
    container_query, div, prelude::FluentBuilder, px, rems, Action, App, AppContext, Context, Div,
    Entity, Focusable, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement,
    PathPromptOptions, Render, SharedString, Styled, Window,
};
mod assets;
mod device_push;
mod dialogs;
mod export;
mod formui;
mod inspector;
mod layout;
mod left;
mod matrix;
mod palette;
mod project;
mod router;
mod stage;
mod start;

use std::collections::HashMap;

use serde_json::Value;
use xime_config_core::gesture::GESTURE_ACTIONS;
use xime_config_core::model::{FieldDescriptor, FieldType};
use xime_config_core::{bases, compat, ops, parser, validator};
use xime_versions::pattern_matches;

use self::router::{Overlay, OverlayKind, Page, Router};
use crate::form;
use crate::ui::{
    brand_gradient, brand_mark, dialog_header, err_color, form_section_title, hint_color, kbd_chip,
    ok_color, scrim_opacity, warn_color,
};
use xime_keyboard_core::{DarkMode, DeviceProfile, PreviewBackdrop, PreviewMode};
use xime_keyboard_gpui::{
    device_dims, KeyboardPreview, PreviewEvent, PreviewFit, PreviewImage, PreviewProps, PreviewZoom,
};
use xime_layouts::builtin::builtin_library;
use xime_versions::catalog::Catalog;

use crate::menu::{
    AppAbout, AppQuit, EditRedo, EditUndo, FileDevicePush, FileExportXly, FileExportYaml,
    FileImport, FileNewProject, FileOpenProject, FileSave, FileSaveAs, FileTemplateReset,
    FileTemplateSaveAs, FileTemplates, HelpShortcuts, PaletteDown, PaletteEnter, PaletteEscape,
    PaletteUp, Settings, ViewDeviceLandscape, ViewDevicePhone, ViewDeviceTablet, ViewMatrix,
    ViewModeCycle, ViewPalette, ViewPreviewWindow, ViewStageDarkCycle,
};
use crate::state::{
    load_project, recent_load, recent_record, recent_remove, recovery_load, recovery_remove,
    recovery_write, save_project, settings_load, settings_save, template_index_cache_load,
    AppSettings, ConfigIssue, ImportReport, InspectorTab, LeftTab, OpenProject, ProjectMeta,
    RecentEntry, TemplateCard, ValidationSummary,
};
use xime_versions::catalog::{Feature, FeatureCategory, XimeVersion};
use xime_versions::compare_versions;

/// 表单色块预览：0xRRGGBB[AA] / #RRGGBB → 0xRRGGBB（解析失败 None）。
fn parse_color_hex(s: &str) -> Option<u32> {
    let hex = s
        .trim()
        .strip_prefix("0x")
        .or_else(|| s.trim().strip_prefix("0X"))
        .unwrap_or(s.trim());
    let hex = hex.strip_prefix('#').unwrap_or(hex);
    if hex.len() != 6 && hex.len() != 8 {
        return None;
    }
    let n = u32::from_str_radix(hex, 16).ok()?;
    Some(if hex.len() == 8 { n & 0xFF_FF_FF } else { n })
}

/// 主题是否深色（基于背景亮度；用于画布/面板派生色）。
pub(super) fn is_dark(colors: &ThemeColor) -> bool {
    colors.background.l < 0.5
}

/// 设计画布底色（中性灰；Figma 风格画布）。
pub(super) fn canvas_bg(colors: &ThemeColor) -> Hsla {
    if is_dark(colors) {
        gpui_kit::rgb(0x17_17_1A).into()
    } else {
        gpui_kit::rgb(0xEE_EF_F1).into()
    }
}

/// 控件激活底色（分段控件选中项：浅色白 / 深色抬升灰）。
pub(super) fn active_pill_bg(colors: &ThemeColor) -> Hsla {
    if is_dark(colors) {
        gpui_kit::rgb(0x2E_2E_35).into()
    } else {
        gpui_kit::rgb(0xFF_FF_FF).into()
    }
}

/// 图标快捷构造（Lucide；颜色/尺寸）。
pub(super) fn lucide(name: Lucide, size: f32, color: Hsla) -> Icon {
    Icon::new(name).with_size(px(size)).text_color(color)
}

/// 撤销栈上限（custom 文本快照）。编辑器改动接入后用（模板套用改走建工程）。
#[allow(dead_code)]
const UNDO_MAX: usize = 50;

/// 未保存确认（切工程/新建/退出共用；`PendingAction` 存在时渲染确认卡片）。
#[derive(Debug, Clone)]
enum PendingAction {
    /// 打开另一个工程目录。
    OpenDir(PathBuf),
    /// 在此目录新建工程。
    NewDir(PathBuf),
    /// 拖放导入文件（脏时确认）。
    DropImport(PathBuf),
    /// 套用模板（脏时确认；带资源模板确认后还要选目录）。
    Template(String),
    /// 重置为模板派生原样（必确认——重置本身就丢弃编辑）。
    TemplateReset,
    /// 删除当前工程目录（必确认，不论脏否）。
    DeleteProject(PathBuf),
    /// 退出（菜单 ⌘Q / 交通灯关闭拦截）。
    Quit,
}

/// 新建工程默认 custom（原 Android 内置模板，随仓库 fixtures 保留）。
const DEFAULT_CUSTOM_YAML: &str = include_str!("../../../fixtures/xime/default_custom.yaml");

/// 预览字体文件：工程根 `assets/fonts`（与 CLI `preview render` 同规则）；
/// 工程无字体/无工程回退随包字体（4.4 打包：exe 相对安装布局 → dev 仓库根）。
fn preview_fonts(project_dir: Option<&std::path::Path>) -> Vec<PathBuf> {
    let roots: Vec<std::path::PathBuf> = match project_dir {
        // 工程字体优先（`fonts/` 白名单目录 + `assets/fonts` 兼容）；空集回退随包
        Some(dir) => {
            let mut projects = vec![dir.join("fonts"), dir.join("assets/fonts")];
            projects.retain(|p| !scan_fonts(p).is_empty());
            if projects.is_empty() {
                bundled_font_roots()
            } else {
                projects
            }
        }
        None => bundled_font_roots(),
    };
    let mut out = Vec::new();
    for root in roots {
        out.extend(scan_fonts(&root));
    }
    out
}

/// 随包字体候选根（4.4）：exe 相对安装布局优先，缺失目录无操作；
/// 末位 dev 仓库根（编译期路径，安装后不存在）。
fn bundled_font_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            // 便携布局：exe 同级 fonts/（win zip / linux tar.gz / AppImage）
            roots.push(dir.join("fonts"));
            // Linux 系统安装：exe 在 ../bin，字体在 ../share/ximecgen/fonts
            roots.push(dir.join("../share/ximecgen/fonts"));
            // macOS .app：Contents/MacOS → Contents/Resources/fonts
            roots.push(dir.join("../Resources/fonts"));
        }
    }
    roots.push(PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/fonts"
    )));
    roots
}

fn scan_fonts(root: &std::path::Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root) {
        for e in entries.flatten() {
            let p = e.path();
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
            if matches!(ext, "ttf" | "otf" | "ttc") {
                out.push(p);
            }
        }
    }
    out
}

/// 工程白名单资源收集（`sounds/ themes/ fonts/` 递归；相对路径 → 字节，导出 xly 用）。
fn project_assets(root: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for sub in ["sounds", "themes", "fonts"] {
        collect_asset_dir(&root.join(sub), root, &mut out);
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn collect_asset_dir(
    base: &std::path::Path,
    root: &std::path::Path,
    out: &mut Vec<(String, Vec<u8>)>,
) {
    let Ok(entries) = std::fs::read_dir(base) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_asset_dir(&p, root, out);
        } else if let (Ok(rel), Ok(data)) = (p.strip_prefix(root), std::fs::read(&p)) {
            out.push((rel.to_string_lossy().to_string(), data));
        }
    }
}

/// 目标版本 Select 的「跟随最新」标签。
const LATEST_LABEL: &str = "最新";

/// 模板预览图：内嵌快照字节 → 解码 → **裁底部键区**（整屏截图上部是状态栏，
/// 键盘在下半；竖屏按卡片纵横比裁底，横屏居中裁横，近 4:3 原样）→
/// `RenderImage` 纹理（盒子与纹理同比例，PreviewImage 不二次 fit）。
fn template_preview_image(rel: Option<&str>) -> Option<std::sync::Arc<gpui_kit::RenderImage>> {
    const CARD_RATIO: f32 = 3.0 / 4.0; // 卡片缩略高/宽（4:3）
    let rel = rel?;
    let bytes = builtin_library().file_bytes(rel)?;
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 {
        return None;
    }
    let ratio = h as f32 / w as f32;
    let (x, y, cw, ch) = if ratio > CARD_RATIO * 1.15 {
        // 竖屏整屏截图：底部键区裁到卡片纵横比
        let ch = (w as f32 * CARD_RATIO).round() as u32;
        (0, h.saturating_sub(ch), w, ch)
    } else if ratio < CARD_RATIO / 1.15 {
        // 横屏：居中裁横到 4:3
        let cw = ((h as f32 / CARD_RATIO).round() as u32).min(w);
        ((w - cw) / 2, 0, cw, h)
    } else {
        (0, 0, w, h)
    };
    let cropped = image::DynamicImage::ImageRgba8(img).crop(x, y, cw, ch);
    let frame = image::Frame::new(cropped.to_rgba8());
    Some(std::sync::Arc::new(gpui_kit::RenderImage::new(vec![frame])))
}

/// 模板卡片缩略图（预裁键区纹理；无图 → id 占位）。
fn template_thumb(colors: &ThemeColor, t: &TemplateCard) -> Div {
    match &t.preview {
        Some(p) => div()
            .h(px(189.))
            .w_full()
            .overflow_hidden()
            .bg(colors.sidebar)
            .flex()
            .items_end()
            .justify_center()
            .child(PreviewImage::new(
                format!("thumb-{}", t.id),
                p.clone(),
                px(252.),
                px(189.),
            )),
        None => div()
            .h(px(189.))
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(colors.sidebar)
            .child(
                div()
                    .text_sm()
                    .text_color(colors.muted_foreground)
                    .child(t.id.clone()),
            ),
    }
}

/// 设置对话框 UI 字表（显示名 → 字族；系统默认 = `.SystemUIFont`）。
const UI_FONTS: [(&str, &str); 6] = [
    ("系统默认", ".SystemUIFont"),
    ("苹方 PingFang", "PingFang SC"),
    ("冬青黑体 Hiragino", "Hiragino Sans GB"),
    ("黑体 Heiti", "Heiti SC"),
    ("宋体 Songti", "Songti SC"),
    ("圆体 Yuanti", "Yuanti SC"),
];

/// 独立预览窗口根视图（复用 KeyboardPreview；props 随工作台 sync_preview 同步）。
struct PreviewWindowRoot {
    preview: Entity<KeyboardPreview>,
}

impl PreviewWindowRoot {
    fn new(props: PreviewProps, cx: &mut Context<Self>) -> Self {
        let preview = cx.new(|_| KeyboardPreview::new(props));
        // 独立窗口初始渲染（不依赖后续 props 变更触发）
        preview.update(cx, |p, cx| p.render_now(cx));
        Self { preview }
    }
}

impl Render for PreviewWindowRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 独立窗口自带 DPI（可与主窗不同显示器）；同值 no-op
        self.preview
            .update(cx, |p, cx| p.set_scale(window.scale_factor(), cx));
        div()
            .size_full()
            .overflow_hidden()
            .child(self.preview.clone())
    }
}

/// 设置项 pick：外观。
/// 设置项 pick：默认设备。
fn pick_default_device(i: usize, s: &mut AppSettings) {
    s.default_device = ["phone-portrait", "phone-landscape", "tablet"][i].to_string();
}

fn pick_appearance(i: usize, s: &mut AppSettings) {
    s.appearance = ["light", "dark", "system"][i].to_string();
}

/// 设置项 pick：基础字号。
fn pick_font_size(i: usize, s: &mut AppSettings) {
    s.font_size = [13u32, 14, 16, 18][i];
}

/// 设置项 pick：等宽字号。
fn pick_mono_font_size(i: usize, s: &mut AppSettings) {
    s.mono_font_size = [11u32, 12, 13, 14][i];
}

/// 配置键盘 section：`keyboard` 下带 `keys` 的段（可切换的键盘页）。
fn sections_of(value: &serde_json::Value) -> Vec<String> {
    value
        .get("keyboard")
        .and_then(|k| k.as_object())
        .map(|obj| {
            obj.iter()
                .filter(|(k, v)| {
                    let reserved = matches!(
                        k.as_str(),
                        "colors" | "key" | "shadow" | "background" | "fonts" | "actions"
                    );
                    // `*_tablet` 是设备变体不是独立页：手机档 resolved 剔除、
                    // 平板档由 select_section 自动换段——不进布局下拉
                    // （否则选中 → 落空回退 qwerty，画出别的段）
                    !reserved
                        && !k.ends_with("_tablet")
                        && v.is_object()
                        && (v.get("keys").is_some()
                            || v.get("layout").is_some()
                            || v.get("type").is_some()
                            || v.get("schemas").is_some()
                            || v.get("side_symbols").is_some())
                })
                .map(|(k, _)| k.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// 配色方案选项：config `color_schemes` 键（舞台方案试看）。
fn color_schemes_of(value: &serde_json::Value) -> Vec<String> {
    value
        .get("color_schemes")
        .and_then(|c| c.as_object())
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default()
}

/// 设备档显示名（状态栏/工具条）。
fn device_label(d: DeviceProfile) -> &'static str {
    match d {
        DeviceProfile::PhonePortrait => "手机竖屏",
        DeviceProfile::PhoneLandscape => "手机横屏",
        DeviceProfile::Tablet => "平板",
        DeviceProfile::FloatingWindow => "浮窗",
    }
}

/// 舞台工具条选择（单选组回调 → 字段落点）。
#[derive(Debug, Clone)]
enum ToolPick {
    Device(usize),
    Dark(usize),
    Zoom(usize),
    Scheme(usize),
    Backdrop(usize),
    Fit(usize),
    OutputToggle,
    /// 候选栏：0 = 示例候选 / 1 = 空闲态（logo + 工具栏图标占位）
    CandIdle(usize),
}

/// 版本兼容：目标（"latest" 或版本号）≥ 模板 `min_app_version`（数字段比较）。
fn version_at_least(target: &str, min: &str) -> bool {
    if target == "latest" {
        return true;
    }
    let parse = |s: &str| -> (u32, u32, u32) {
        let mut it = s.split('.');
        (
            it.next().and_then(|p| p.parse().ok()).unwrap_or(0),
            it.next().and_then(|p| p.parse().ok()).unwrap_or(0),
            it.next().and_then(|p| p.parse().ok()).unwrap_or(0),
        )
    };
    parse(target) >= parse(min)
}

/// 路径显示：`$HOME/…` → `~/…`（最近列表行短）。
fn shorten_home(path: &str) -> String {
    if let Some(home) = std::env::var_os("HOME") {
        let home = home.to_string_lossy().to_string();
        if let Some(rest) = path.strip_prefix(home.as_str()) {
            return format!("~{rest}");
        }
    }
    path.to_string()
}

/// 字节数人类可读。
fn format_bytes(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1024 * 1024 {
        format!("{:.0} KB", n as f64 / 1024.0)
    } else {
        format!("{:.1} MB", n as f64 / (1024.0 * 1024.0))
    }
}

/// 工作台根实体。
pub struct Workspace {
    /// 页面路由：底页（启动屏/工作台）+ 覆盖层栈
    router: Router,
    project: OpenProject,
    templates: Vec<TemplateCard>,
    left_tab: LeftTab,
    inspector_tab: InspectorTab,
    /// 状态栏消息
    status: SharedString,
    /// 左栏 / 右栏折叠
    left_collapsed: bool,
    inspector_collapsed: bool,
    /// 预览模式（舞台工具条 Segmented；视图菜单同步）
    mode: PreviewMode,
    /// 舞台取景（固定键盘裁切；设备框随 4.2b 交互再议）
    fit: PreviewFit,
    /// 配置键盘 section（`keyboard.<段>` 带 `keys` 者 = 可切换键盘页）
    sections: Vec<String>,
    /// 当前舞台 section
    stage_section: String,
    /// 舞台 YAML 视图
    stage_yaml: bool,
    /// 舞台布局下拉（section + YAML）
    stage_view_select: Entity<SelectState<Vec<String>>>,
    /// 舞台布局下拉当前 items（变化时 set_items）
    stage_view_items: Vec<String>,
    /// 舞台设备档
    stage_device: DeviceProfile,
    /// 舞台明暗
    stage_dark: DarkMode,
    /// 舞台配色方案（None = 默认）
    stage_scheme: Option<String>,
    /// 方案选项（config color_schemes 键）
    scheme_options: Vec<String>,
    /// 预览配色方案下拉
    scheme_select: Entity<SelectState<Vec<String>>>,
    /// 预览配色方案下拉当前 items
    scheme_select_items: Vec<String>,
    /// 主题页签配色方案下拉（编辑对象）
    theme_scheme_select: Entity<SelectState<Vec<String>>>,
    /// 主题页签配色方案下拉当前 items
    theme_scheme_items: Vec<String>,
    /// 常规页签浅色主题下拉（style.color_scheme.light）
    light_theme_select: Entity<SelectState<Vec<String>>>,
    /// 常规页签深色主题下拉（style.color_scheme.dark）
    dark_theme_select: Entity<SelectState<Vec<String>>>,
    light_theme_items: Vec<String>,
    dark_theme_items: Vec<String>,
    /// 下拉选中项回显守卫（渲染期同步，防空闲循环）
    light_theme_synced: Option<String>,
    dark_theme_synced: Option<String>,
    /// 布局页签键盘段下拉
    layout_section_select: Entity<SelectState<Vec<String>>>,
    /// 布局类型下拉（段 type：full/t9/…/自定义）
    /// 布局页签键盘段下拉当前 items
    layout_section_items: Vec<String>,
    /// 舞台缩放
    stage_zoom: PreviewZoom,
    /// 玻璃态预览模拟 backdrop
    stage_backdrop: PreviewBackdrop,
    /// 候选栏空闲态（logo + 工具栏图标占位；示例候选 = false）
    stage_cand_idle: bool,
    /// 输出区显示开关
    output_visible: bool,
    /// 舞台输出缓冲（机器 OutputChanged）
    stage_output: String,
    /// 选中键（编辑态：key_id + config JSON Pointer）
    stage_selected: Option<(String, Option<String>)>,
    /// 当前目标版本（"latest" 或具体版本号）
    target: String,
    version_select: Entity<SelectState<Vec<String>>>,
    /// 当前 custom 校验摘要
    validation: Option<ValidationSummary>,
    /// 预览组件（KeyboardPreview）
    preview: Entity<KeyboardPreview>,
    /// 实际基座版本（标题降级提示；Rendered 事件）
    preview_base: Option<String>,
    /// 独立预览窗口根（弱句柄；窗口关闭自动失效）
    preview_win: Option<gpui_kit::WeakEntity<PreviewWindowRoot>>,
    /// 最近工程（左栏「我的工程」页签；`~/.local/share/ximecgen/recent.json`）
    recents: Vec<RecentEntry>,
    /// 未保存确认挂起（确认卡片）
    pending: Option<PendingAction>,
    /// 用户已确认退出（窗口关闭拦截放行）
    force_quit: bool,
    /// 根焦点句柄（快捷键派发起点：无聚焦输入时 ⌘Q 等仍能进 "Workspace" keymap）
    focus: gpui_kit::FocusHandle,
    /// custom 文本撤销栈 / 重做栈
    undo: Vec<String>,
    redo: Vec<String>,
    /// 拖放暂存（FileDropEvent::Entered 路径 → Submit 消费）
    drop_paths: Option<Vec<PathBuf>>,
    /// 最近一次成功预览耗时（状态栏 dev 耗时）
    preview_ms: Option<u128>,
    /// 最近一次预览请求发起时刻
    preview_started: Option<std::time::Instant>,
    /// 文件树展开目录（工程相对路径）
    tree_open: std::collections::HashSet<String>,
    /// 文件树选中（工程相对路径）
    tree_selected: Option<String>,
    /// 命令面板输入（构造期建好——on_action 无 Window）
    palette_input: Entity<InputState>,
    /// 应用设置（settings.json）
    settings: AppSettings,
    /// 导出格式：false=YAML true=.xly
    export_xly: bool,
    /// 导出前按目标版本清理不支持字段
    export_prune: bool,
    /// 矩阵选中版本（降序列表索引）
    matrix_sel: usize,
    /// 矩阵搜索（名称/id/描述）
    matrix_query: Entity<InputState>,
    /// 矩阵对比模式（选中版本 vs 下一低版本）
    matrix_compare: bool,
    /// 未保存恢复缓冲区（启动读 recovery.json；恢复/丢弃一次）
    recovery: Option<(Option<PathBuf>, String)>,
    /// 设置对话框 UI 字选择
    settings_font: Entity<SelectState<Vec<String>>>,
    /// 设置对话框模板源输入（远端索引 URL/路径）
    template_source_input: Entity<InputState>,
    /// 另存为本地模板对话框：id / 标题 / 描述输入
    tpl_saveas_id: Entity<InputState>,
    tpl_saveas_title: Entity<InputState>,
    tpl_saveas_desc: Entity<InputState>,
    /// 导入结果详情（ImportResult 覆盖层数据）
    import_report: Option<ImportReport>,
    /// 模板源同步状态文本
    template_sync_status: SharedString,
    /// 模板源同步中（防重入）
    template_sync_busy: bool,
    /// 设置打开后待同字选择（render 有 Window 时消费）
    font_sync_pending: bool,
    /// 打开工程后待回显目标版本 Select（render 有 Window 时消费）
    version_sync_pending: bool,
    /// 资源版本（资源增删改/替换后递增 → 预览重置 env/缓存）
    asset_rev: u64,
    /// 主窗口渲染缩放（窗口 `scale_factor`；DPI 变化 → 全分辨率重绘）
    window_scale: f32,
    /// 命令面板选中行
    palette_selected: usize,
    /// 面板打开后待聚焦输入（render 有 Window 时消费）
    palette_focus_pending: bool,
    /// 启动屏模板搜索框
    tpl_search: Entity<InputState>,
    /// 启动屏风格过滤（单选 tag；None = 全部）
    tpl_tag: Option<SharedString>,
    /// 启动屏兼容过滤（仅显示与目标版本兼容；目标为 latest 时无意义）
    tpl_compat_only: bool,
    /// custom 解析缓存（(文本, Value)）
    form_cache: Option<(String, Value)>,
    /// 表单输入订阅句柄（drop 即退订——必须持有）
    form_subs: Vec<gpui_kit::Subscription>,
    /// 颜色行选择器状态（懒建，与 form_inputs 同 path 键）
    color_picker_states: HashMap<String, Entity<ColorPickerState>>,
    color_subs: Vec<gpui_kit::Subscription>,
    /// 2D 饱和度/明度面原点（窗口坐标；on_prepaint 记录，指针换算用）
    color_sq_origin: Option<gpui_kit::Point<gpui_kit::Pixels>>,
    /// hue 条原点
    color_hue_origin: Option<gpui_kit::Point<gpui_kit::Pixels>>,
    /// 表单输入框（懒建；key = 解析后 pointer）
    form_inputs: HashMap<String, Entity<InputState>>,
    /// 长枚举下拉状态（>6 选项的 Select：per-path SelectState + 选项快照）
    #[allow(clippy::type_complexity)]
    form_selects: HashMap<String, (Entity<SelectState<Vec<String>>>, Vec<String>)>,
    /// pointer → 上次同步到输入框的来源文本（变化才回写；防 blur 前重置读旧值）
    form_synced: HashMap<String, String>,
    /// pointer → 字段类型（Enter/失焦提交；含无输入框的 choice 字段）
    form_types: HashMap<String, FieldType>,
    /// 仅显示当前版本支持项（表单过滤）
    version_filter: bool,
    /// 配色分区选中方案（None = 首个/默认）
    scheme_edit: Option<String>,
    /// 「从基座复制」弹层开合
    scheme_copy_pop: bool,
    /// 「方案操作」（⋯）菜单开合
    scheme_more_pop: bool,
    /// 方案下拉已同步到控件的 sel（防渲染期 set+notify 收敛不了成循环）
    theme_synced: Option<String>,
    /// 检查器跳转字段高亮（矩阵/校验面板跳入）
    inspector_highlight: Option<String>,
    /// 布局分区编辑的键盘段（None = 跟随舞台 section）
    layout_section: Option<String>,
    /// 布局选中 chip（行下标, 元素下标）
    layout_sel: Option<(usize, usize)>,
    /// 布局按键检查器选中的键 id（可不来自行，如面板/T9 的 keys）
    layout_key: Option<String>,
    /// 预览点键聚焦视图（右栏只出该键检查器；None = 完整布局结构页）
    key_focus: Option<String>,
    /// 设备推送：扫描状态
    device_scan: device_push::DeviceScan,
    /// 设备推送：选中设备（base URL）
    device_sel: Option<String>,
    /// 设备推送：推送进度/回执
    device_push: Option<device_push::DevicePushState>,
    /// 设备推送：手动 URL 输入
    device_url: Entity<InputState>,
    /// 设备推送：.xly 包字节数缓存（打开对话框重算一次，避免每帧打包）
    device_pkg_bytes: Option<usize>,
    /// 新键输入要追加到的数组路径（layout.left / right）
    layout_list_target: Option<String>,
    /// 动作预设编辑选中名
    actions_sel: Option<String>,
    /// 布局按键检查器展开的手势槽（None = tap）
    layout_slot_open: Option<String>,
    /// 布局插入新键 id 输入
    layout_new_key: Entity<InputState>,
    /// 自定义段类型输入（Enter 提交）
    layout_sec_type_new: Entity<InputState>,
    /// 行内添加键输入激活的行（None = 各行显示 ＋ chip）
    layout_row_add: Option<usize>,
    /// YAML 编辑器（代码编辑器模式，YAML 高亮）
    yaml_editor: Entity<EditorState>,
    /// YAML 编辑会话起点（1.5s 内合并撤销项）
    yaml_last_edit: Option<std::time::Instant>,
    /// 自动保存代号（代际合并防抖：只有最新代号的任务落盘）
    save_gen: u64,
    /// 格式化待执行（on_mouse_down 无 Window；render 有 Window 时消费）
    yaml_format_pending: bool,
    /// YAML 编辑器定位待定（键路径字节区间；stage render 消费后选中+滚动）
    yaml_reveal_pending: Option<std::ops::Range<usize>>,
    /// 最近有效 custom（解析失败时预览保留上一有效帧）
    last_valid_custom: Option<String>,
    /// 通用表单描述符（构造期取一次）
    descriptors: Vec<FieldDescriptor>,
}

impl Workspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let lib = builtin_library();
        let feats_catalog = Catalog::builtin();
        let templates = lib
            .templates
            .iter()
            .map(|t| {
                let mut paths = Vec::new();
                if let Some(text) = lib.config_text(t) {
                    if let Ok(v) = parser::yaml_to_value(text) {
                        xime_versions::collect_key_paths(&v, "", &mut paths);
                    }
                }
                let mut req: std::collections::BTreeMap<String, String> = Default::default();
                for path in &paths {
                    for f in feats_catalog.features_for_path(path) {
                        req.entry(f.id.clone())
                            .or_insert_with(|| f.introduced_in.clone());
                    }
                }
                TemplateCard {
                    id: t.id.clone().into(),
                    title: t.title.clone().into(),
                    description: t.description.clone().into(),
                    tags: t.tags.iter().map(|s| s.clone().into()).collect(),
                    min_app_version: t.min_app_version.clone().map(Into::into),
                    assets: t.assets.len(),
                    required_features: req
                        .into_iter()
                        .map(|(id, intro)| (id.into(), intro.into()))
                        .collect(),
                    preview: template_preview_image(t.preview_image.as_deref()),
                }
            })
            .collect();

        let mut versions = vec![LATEST_LABEL.to_string()];
        versions.extend(
            Catalog::builtin()
                .versions_sorted()
                .iter()
                .map(|v| v.version.clone()),
        );
        let version_select =
            cx.new(|cx| SelectState::new(versions.clone(), Some(IndexPath::default()), window, cx));
        let stage_view_select = cx.new(|cx| {
            SelectState::new(
                vec!["qwerty".to_string(), "YAML".to_string()],
                Some(IndexPath::default()),
                window,
                cx,
            )
        });
        let scheme_select = cx.new(|cx| {
            SelectState::new(
                vec!["默认".to_string()],
                Some(IndexPath::default()),
                window,
                cx,
            )
        });
        let theme_scheme_select =
            cx.new(|cx| SelectState::new(Vec::<String>::new(), None, window, cx));

        // 常规页签浅色/深色主题下拉（选项 = 基座 ∪ custom 方案池 + 回显值）
        let light_theme_select =
            cx.new(|cx| SelectState::new(Vec::<String>::new(), None, window, cx));
        let dark_theme_select =
            cx.new(|cx| SelectState::new(Vec::<String>::new(), None, window, cx));
        let layout_section_select =
            cx.new(|cx| SelectState::new(Vec::<String>::new(), None, window, cx));

        // 启动屏模板搜索框
        let tpl_search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索模板…"));
        // 命令面板输入（构造期建好；on_action 无 Window）
        let palette_input = cx.new(|cx| InputState::new(window, cx).placeholder("输入命令…"));
        let layout_new_key = cx.new(|cx| InputState::new(window, cx).placeholder("新键 id…"));
        let layout_sec_type_new =
            cx.new(|cx| InputState::new(window, cx).placeholder("＋ 自定义类型… Enter 提交"));
        let yaml_editor = cx.new(|cx| EditorState::new(window, cx).language("yaml"));
        let matrix_query = cx.new(|cx| InputState::new(window, cx).placeholder("搜索特性…"));
        // 设置对话框 UI 字选择
        let settings_font = cx.new(|cx| {
            SelectState::new(
                UI_FONTS.iter().map(|(l, _)| l.to_string()).collect(),
                Some(IndexPath::default()),
                window,
                cx,
            )
        });
        let init_settings = settings_load();
        let template_source_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("远端索引 URL 或本地路径")
                .default_value(init_settings.template_source.clone())
        });
        let tpl_saveas_id =
            cx.new(|cx| InputState::new(window, cx).placeholder("模板 id（小写字母/数字/下划线）"));
        let tpl_saveas_title =
            cx.new(|cx| InputState::new(window, cx).placeholder("标题（缺省 id）"));
        let tpl_saveas_desc = cx.new(|cx| InputState::new(window, cx).placeholder("描述（可选）"));
        let template_sync_status: SharedString = match template_index_cache_load() {
            Some(text) => match xime_layouts::remote::parse_remote_index_yaml(&text) {
                Ok(idx) => format!(
                    "上次同步：{} 个远端模板{}",
                    idx.layouts.len(),
                    if idx.updated_at.is_empty() {
                        String::new()
                    } else {
                        format!("（更新于 {}）", idx.updated_at)
                    }
                )
                .into(),
                Err(e) => format!("索引缓存无法解析：{e}").into(),
            },
            None => "尚未同步".into(),
        };

        // 输入订阅（必须 detach/持有；局部 Subscription 返回即退订）
        cx.subscribe(&matrix_query, |_t: &mut Self, _e, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        cx.subscribe(&yaml_editor, |this: &mut Self, _e, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                let text = this.yaml_editor.read(cx).value().to_string();
                this.commit_yaml(text, cx);
            }
        })
        .detach();
        cx.subscribe(&layout_new_key, |this: &mut Self, _e, ev, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                let kid = this
                    .layout_new_key
                    .read(cx)
                    .value()
                    .to_string()
                    .trim()
                    .to_string();
                if !kid.is_empty() {
                    this.layout_chip_add(&kid, cx);
                }
            }
        })
        .detach();
        // 自定义类型 Enter 提交（不清空输入，与 layout_new_key 同惯例）
        cx.subscribe(&layout_sec_type_new, |this: &mut Self, _e, ev, cx| {
            if matches!(ev, InputEvent::PressEnter { .. }) {
                let t = this
                    .layout_sec_type_new
                    .read(cx)
                    .value()
                    .to_string()
                    .trim()
                    .to_string();
                if !t.is_empty() {
                    this.commit_sec_type(&t, cx);
                }
            }
        })
        .detach();
        cx.subscribe(&tpl_search, |_t: &mut Self, _e, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        // 命令面板输入：Change 重置选中；PressEnter 执行当前项。
        // 输入框按键在 "Input" 上下文被编辑器消费（keymap 焦点节点优先于
        // 根 "Workspace"），键盘事件到不了菜单绑定——走事件订阅兜住。
        {
            let weak_pal = cx.entity().downgrade();
            window
                .subscribe(&palette_input, cx, move |_e, ev: &InputEvent, _w, cx| {
                    let Some(this) = weak_pal.upgrade() else {
                        return;
                    };
                    this.update(cx, |this, cx| match ev {
                        InputEvent::Change => {
                            this.palette_selected = 0;
                            cx.notify();
                        }
                        InputEvent::PressEnter { .. } => {
                            let list = this.palette_matches(cx);
                            if let Some(&(_, _, cmd)) = list.get(this.palette_selected) {
                                this.palette_exec(cmd, cx);
                            }
                        }
                        _ => {}
                    });
                })
                .detach();
        }
        cx.subscribe(&settings_font, |this: &mut Self, _, ev, cx| {
            if let SelectEvent::Confirm(Some(label)) = ev {
                let fam = UI_FONTS
                    .iter()
                    .find(|(l, _)| l == label)
                    .map(|(_, f)| *f)
                    .unwrap_or(".SystemUIFont");
                this.settings.ui_font = if fam == ".SystemUIFont" {
                    String::new()
                } else {
                    fam.to_string()
                };
                this.change_settings(cx);
            }
        })
        .detach();

        // 根焦点：keymap（⌘Q 等）在无聚焦输入时的派发起点
        let focus = cx.focus_handle();

        let preview = cx.new(|_| KeyboardPreview::new(Default::default()));

        // 目标版本选择 → meta + 预览重渲染（订阅须在 move 进结构体前建立）
        cx.subscribe(&version_select, |this: &mut Self, _, ev, cx| {
            if let SelectEvent::Confirm(Some(label)) = ev {
                this.target = if label == LATEST_LABEL {
                    "latest".into()
                } else {
                    label.clone()
                };
                this.project.meta.target = this.target.clone();
                this.project.dirty = true;
                this.status = format!("目标版本：{label}（保存后写入工程）").into();
                this.sync_preview(cx);
            }
        })
        .detach();
        cx.subscribe(&stage_view_select, |this: &mut Self, _, ev, cx| {
            if let SelectEvent::Confirm(Some(label)) = ev {
                if label == "YAML" {
                    this.stage_yaml = true;
                } else {
                    this.stage_yaml = false;
                    if this.stage_section != *label {
                        this.stage_section = label.clone();
                        this.sync_preview(cx);
                    }
                }
                cx.notify();
            }
        })
        .detach();
        cx.subscribe(&scheme_select, |this: &mut Self, _, ev, cx| {
            if let SelectEvent::Confirm(Some(label)) = ev {
                let idx = this
                    .scheme_select_items
                    .iter()
                    .position(|s| s == label)
                    .unwrap_or(0);
                this.apply_tool_pick(ToolPick::Scheme(idx), cx);
            }
        })
        .detach();
        cx.subscribe(&theme_scheme_select, |this: &mut Self, _, ev, cx| {
            if let SelectEvent::Confirm(Some(label)) = ev {
                this.scheme_edit = Some(label.clone());
                // 舞台预览同步编辑中方案（resolve_palette 优先 stage_scheme，
                // 否则落在首个方案 → 改色预览不动）
                this.stage_scheme = Some(label.clone());
                this.sync_preview(cx);
                cx.notify();
            }
        })
        .detach();
        // 常规页签浅色/深色主题下拉：选方案 id → 写配置 + 预览跟随
        cx.subscribe(&light_theme_select, |this: &mut Self, _, ev, cx| {
            if let SelectEvent::Confirm(Some(id)) = ev {
                this.apply_style_theme("/style/color_scheme/light", id.clone(), cx);
            }
        })
        .detach();
        cx.subscribe(&dark_theme_select, |this: &mut Self, _, ev, cx| {
            if let SelectEvent::Confirm(Some(id)) = ev {
                this.apply_style_theme("/style/color_scheme/dark", id.clone(), cx);
            }
        })
        .detach();
        cx.subscribe(&layout_section_select, |this: &mut Self, _, ev, cx| {
            if let SelectEvent::Confirm(Some(label)) = ev {
                this.layout_section = Some(label.clone());
                this.layout_sel = None;
                this.layout_key = None;
                this.key_focus = None;
                cx.notify();
            }
        })
        .detach();

        let init_device = match init_settings.default_device.as_str() {
            "phone-landscape" => DeviceProfile::PhoneLandscape,
            "tablet" => DeviceProfile::Tablet,
            _ => DeviceProfile::PhonePortrait,
        };
        let mut this = Self {
            router: Router::default(),
            project: OpenProject::default(),
            templates,
            left_tab: LeftTab::default(),
            inspector_tab: InspectorTab::default(),
            status: "就绪".into(),
            left_collapsed: false,
            inspector_collapsed: false,
            // 舞台固定选择模式（点按选键定位配置；静态/模拟无独立价值）
            mode: PreviewMode::Select,
            fit: PreviewFit::Keyboard,
            sections: Vec::new(),
            stage_section: "qwerty".into(),
            stage_yaml: false,
            stage_view_select,
            stage_view_items: vec!["qwerty".into(), "YAML".into()],
            stage_device: init_device,
            stage_dark: DarkMode::FollowSystem,
            stage_scheme: None,
            scheme_options: Vec::new(),
            scheme_select,
            scheme_select_items: vec!["默认".into()],
            theme_scheme_select,
            theme_scheme_items: Vec::new(),
            light_theme_select,
            dark_theme_select,
            light_theme_items: Vec::new(),
            dark_theme_items: Vec::new(),
            light_theme_synced: None,
            dark_theme_synced: None,
            layout_section_select,
            layout_section_items: Vec::new(),
            stage_zoom: PreviewZoom::Fit,
            stage_backdrop: PreviewBackdrop::None,
            stage_cand_idle: false,
            output_visible: true,
            stage_output: String::new(),
            stage_selected: None,
            target: "latest".into(),
            version_select,
            validation: None,
            preview: preview.clone(),
            preview_base: None,
            preview_win: None,
            recents: recent_load(),
            pending: None,
            force_quit: false,
            focus: focus.clone(),
            undo: Vec::new(),
            redo: Vec::new(),
            drop_paths: None,
            preview_ms: None,
            preview_started: None,
            tree_open: std::collections::HashSet::new(),
            tree_selected: None,
            palette_input,
            form_cache: None,
            form_subs: Vec::new(),
            form_inputs: HashMap::new(),
            form_selects: HashMap::new(),
            form_synced: HashMap::new(),
            color_picker_states: HashMap::new(),
            color_subs: Vec::new(),
            color_sq_origin: None,
            color_hue_origin: None,
            form_types: HashMap::new(),
            version_filter: false,
            scheme_edit: None,
            scheme_copy_pop: false,
            scheme_more_pop: false,
            theme_synced: None,
            inspector_highlight: None,
            layout_section: None,
            layout_sel: None,
            layout_key: None,
            key_focus: None,
            device_scan: device_push::DeviceScan::Idle,
            device_sel: None,
            device_push: None,
            device_url: cx
                .new(|cx| InputState::new(window, cx).placeholder("http://192.168.1.5:5000")),
            device_pkg_bytes: None,
            layout_list_target: None,
            actions_sel: None,
            layout_slot_open: None,
            layout_new_key,
            layout_sec_type_new,
            layout_row_add: None,
            yaml_editor,
            yaml_last_edit: None,
            save_gen: 0,
            yaml_format_pending: false,
            yaml_reveal_pending: None,
            last_valid_custom: None,
            descriptors: parser::get_field_descriptors(),
            settings_font,
            template_source_input,
            tpl_saveas_id,
            tpl_saveas_title,
            tpl_saveas_desc,
            import_report: None,
            template_sync_status,
            template_sync_busy: false,
            font_sync_pending: false,
            version_sync_pending: false,
            asset_rev: 0,
            window_scale: 2.,
            settings: init_settings,
            export_xly: false,
            export_prune: false,
            matrix_sel: 0,
            matrix_query,
            matrix_compare: false,
            recovery: recovery_load(),
            palette_selected: 0,
            palette_focus_pending: false,
            tpl_search,
            tpl_tag: None,
            tpl_compat_only: false,
        };

        // 启动有恢复缓冲区 → 开恢复卡（不可 Esc，需显式选择）
        if this.recovery.is_some() {
            this.router.open(Overlay::Recovery);
        }
        // 初始 sections（默认 custom 的键盘页）
        this.revalidate();
        // 设置生效（外观/字号；启动恢复上次设置）
        let app: &mut App = cx;
        this.apply_settings(app);

        // 初始焦点（窗口激活后快捷键即达）
        window.focus(&focus, cx);

        // 窗口关闭拦截（交通灯）：未保存 → 弹确认卡片并放行 false
        window.on_window_should_close(cx, {
            let weak = cx.entity().downgrade();
            move |_window: &mut Window, cx: &mut App| {
                let Some(this) = weak.upgrade() else {
                    return true;
                };
                let mut close = true;
                this.update(cx, |this: &mut Self, cx| {
                    if this.force_quit || !this.project.dirty {
                        return;
                    }
                    this.ask_confirm(PendingAction::Quit);
                    cx.notify();
                    close = false;
                });
                close
            }
        });

        // 预览事件 → 状态栏
        cx.subscribe(&preview, |this: &mut Self, _, ev: &PreviewEvent, cx| {
            match ev {
                PreviewEvent::Rendered {
                    key_count,
                    base_version,
                    ..
                } => {
                    this.preview_ms = this.preview_started.map(|t| t.elapsed().as_millis());
                    this.preview_base = base_version.clone();
                    this.status = format!("预览就绪（{key_count} 键）").into();
                }
                PreviewEvent::Error { message, .. } => {
                    this.status = format!("预览错误：{message}").into();
                }
                PreviewEvent::PanelChanged { section } => {
                    // 机器面板切换 → 舞台键盘页跟随
                    this.stage_section = section.clone();
                    this.status = format!("面板切换：{section}").into();
                }
                PreviewEvent::OutputChanged { output } => {
                    this.stage_output = output.clone();
                }
                PreviewEvent::KeySelected {
                    key_id,
                    config_pointer,
                } => {
                    this.stage_selected = Some((key_id.clone(), config_pointer.clone()));
                    // 点键 → 按键检查器聚焦
                    this.key_focus = Some(key_id.clone());
                    let mode = this.preview.read(cx).props().mode;
                    match config_pointer {
                        Some(p) if mode == PreviewMode::Select => {
                            // 编辑态：舞台 + 检查器跟随
                            let p = p.clone();
                            this.jump_to_path(&p, cx);
                            this.status = format!("选中键 {key_id} → {p}").into();
                        }
                        Some(p) => {
                            // 模拟态：只聚焦检查器，**不重置舞台段**——
                            // 面板切换键同拍发 PanelChanged + KeySelected，
                            // jump 回写 props.section 会把面板弹回键所在段
                            let sec = p
                                .trim_start_matches('/')
                                .split('/')
                                .nth(1)
                                .unwrap_or("")
                                .to_string();
                            if !sec.is_empty() {
                                this.layout_section = Some(sec);
                            }
                            this.inspector_tab = InspectorTab::Layout;
                            this.status = format!("选中键 {key_id}").into();
                        }
                        None => {
                            this.inspector_tab = InspectorTab::General;
                            this.status = format!("选中键 {key_id}").into();
                        }
                    };
                }
                PreviewEvent::CommitText { text } => {
                    this.status = format!("上屏：{}", text.replace('\n', "↵")).into();
                }
                PreviewEvent::ActionPreviewed { .. } => {}
            }
            cx.notify();
        })
        .detach();

        // 初始渲染：默认 custom（未打开工程时也可见键盘）
        preview.update(cx, |pv, cx| {
            let mut props = pv.props().clone();
            props.custom = DEFAULT_CUSTOM_YAML.to_string();
            props.font_files = preview_fonts(None);
            pv.set_props(props, cx);
        });

        // 菜单栏 + 快捷键（macOS 风格：动作在菜单，titlebar 只留标题）
        crate::menu::install(cx);
        this.register_menu_actions(cx);
        this
    }

    /// 菜单动作 → 工作台方法（`AppContext::on_action` 全局监听 + weak 实体）。
    fn register_menu_actions(&self, cx: &mut Context<Self>) {
        self.on::<FileNewProject>(cx, |t, cx| t.new_project(cx));
        self.on::<FileOpenProject>(cx, |t, cx| t.open_project(cx));
        self.on::<FileTemplates>(cx, |t, cx| {
            t.router.set_page(Page::Start);
            cx.notify();
        });
        self.on::<FileImport>(cx, |t, cx| t.import_dialog(cx));
        self.on::<FileExportYaml>(cx, |t, cx| {
            t.export_xly = false;
            t.open_overlay(Overlay::Export);
            cx.notify();
        });
        self.on::<FileExportXly>(cx, |t, cx| {
            t.export_xly = true;
            t.open_overlay(Overlay::Export);
            cx.notify();
        });
        self.on::<FileDevicePush>(cx, |t, cx| {
            t.open_overlay(Overlay::DevicePush);
            t.device_pkg_bytes = None;
            t.device_scan_start(cx);
            cx.notify();
        });
        self.on::<EditUndo>(cx, |t, cx| t.undo(cx));
        self.on::<EditRedo>(cx, |t, cx| t.redo(cx));
        // 视图：设备三向 / 舞台明暗循环 / 预览模式循环（⌘1/2/3、⇧⌘D、⇧⌘M）
        self.on::<ViewDevicePhone>(cx, |t, cx| t.apply_tool_pick(ToolPick::Device(0), cx));
        self.on::<ViewDeviceLandscape>(cx, |t, cx| t.apply_tool_pick(ToolPick::Device(1), cx));
        self.on::<ViewDeviceTablet>(cx, |t, cx| t.apply_tool_pick(ToolPick::Device(2), cx));
        self.on::<ViewStageDarkCycle>(cx, |t, cx| {
            // 跟随系统 → 浅 → 深 → 跟随系统（ToolPick::Dark 下标同序）
            let next = match t.stage_dark {
                DarkMode::FollowSystem => 1,
                DarkMode::Light => 2,
                DarkMode::Dark => 0,
            };
            t.apply_tool_pick(ToolPick::Dark(next), cx);
        });
        self.on::<ViewModeCycle>(cx, |t, cx| {
            t.mode = match t.mode {
                PreviewMode::Select => PreviewMode::Interactive,
                PreviewMode::Interactive => PreviewMode::Static,
                PreviewMode::Static => PreviewMode::Select,
            };
            t.status = format!(
                "预览模式：{}",
                match t.mode {
                    PreviewMode::Static => "静态",
                    PreviewMode::Select => "选择",
                    PreviewMode::Interactive => "模拟",
                }
            )
            .into();
            t.sync_preview(cx);
        });
        self.on::<FileSave>(cx, |t, cx| t.save(cx));
        self.on::<FileSaveAs>(cx, |t, cx| t.save_as_dialog(cx));
        self.on::<FileTemplateSaveAs>(cx, |t, cx| t.template_saveas_dialog(cx));
        self.on::<FileTemplateReset>(cx, |t, cx| t.template_reset_request(cx));
        self.on::<AppQuit>(cx, |t, cx| t.request_quit(cx));
        self.on::<ViewPalette>(cx, |t, cx| t.open_palette(cx));
        self.on::<Settings>(cx, |t, cx| {
            t.open_overlay(Overlay::Settings);
            // 字选择同步在 render 消费（on_action 无 Window）
            t.font_sync_pending = true;
            cx.notify();
        });
        self.on::<ViewMatrix>(cx, |t, cx| {
            t.open_overlay(Overlay::Matrix);
            t.matrix_sel = 0;
            cx.notify();
        });
        self.on::<ViewPreviewWindow>(cx, |t, cx| t.open_preview_window(cx));
        self.on::<HelpShortcuts>(cx, |t, cx| {
            t.open_overlay(Overlay::Shortcuts);
            cx.notify();
        });
        self.on::<PaletteEnter>(cx, |t, cx| {
            if !t.overlay_open(OverlayKind::Palette) {
                return;
            }
            let list = t.palette_matches(cx);
            if let Some((_, _, cmd)) =
                list.get(t.palette_selected.min(list.len().saturating_sub(1)))
            {
                t.palette_exec(*cmd, cx);
            }
        });
        self.on::<PaletteUp>(cx, |t, cx| {
            if t.overlay_open(OverlayKind::Palette) {
                t.palette_selected = t.palette_selected.saturating_sub(1);
                cx.notify();
            }
        });
        self.on::<PaletteDown>(cx, |t, cx| {
            if t.overlay_open(OverlayKind::Palette) {
                let n = t.palette_matches(cx).len();
                t.palette_selected = (t.palette_selected + 1).min(n.saturating_sub(1));
                cx.notify();
            }
        });
        // 输入框聚焦时 ↑↓ 被编辑器 "Input" 上下文吞掉（MoveUp/MoveDown）——
        // 全局监听同样会收到；输入框侧单行光标移动是 no-op，无害。
        self.on::<MoveUp>(cx, |t, cx| {
            if t.overlay_open(OverlayKind::Palette) {
                t.palette_selected = t.palette_selected.saturating_sub(1);
                cx.notify();
            }
        });
        self.on::<MoveDown>(cx, |t, cx| {
            if t.overlay_open(OverlayKind::Palette) {
                let n = t.palette_matches(cx).len();
                t.palette_selected = (t.palette_selected + 1).min(n.saturating_sub(1));
                cx.notify();
            }
        });
        self.on::<PaletteEscape>(cx, |t, cx| {
            // Esc 弹栈顶可随手关闭的覆盖层（确认/恢复卡不动）
            if t.router.escape() {
                cx.notify();
            }
        });
        self.on::<AppAbout>(cx, |t, cx| {
            t.open_overlay(Overlay::About);
            cx.notify();
        });
    }

    /// 注册一个菜单动作：分发到 weak 实体后执行 `f`。
    fn on<A>(
        &self,
        cx: &mut Context<Self>,
        f: impl Fn(&mut Workspace, &mut Context<Workspace>) + 'static,
    ) where
        A: Action + 'static,
    {
        let weak = cx.entity().downgrade();
        // Context 固有 on_action（元素级）优先——显式取 App 级全局监听
        let app: &mut App = cx;
        app.on_action(move |_: &A, cx: &mut App| {
            if let Some(this) = weak.upgrade() {
                this.update(cx, |this, cx| f(this, cx));
            }
        });
    }

    /// 工程/目标版本/字体 → 预览 props 同步。
    fn sync_preview(&mut self, cx: &mut Context<Self>) {
        self.preview_started = Some(std::time::Instant::now());
        let custom = self.effective_custom();
        let props = self.preview_props(custom);
        let pv = self.preview.clone();
        pv.update(cx, |p, cx| p.set_props(props.clone(), cx));
        // 独立预览窗口同步
        if let Some(w) = self.preview_win.as_ref().and_then(|w| w.upgrade()) {
            w.update(cx, |root, cx| {
                let pv = root.preview.clone();
                pv.update(cx, |p, cx| p.set_props(props, cx));
            });
        }
    }

    /// 预览有效 custom：解析失败时保留上一有效帧（错误显示在校验面板）。
    fn effective_custom(&mut self) -> String {
        let custom = if self.project.custom_text.trim().is_empty() {
            DEFAULT_CUSTOM_YAML.to_string()
        } else {
            self.project.custom_text.clone()
        };
        if parser::yaml_to_value(&custom).is_ok() {
            self.last_valid_custom = Some(custom.clone());
            return custom;
        }
        self.last_valid_custom.clone().unwrap_or(custom)
    }

    /// 舞台预览 props（主舞台 + 独立窗口同源）。
    fn preview_props(&self, custom: String) -> PreviewProps {
        let target = if self.target == "latest" {
            None
        } else {
            Some(self.target.clone())
        };
        let (w, h) = device_dims(self.stage_device);
        PreviewProps {
            custom,
            target,
            font_files: preview_fonts(self.project.dir.as_deref()),
            fit: self.fit,
            section: self.stage_section.clone(),
            device: self.stage_device,
            width_dp: w,
            height_dp: h,
            dark: self.stage_dark,
            scheme: self.stage_scheme.clone(),
            zoom: self.stage_zoom,
            mode: self.mode,
            backdrop: self.stage_backdrop,
            scale: self.window_scale,
            asset_root: self.project.dir.clone(),
            asset_rev: self.asset_rev,
            // 候选栏静态示例（不接真实引擎；后续开放配置 + 可编辑）；
            // 空闲态 = 空 items → 渲染器画 logo + 工具栏图标占位
            candidates: Some(if self.stage_cand_idle {
                Vec::new()
            } else {
                vec!["你好".to_string(), "曦码".to_string(), "输入法".to_string()]
            }),
            home_section: self
                .sections
                .first()
                .cloned()
                .unwrap_or_else(|| "qwerty".into()),
            ..Default::default()
        }
    }
}

// ---------------------------------------------------------------------------
// 动作
// ---------------------------------------------------------------------------

impl Workspace {
    fn revalidate(&mut self) {
        let parsed = if self.project.custom_text.trim().is_empty() {
            Ok(None)
        } else {
            parser::yaml_to_value(&self.project.custom_text).map(Some)
        };
        let value = match parsed {
            Ok(v) => v,
            Err(e) => {
                self.validation = Some(ValidationSummary {
                    errors: 1,
                    warnings: 0,
                    issues: vec![ConfigIssue {
                        path: String::new(),
                        // summary()：saphyr 错误带多行代码框，校验行/错误条只显一行
                        message: format!("YAML 解析失败：{}", e.summary()),
                        severity: "error".into(),
                    }],
                    warn_items: Vec::new(),
                    hints: 0,
                    hint_items: Vec::new(),
                });
                return;
            }
        };
        self.validation = value.as_ref().map(|v| {
            let r = validator::validate(v);
            ValidationSummary {
                errors: r.errors.len(),
                warnings: r.warnings.len(),
                issues: r
                    .errors
                    .iter()
                    .map(|e| ConfigIssue {
                        path: e.path.clone(),
                        message: e.message.clone(),
                        severity: e.severity.clone(),
                    })
                    .collect(),
                warn_items: r
                    .warnings
                    .iter()
                    .map(|e| ConfigIssue {
                        path: e.path.clone(),
                        message: e.message.clone(),
                        severity: e.severity.clone(),
                    })
                    .collect(),
                hints: r.hints.len(),
                hint_items: r
                    .hints
                    .iter()
                    .map(|e| ConfigIssue {
                        path: e.path.clone(),
                        message: e.message.clone(),
                        severity: e.severity.clone(),
                    })
                    .collect(),
            }
        });
        // 键盘页：基座段（t9/number/common_symbols/tablet 等）+ custom 新增/覆盖段
        let base = parser::yaml_to_value(bases::BUILTIN_BASE_YAML).unwrap_or(Value::Null);
        let mut sections = sections_of(&base);
        for s in value.as_ref().map(sections_of).unwrap_or_default() {
            if !sections.contains(&s) {
                sections.push(s);
            }
        }
        self.sections = sections;
        // 配色方案选项：**custom 声明的方案**（编辑器语义 = 编辑 custom；
        // 基座 color_schemes 是框架调色板池，不进列表——`dynamic` 为 Xime
        // 运行时保留，防御性剔除）
        let schemes: Vec<String> = value
            .as_ref()
            .map(color_schemes_of)
            .unwrap_or_default()
            .into_iter()
            .filter(|s| s != "dynamic")
            .collect();
        self.scheme_options = schemes;
        if let Some(s) = &self.stage_scheme {
            if !self.scheme_options.contains(s) {
                self.stage_scheme = None;
            }
        }
        if !self.sections.is_empty() && !self.sections.contains(&self.stage_section) {
            self.stage_section = self.sections[0].clone();
        }
    }

    /// 新目录对话框（NSSavePanel：**输入目录名** + 选父目录 → 应用 `create_dir_all`）。
    /// 基目录 = 当前工程父目录 > HOME；默认名由调用方给（模板 id / 文件名 stem 等）。
    fn prompt_new_directory(
        &mut self,
        default_name: &str,
        cx: &mut Context<Self>,
        on_dir: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static,
    ) {
        let base = self
            .project
            .dir
            .as_deref()
            .and_then(|d| d.parent())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| {
                std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
            });
        let rx = cx.prompt_for_new_path(&base, Some(default_name));
        let weak = cx.entity().downgrade();
        gpui_kit::App::spawn(cx, async move |cx| {
            if let Ok(Ok(Some(path))) = rx.await {
                cx.update(|cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |this, cx| match std::fs::create_dir_all(&path) {
                            Ok(()) => on_dir(this, path, cx),
                            Err(e) => {
                                this.status = format!("创建目录失败：{e}").into();
                                cx.notify();
                            }
                        });
                    }
                });
            }
        })
        .detach();
    }

    fn apply_open(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        recovery_remove(Some(dir.as_path()));
        match load_project(&dir) {
            Ok(p) => {
                self.target = if p.meta.target.is_empty() {
                    "latest".into()
                } else {
                    p.meta.target.clone()
                };
                self.project = p;
                self.version_sync_pending = true;
                self.pending = None;
                self.router.close(OverlayKind::Confirm);
                // 打开工程必进工作台
                self.router.set_page(Page::Workbench);
                // 打开/新建工程是定界操作：清撤销栈
                self.undo.clear();
                self.redo.clear();
                self.status = format!("已打开工程 {}", self.project.name()).into();
                if let Some(d) = self.project.dir.as_deref() {
                    recent_record(d, &self.target, self.project.meta.template.as_deref());
                    self.recents = recent_load();
                }
            }
            Err(e) => {
                self.status = format!("打开失败：{e}").into();
                self.pending = None;
                self.router.close(OverlayKind::Confirm);
            }
        }
        self.revalidate();
        // 舞台默认方案 = 首个 custom 声明（对齐检查器默认选择）。否则
        // stage_scheme 空 → 按基座 style 引用解析，而引用分模式
        // （base: light=lavender_purple / dark=slate_gray）——切深色后
        // primary 被换成基座灰、编辑中的方案色丢失。
        if self.stage_scheme.is_none() && !self.scheme_options.is_empty() {
            self.stage_scheme = self.scheme_options.first().cloned();
        }
        self.sync_preview(cx);
        cx.notify();
    }

    fn apply_new_project(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        self.stage_device = match self.settings.default_device.as_str() {
            "phone-landscape" => DeviceProfile::PhoneLandscape,
            "tablet" => DeviceProfile::Tablet,
            _ => DeviceProfile::PhonePortrait,
        };
        let r = std::fs::create_dir_all(dir.join(".ximecgen")).and_then(|()| {
            let custom_path = dir.join("xime.custom.yaml");
            if !custom_path.exists() {
                std::fs::write(&custom_path, DEFAULT_CUSTOM_YAML)?;
            }
            let meta = ProjectMeta {
                schema_version: "1".into(),
                target: self.target.clone(),
                custom: "xime.custom.yaml".into(),
                created: None,
                template: None,
            };
            let text =
                toml::to_string_pretty(&meta).map_err(|e| std::io::Error::other(e.to_string()))?;
            std::fs::write(dir.join(".ximecgen/project.toml"), text)?;
            Ok(())
        });
        match r {
            Ok(()) => self.apply_open(dir, cx),
            Err(e) => {
                self.status = format!("新建失败：{e}").into();
                cx.notify();
            }
        }
    }

    fn apply_save_as(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        self.project.dir = Some(dir);
        match save_project(&self.project) {
            Ok(()) => {
                self.project.dirty = false;
                self.status = "工程已另存".into();
                if let Some(d) = self.project.dir.as_deref() {
                    recent_record(d, &self.target, self.project.meta.template.as_deref());
                    self.recents = recent_load();
                }
            }
            Err(e) => self.status = format!("另存失败：{e}").into(),
        }
        cx.notify();
    }

    fn new_project(&mut self, cx: &mut Context<Self>) {
        self.prompt_new_directory("new-project", cx, |this, dir, cx| this.request_new(dir, cx));
    }

    fn open_project(&mut self, cx: &mut Context<Self>) {
        self.prompt_directory("选择工程目录", cx, |this, dir, cx| {
            this.request_open(dir, cx)
        });
    }

    /// 打开工程（脏 → 确认卡片）。
    fn request_open(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        if self.project.dir.as_deref() == Some(dir.as_path()) && !self.project.dirty {
            self.status = format!("已在工作台：{}", self.project.name()).into();
            cx.notify();
            return;
        }
        if self.project.dirty {
            self.ask_confirm(PendingAction::OpenDir(dir));
            cx.notify();
        } else {
            self.apply_open(dir, cx);
        }
    }

    /// 新建工程（脏 → 确认卡片）。
    fn request_new(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        if self.project.dirty {
            self.ask_confirm(PendingAction::NewDir(dir));
            cx.notify();
        } else {
            self.apply_new_project(dir, cx);
        }
    }

    /// 确认卡片：保存当前工程（有目录才可能保存）。
    fn confirm_save(&mut self) -> bool {
        if self.project.dir.is_none() {
            return false;
        }
        match save_project(&self.project) {
            Ok(()) => {
                self.project.dirty = false;
                recovery_remove(self.project.dir.as_deref());
                true
            }
            Err(e) => {
                self.status = format!("保存失败：{e}").into();
                false
            }
        }
    }

    /// 退出：未保存 → 确认卡片（⌘Q 菜单与窗口关闭拦截共用）。
    fn request_quit(&mut self, cx: &mut Context<Self>) {
        if self.force_quit || !self.project.dirty {
            let app: &mut App = cx;
            app.quit();
            return;
        }
        self.ask_confirm(PendingAction::Quit);
        cx.notify();
    }

    /// 确认卡片取消。
    fn cancel_pending(&mut self, cx: &mut Context<Self>) {
        self.pending = None;
        self.router.close(OverlayKind::Confirm);
        cx.notify();
    }

    /// 确认卡片「不保存」：OpenDir/NewDir/DropImport/Template/DeleteProject → 直接执行；Quit → 放行退出。
    fn confirm_discard(&mut self, cx: &mut Context<Self>) {
        self.router.close(OverlayKind::Confirm);
        match self.pending.take() {
            Some(PendingAction::OpenDir(dir)) => self.apply_open(dir, cx),
            Some(PendingAction::NewDir(dir)) => self.apply_new_project(dir, cx),
            Some(PendingAction::DropImport(path)) => self.import_path(&path, cx),
            Some(PendingAction::Template(id)) => self.apply_template(&id, cx),
            Some(PendingAction::TemplateReset) => self.run_template_reset(cx),
            Some(PendingAction::DeleteProject(dir)) => self.delete_project(&dir, cx),
            Some(PendingAction::Quit) => {
                self.force_quit = true;
                let app: &mut App = cx;
                app.quit();
            }
            None => {}
        }
    }

    /// 确认卡片「保存并继续」。
    fn confirm_save_and(&mut self, cx: &mut Context<Self>) {
        if !self.confirm_save() {
            return;
        }
        self.router.close(OverlayKind::Confirm);
        match self.pending.take() {
            Some(PendingAction::OpenDir(dir)) => self.apply_open(dir, cx),
            Some(PendingAction::NewDir(dir)) => self.apply_new_project(dir, cx),
            Some(PendingAction::DropImport(path)) => self.import_path(&path, cx),
            Some(PendingAction::Template(id)) => self.apply_template(&id, cx),
            Some(PendingAction::TemplateReset) => self.run_template_reset(cx),
            Some(PendingAction::DeleteProject(dir)) => self.delete_project(&dir, cx),
            Some(PendingAction::Quit) => {
                let app: &mut App = cx;
                app.quit();
            }
            None => cx.notify(),
        }
    }

    /// 最近列表移除一条。
    fn remove_recent_dir(&mut self, dir: &std::path::Path) {
        recent_remove(dir);
        self.recents = recent_load();
    }

    // ―― 撤销/重做 ――

    /// custom 文本变化入口（压撤销栈）。原始 YAML 编辑器接入后用——模板套用
    /// 已改走「建目录工程」，导入/打开是定界操作清栈。
    fn mutate_custom(&mut self, text: String, cx: &mut Context<Self>) {
        if self.project.custom_text == text {
            return;
        }
        // 外部改动（表单/布局）断 YAML 编辑会话
        self.yaml_last_edit = None;
        self.undo
            .push(std::mem::take(&mut self.project.custom_text));
        if self.undo.len() > UNDO_MAX {
            self.undo.drain(..self.undo.len() - UNDO_MAX);
        }
        self.redo.clear();
        self.project.custom_text = text;
        self.project.dirty = true;
        recovery_write(self.project.dir.as_deref(), &self.project.custom_text);
        self.revalidate();
        self.sync_preview(cx);
        self.schedule_save(cx);
        cx.notify();
    }

    /// 自动保存：文本变化后防抖落盘（custom + project.toml）。
    ///
    /// 代号计数合并高频变化（调色盘拖拽逐帧提交等）只写一次；写完代号
    /// 仍最新且内容未变才清脏 + 清恢复缓冲。未命名工程（无目录）留内存，
    /// 由 ⌘S 提示另存为。
    fn schedule_save(&mut self, cx: &mut Context<Self>) {
        if self.project.dir.is_none() {
            return;
        }
        self.save_gen += 1;
        let gen = self.save_gen;
        let weak = cx.entity().downgrade();
        gpui_kit::App::spawn(cx, async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(600))
                .await;
            // 代号检查：更新编辑已到达 → 让位给下一次任务
            let snap = weak
                .update(cx, |t, _| {
                    (t.save_gen == gen).then(|| (t.project.dir.clone(), t.project.clone()))
                })
                .ok()
                .flatten();
            let Some((dir, proj)) = snap else { return };
            let Some(dir) = dir else { return };
            let text = proj.custom_text.clone();
            if let Err(e) = save_project(&proj) {
                cx.update(|cx| {
                    if let Some(t) = weak.upgrade() {
                        t.update(cx, |t, _| t.status = format!("自动保存失败：{e}").into());
                    }
                });
                return;
            }
            cx.update(|cx| {
                if let Some(t) = weak.upgrade() {
                    t.update(cx, |t, cx| {
                        if t.save_gen == gen && t.project.custom_text == text {
                            t.project.dirty = false;
                            recovery_remove(Some(&dir));
                            t.status = "已自动保存".into();
                            cx.notify();
                        }
                    });
                }
            });
        })
        .detach();
    }

    /// YAML 编辑器提交（1.5s 会话内合并撤销项）。
    fn commit_yaml(&mut self, text: String, cx: &mut Context<Self>) {
        if self.project.custom_text == text {
            self.yaml_last_edit = None;
            return;
        }
        let coalesce = self
            .yaml_last_edit
            .is_some_and(|t| t.elapsed().as_millis() < 1500);
        if !coalesce {
            self.undo
                .push(std::mem::take(&mut self.project.custom_text));
            if self.undo.len() > UNDO_MAX {
                self.undo.drain(..self.undo.len() - UNDO_MAX);
            }
            self.redo.clear();
            self.project.custom_text = text.clone();
        } else {
            self.project.custom_text = text.clone();
        }
        self.yaml_last_edit = Some(std::time::Instant::now());
        self.project.dirty = true;
        recovery_write(self.project.dir.as_deref(), &self.project.custom_text);
        self.revalidate();
        self.sync_preview(cx);
        self.schedule_save(cx);
        cx.notify();
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(self.project.custom_text.clone());
            self.project.custom_text = prev;
            self.project.dirty = true;
            self.yaml_last_edit = None;
            self.status = "已撤销".into();
            self.revalidate();
            self.sync_preview(cx);
            self.schedule_save(cx);
            cx.notify();
        }
    }

    fn redo(&mut self, cx: &mut Context<Self>) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(self.project.custom_text.clone());
            self.project.custom_text = next;
            self.project.dirty = true;
            self.yaml_last_edit = None;
            self.status = "已重做".into();
            self.revalidate();
            self.sync_preview(cx);
            self.schedule_save(cx);
            cx.notify();
        }
    }

    // ―― 设置 ――

    /// 设置生效：外观（light/dark/system 取窗口外观）+ 基础/等宽字号。
    fn apply_settings(&self, cx: &mut App) {
        match self.settings.appearance.as_str() {
            "dark" => Theme::change(ThemeMode::Dark, None, cx),
            "system" => Theme::sync_system_appearance(None, cx),
            _ => Theme::change(ThemeMode::Light, None, cx),
        }
        Theme::update(cx, |t| {
            t.font_size = gpui_kit::px(self.settings.font_size as f32);
            t.mono_font_size = gpui_kit::px(self.settings.mono_font_size as f32);
            t.font_family = if self.settings.ui_font.is_empty() {
                ".SystemUIFont".into()
            } else {
                self.settings.ui_font.as_str().into()
            };
            // 现代化视觉：圆角/轻阴影 + 中性灰底 + indigo 强调色
            t.radius = gpui_kit::px(8.);
            t.radius_lg = gpui_kit::px(16.);
            t.shadow = true;
            let c = |hex: u32| -> gpui_kit::Hsla { gpui_kit::rgb(hex).into() };
            let dark = matches!(t.mode, ThemeMode::Dark);
            let colors = &mut t.colors;
            if dark {
                // HeroUI 深色：近黑底 + 蓝色主强调 + 中性灰层次
                colors.background = c(0x0B_0B0E);
                colors.foreground = c(0xEC_EDEE);
                colors.border = c(0x2A_2A2F);
                colors.sidebar = c(0x131316);
                colors.sidebar_border = c(0x27_272A);
                colors.sidebar_foreground = c(0xEC_EDEE);
                colors.sidebar_accent = c(0x1E_1E22);
                colors.sidebar_accent_foreground = c(0x66_B2FF);
                colors.sidebar_primary = c(0x00_6FEE);
                colors.sidebar_primary_foreground = c(0xFF_FFFF);
                colors.muted = c(0x1C_1C20);
                colors.muted_foreground = c(0xA1_A1AA);
                colors.accent = c(0x0C_2540);
                colors.accent_foreground = c(0x66_B2FF);
                colors.primary = c(0x00_6FEE);
                colors.primary_foreground = c(0xFF_FFFF);
                colors.primary_hover = c(0x33_8CFF);
                colors.primary_active = c(0x00_5B_C4);
                colors.ring = c(0x00_6FEE);
                colors.input = c(0x3A_3A41);
                colors.popover = c(0x18_181B);
                colors.popover_foreground = c(0xEC_EDEE);
                colors.selection = c(0x00_5B_C4);
                colors.list_hover = c(0x1E_1E22);
                colors.list_active = c(0x0C_2540);
                colors.list_active_border = c(0x00_6FEE);
                colors.tab_bar = c(0x12_1215);
                colors.tab_bar_segmented = c(0x1C_1C20);
                colors.tab_active = c(0x2A_2A30);
                colors.tab_active_foreground = c(0xFF_FFFF);
                colors.tab_foreground = c(0xA1_A1AA);
                colors.title_bar = c(0x12_1215);
                colors.title_bar_border = c(0x27_272A);
                colors.button = c(0x27_272A);
                colors.button_hover = c(0x3F_3F46);
                colors.button_active = c(0x52_525B);
                colors.button_foreground = c(0xEC_EDEE);
                colors.button_primary = c(0x00_6FEE);
                colors.button_primary_hover = c(0x33_8CFF);
                colors.button_primary_active = c(0x00_5BC4);
                colors.button_primary_foreground = c(0xFF_FFFF);
                colors.button_secondary = c(0x78_28C8);
                colors.button_secondary_hover = c(0x93_5DD8);
                colors.button_secondary_active = c(0x60_20A0);
                colors.button_secondary_foreground = c(0xFF_FFFF);
            } else {
                // HeroUI 浅色：干净白底 + #006FEE 主色 + 淡紫蓝强调
                colors.background = c(0xFF_FF_FF);
                colors.foreground = c(0x11_181C);
                colors.border = c(0xE6_E6_EA);
                colors.sidebar = c(0xFA_FA_FB);
                colors.sidebar_border = c(0xE6_E6_EA);
                colors.sidebar_foreground = c(0x11_181C);
                colors.sidebar_accent = c(0xF1_F1F3);
                colors.sidebar_accent_foreground = c(0x00_6FEE);
                colors.sidebar_primary = c(0x00_6FEE);
                colors.sidebar_primary_foreground = c(0xFF_FFFF);
                colors.muted = c(0xF2_F2_F4);
                colors.muted_foreground = c(0x6E_6E78);
                colors.accent = c(0xE6_F1FE);
                colors.accent_foreground = c(0x00_6FEE);
                colors.primary = c(0x00_6FEE);
                colors.primary_foreground = c(0xFF_FFFF);
                colors.primary_hover = c(0x00_5B_C4);
                colors.primary_active = c(0x00_44_93);
                colors.ring = c(0x00_6FEE);
                colors.input = c(0xDC_DC_E1);
                colors.popover = c(0xFF_FFFF);
                colors.popover_foreground = c(0x11_181C);
                colors.selection = c(0x99_CAFF);
                colors.list_hover = c(0xF4_F4F5);
                colors.list_active = c(0xE6_F1FE);
                colors.list_active_border = c(0x00_6FEE);
                colors.tab_bar = c(0xF8_F8FA);
                colors.tab_bar_segmented = c(0xF4_F4F5);
                colors.tab_active = c(0xFF_FFFF);
                colors.tab_active_foreground = c(0x11_181C);
                colors.tab_foreground = c(0x71_717A);
                colors.title_bar = c(0xFF_FFFF);
                colors.title_bar_border = c(0xE4_E4E7);
                colors.button = c(0xF4_F4F5);
                colors.button_hover = c(0xE4_E4E7);
                colors.button_active = c(0xD4_D4D8);
                colors.button_foreground = c(0x11_181C);
                colors.button_primary = c(0x00_6FEE);
                colors.button_primary_hover = c(0x00_5BC4);
                colors.button_primary_active = c(0x00_4493);
                colors.button_primary_foreground = c(0xFF_FFFF);
                colors.button_secondary = c(0x78_28C8);
                colors.button_secondary_hover = c(0x60_20A0);
                colors.button_secondary_active = c(0x4C_1D95);
                colors.button_secondary_foreground = c(0xFF_FFFF);
            }
        });
    }

    /// 设置变更：生效 + 持久化。
    fn change_settings(&mut self, cx: &mut Context<Self>) {
        let app: &mut App = cx;
        self.apply_settings(app);
        settings_save(&self.settings);
        cx.notify();
    }
}

// ---------------------------------------------------------------------------
// 渲染
// ---------------------------------------------------------------------------

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = Theme::global(cx).colors;
        // DPI：窗口 scale_factor 变化（跨显示器）→ 全分辨率重绘
        // （16ms 防抖在 KeyboardPreview 组件侧；同值 no-op）
        let sf = window.scale_factor();
        if (sf - self.window_scale).abs() > 1e-3 {
            self.window_scale = sf;
            self.preview.update(cx, |p, cx| p.set_scale(sf, cx));
        }
        // 命令面板聚焦消费（on_action 无 Window；set_value/focus 需 Window）
        if self.palette_focus_pending {
            self.palette_focus_pending = false;
            self.palette_input
                .update(cx, |i, cx| i.set_value("", window, cx));
            let fh = self.palette_input.focus_handle(cx);
            window.focus(&fh, cx);
        }
        if self.font_sync_pending {
            self.font_sync_pending = false;
            let idx = UI_FONTS
                .iter()
                .position(|(_, f)| *f == self.settings.ui_font)
                .unwrap_or(0);
            self.settings_font.update(cx, |s, cx| {
                s.set_selected_index(Some(IndexPath::new(idx)), window, cx)
            });
        }
        if self.version_sync_pending {
            self.version_sync_pending = false;
            let idx = if self.target == "latest" {
                0
            } else {
                let mut list: Vec<String> = Catalog::builtin()
                    .versions_sorted()
                    .iter()
                    .map(|v| v.version.clone())
                    .collect();
                list.sort_by(|a, b| compare_versions(b, a));
                list.iter()
                    .position(|v| *v == self.target)
                    .map(|i| i + 1)
                    .unwrap_or(0)
            };
            self.version_select.update(cx, |s, cx| {
                s.set_selected_index(Some(IndexPath::new(idx)), window, cx)
            });
        }
        let mut root = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(colors.background)
            .relative()
            .track_focus(&self.focus);
        // 拖放导入（Entered 存路径 → Submit 消费首个文件）；
        // 推送对话框开着时拖入二维码截图 → 扫码配对（解码落地址）
        let weak_drop = cx.entity().downgrade();
        root = root.on_drop(move |ev: &gpui_kit::FileDropEvent, window, cx| match ev {
            gpui_kit::FileDropEvent::Entered { paths, .. } => {
                if let Some(this) = weak_drop.upgrade() {
                    this.update(cx, |this, _| this.drop_paths = Some(paths.0.to_vec()));
                }
            }
            gpui_kit::FileDropEvent::Submit { .. } => {
                if let Some(this) = weak_drop.upgrade() {
                    this.update(cx, |this, cx| {
                        if let Some(path) =
                            this.drop_paths.as_ref().and_then(|p| p.first()).cloned()
                        {
                            this.drop_paths = None;
                            if this.overlay_open(OverlayKind::DevicePush)
                                && device_push::is_qr_image_path(&path)
                            {
                                this.device_qr_drop(path, window, cx);
                            } else if this.project.dirty {
                                // 脏 → 确认卡片（保存并导入 / 不保存导入）；干净直接导
                                this.ask_confirm(PendingAction::DropImport(path));
                                cx.notify();
                            } else {
                                this.import_path(&path, cx);
                            }
                        }
                    });
                }
            }
            _ => {}
        });
        match self.router.page() {
            Page::Start => {
                root = root.child(self.render_start(&colors, cx));
            }
            Page::Workbench => {
                let project_name = self.project.name();
                let dirty_mark = if self.project.dirty { " ●" } else { "" };
                root = root
                    .child(self.render_titlebar(project_name, dirty_mark, &colors, cx))
                    .child(self.render_body(&colors, window, cx))
                    .child(self.render_statusbar(&colors, cx));
            }
        }
        // 覆盖层栈：按打开顺序叠放（栈顶最后画 = 最上层）
        let overlays: Vec<Overlay> = self.router.stack().to_vec();
        for ov in overlays {
            root = match ov {
                Overlay::Confirm => {
                    if self.pending.is_some() {
                        root.child(self.render_confirm(&colors, cx))
                    } else {
                        root
                    }
                }
                Overlay::TemplateDetail(_) => root.child(self.render_template_detail(&colors, cx)),
                Overlay::TemplateSaveAs => root.child(self.render_template_saveas(&colors, cx)),
                Overlay::ImportResult => {
                    if self.import_report.is_some() {
                        root.child(self.render_import_result(&colors, cx))
                    } else {
                        root
                    }
                }
                Overlay::Palette => root.child(self.render_palette(&colors, cx)),
                Overlay::Settings => root.child(self.render_settings(&colors, cx)),
                Overlay::Export => root.child(self.render_export_dialog(&colors, cx)),
                Overlay::DevicePush => root.child(self.render_device_push(&colors, cx)),
                Overlay::Matrix => root.child(self.render_matrix(&colors, window, cx)),
                Overlay::Recovery => {
                    if self.recovery.is_some() {
                        root.child(self.render_recovery(&colors, cx))
                    } else {
                        root
                    }
                }
                Overlay::About => root.child(self.render_about(&colors, cx)),
                Overlay::Shortcuts => root.child(self.render_shortcuts(&colors, cx)),
            };
        }
        root
    }
}

impl Workspace {
    /// 三栏主体。容器查询取确定高度传给 group——`ResizablePanelGroup` 高度是
    /// 内容驱动的（auto），不显式给高会撑爆子级约束（预览 fit 失效）。
    fn render_body(
        &mut self,
        colors: &ThemeColor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // 面板先在闭包外构建（闭包要求 'static，无法借用 self/colors/cx）
        let left = resizable_panel()
            .visible(!self.left_collapsed)
            .size(px(288.))
            .fixed()
            .size_range(px(220.)..px(480.))
            .child(self.render_left(colors, cx));
        let stage = resizable_panel()
            .size_range(px(420.)..px(4096.))
            .child(self.render_stage(colors, window, cx));
        let right = resizable_panel()
            .visible(!self.inspector_collapsed)
            .size(px(360.))
            .fixed()
            .size_range(px(280.)..px(560.))
            .child(self.render_inspector(colors, window, cx));

        container_query(move |size, _, _| {
            div().size_full().flex().overflow_hidden().child(
                h_resizable("workbench")
                    .size(size.height)
                    .child(left)
                    .child(stage)
                    .child(right),
            )
        })
    }

    /// 顶栏（编辑器风格）：左折叠 + 品牌 + 工程名；中间命令搜索；右侧目标版本/详情/右栏开关。
    fn render_titlebar(
        &mut self,
        name: String,
        dirty: &'static str,
        colors: &ThemeColor,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let weak = cx.entity().downgrade();
        let toggle = |id: &'static str, icon: Lucide, left: bool, tip: &'static str| {
            let weak = weak.clone();
            Button::new(id)
                .ghost()
                .small()
                .icon(lucide(icon, 16., colors.muted_foreground))
                .tooltip(tip)
                .on_click(move |_, _, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.update(cx, |this, _| {
                            if left {
                                this.left_collapsed = !this.left_collapsed;
                            } else {
                                this.inspector_collapsed = !this.inspector_collapsed;
                            }
                        });
                    }
                })
        };
        let save_weak = cx.entity().downgrade();
        let save_btn = Button::new("tb-save")
            .ghost()
            .small()
            .icon(lucide(
                Lucide::Save,
                16.,
                if self.project.dirty {
                    colors.primary
                } else {
                    colors.muted_foreground
                },
            ))
            .tooltip("保存工程（⌘S）")
            .on_click(move |_, _, cx| {
                if let Some(this) = save_weak.upgrade() {
                    this.update(cx, |t, cx| t.save(cx));
                }
            });
        let pal_weak = cx.entity().downgrade();
        let palette_btn = div()
            .id("tb-palette")
            .flex()
            .flex_row()
            .items_center()
            .gap(rems(0.375))
            .w(px(300.))
            .h(px(28.))
            .px(rems(0.5))
            .rounded_md()
            .border_1()
            .border_color(colors.border)
            .bg(colors.muted.opacity(0.55))
            .hover(|s| s.bg(colors.muted).border_color(colors.input))
            .cursor_pointer()
            .child(lucide(Lucide::Search, 13., colors.muted_foreground))
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(colors.muted_foreground)
                    .child("搜索命令与设置…"),
            )
            .child(kbd_chip(colors, "⌘K"))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                if let Some(this) = pal_weak.upgrade() {
                    this.update(cx, |t, cx| t.open_palette(cx));
                }
            });
        let info_weak = cx.entity().downgrade();
        let caps = Catalog::builtin().capabilities(&self.target);
        let mut tip = format!("目标版本 {}", caps.version);
        if caps.beyond_catalog {
            tip.push_str(" · 超出目录（按最新工作）");
        } else if let Some(from) = &caps.approximated_from {
            tip.push_str(&format!(" · 近似自 {from}"));
        }
        tip.push_str(&format!(
            " · 支持特性 {} · 未覆盖路径 {} · 点击打开版本矩阵",
            caps.supported_features.len(),
            caps.unsupported_paths.len()
        ));
        let info_btn = Button::new("ver-info")
            .ghost()
            .small()
            .icon(lucide(Lucide::Info, 16., colors.muted_foreground))
            .tooltip(tip)
            .on_click(move |_, _, cx| {
                if let Some(this) = info_weak.upgrade() {
                    this.update(cx, |t, cx| {
                        t.open_overlay(Overlay::Matrix);
                        t.matrix_sel = 0;
                        cx.notify();
                    });
                }
            });

        TitleBar::new()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rems(0.375))
                    .child(toggle(
                        "collapse-left",
                        Lucide::PanelLeft,
                        true,
                        "收起 / 展开左栏",
                    ))
                    .child(brand_mark(22.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(rems(0.375))
                            .child(
                                div()
                                    .font_semibold()
                                    .text_sm()
                                    .text_color(colors.foreground)
                                    .child(name),
                            )
                            .when(!dirty.is_empty(), |d| {
                                d.child(div().size(px(6.)).rounded_full().bg(warn_color()))
                            }),
                    )
                    .child(div().w(px(1.)).h(px(16.)).bg(colors.border).mx(px(2.))),
            )
            .child(palette_btn)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(rems(0.375))
                    .child(save_btn)
                    .child(
                        div()
                            .text_xs()
                            .text_color(colors.muted_foreground)
                            .child("目标版本"),
                    )
                    .child(
                        Select::new(&self.version_select)
                            .id("target-version")
                            .small()
                            .w(px(124.)),
                    )
                    .child(info_btn)
                    .child(div().w(px(1.)).h(px(18.)).bg(colors.border))
                    .child(toggle(
                        "collapse-right",
                        Lucide::PanelRight,
                        false,
                        "收起 / 展开右栏",
                    )),
            )
    }

    fn render_statusbar(&mut self, colors: &ThemeColor, cx: &mut Context<Self>) -> Div {
        let save_state = if self.project.dir.is_none() {
            "无工程"
        } else if self.project.dirty {
            "未保存"
        } else {
            "已保存"
        };
        let (validation, val_color) = match &self.validation {
            Some(v) if v.errors == 0 && v.warnings == 0 => ("通过".to_string(), ok_color()),
            Some(v) if v.errors > 0 => {
                (format!("{} 错 / {} 警", v.errors, v.warnings), err_color())
            }
            Some(v) => (format!("{} 错 / {} 警", v.errors, v.warnings), warn_color()),
            None => ("—".to_string(), colors.muted_foreground),
        };
        let target = if self.target == "latest" {
            "最新".to_string()
        } else {
            self.target.clone()
        };
        let v_weak = cx.entity().downgrade();
        let validation_cell = div()
            .id("sb-validation")
            .flex()
            .flex_row()
            .items_center()
            .gap(rems(0.25))
            .px(rems(0.375))
            .rounded_md()
            .cursor_pointer()
            .hover(|s| s.bg(colors.muted).text_color(colors.foreground))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                if let Some(this) = v_weak.upgrade() {
                    this.update(cx, |t, cx| {
                        t.inspector_tab = InspectorTab::Validate;
                        t.inspector_collapsed = false;
                        cx.notify();
                    });
                }
            })
            .child(div().size(px(6.)).rounded_full().bg(val_color))
            .child(format!("校验 {validation}"));
        let preview_ms = match self.preview_ms {
            Some(ms) => format!("预览 {ms}ms"),
            None => "预览 —".to_string(),
        };
        let panel_label = if self.stage_yaml {
            "面板 YAML".to_string()
        } else {
            format!("面板 {stage}", stage = self.stage_section)
        };
        let p_weak = cx.entity().downgrade();
        let panel_cell = div()
            .id("sb-panel")
            .px(rems(0.375))
            .rounded_md()
            .cursor_pointer()
            .hover(|s| s.bg(colors.muted).text_color(colors.foreground))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                if let Some(this) = p_weak.upgrade() {
                    this.update(cx, |t, cx| {
                        t.stage_yaml = false;
                        cx.notify();
                    });
                }
            })
            .child(panel_label);
        let sep = || div().w(px(1.)).h(px(12.)).bg(colors.border);
        div()
            .h(px(28.))
            .flex()
            .flex_row()
            .items_center()
            .px(rems(0.75))
            .gap(rems(0.5))
            .bg(colors.sidebar)
            .border_t_1()
            .border_color(colors.border)
            .text_xs()
            .text_color(colors.muted_foreground)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rems(0.375))
                    .child(div().size(px(6.)).rounded_full().bg(colors.primary))
                    .child(
                        div()
                            .text_color(colors.foreground)
                            .child(self.status.clone()),
                    ),
            )
            .child(div().flex_1())
            .child(save_state.to_string())
            .child(sep())
            .child(validation_cell)
            .child(sep())
            .child(preview_ms)
            .child(sep())
            .child(panel_cell)
            .child(sep())
            .child(format!("设备 {0}", device_label(self.stage_device)))
            .child(sep())
            .child(format!("目标 Xime {target}"))
            .child(sep())
            .child(format!("{} 模板", self.templates.len()))
    }
}
