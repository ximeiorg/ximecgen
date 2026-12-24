//! 原生菜单栏（macOS 风格）：工程动作从顶栏搬进 文件/视图 菜单，titlebar 只留
//! 文档标题 + 版本选择。分发链路：菜单点击 → `App::dispatch_action` → 焦点节点
//! 冒泡 → `AppContext::on_action` 全局监听（`Workspace::register_menu_actions`
//! 经 weak 实体接住）；快捷键等位由 keymap 提供（根实体上下文名 = "Workspace"）。

use gpui_kit::{Action, App, KeyBinding, Menu, MenuItem};

// 单元动作（derive 生成 `Action`；`Result` 为 gpui 再导出的 anyhow::Result）
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct FileNewProject;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct FileOpenProject;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct FileTemplates;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct FileImport;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct FileExportYaml;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct FileExportXly;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct EditUndo;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct EditRedo;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct FileSave;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct FileSaveAs;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct AppAbout;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct Settings;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct AppQuit;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct ViewStatic;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct ViewSelect;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct ViewInteractive;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct ViewPalette;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct ViewMatrix;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct ViewPreviewWindow;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct HelpShortcuts;
/// 命令面板内导航（仅面板打开时生效）
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct PaletteEnter;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct PaletteUp;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct PaletteDown;
#[derive(Clone, Copy, Debug, PartialEq, Action)]
pub struct PaletteEscape;

/// 注册菜单栏 + 快捷键（静态菜单；checked/disabled 动态刷新留给 4.3）。
pub fn install(cx: &mut App) {
    fn bind<'a>(cx: &'a mut App, ks: &'static str, action: impl Action + 'a) {
        cx.bind_keys([KeyBinding::new(ks, action, Some("Workspace"))]);
    }
    bind(cx, "cmd-n", FileNewProject);
    bind(cx, "cmd-o", FileOpenProject);
    bind(cx, "cmd-shift-t", FileTemplates);
    bind(cx, "cmd-i", FileImport);
    bind(cx, "cmd-e", FileExportYaml);
    bind(cx, "cmd-shift-e", FileExportXly);
    bind(cx, "cmd-z", EditUndo);
    bind(cx, "cmd-shift-z", EditRedo);
    bind(cx, "cmd-s", FileSave);
    bind(cx, "cmd-shift-s", FileSaveAs);
    bind(cx, "cmd-q", AppQuit);
    bind(cx, "cmd-,", Settings);
    bind(cx, "cmd-slash", HelpShortcuts);
    bind(cx, "cmd-p", ViewPalette);
    bind(cx, "cmd-shift-p", ViewPreviewWindow);
    bind(cx, "enter", PaletteEnter);
    bind(cx, "up", PaletteUp);
    bind(cx, "down", PaletteDown);
    bind(cx, "escape", PaletteEscape);

    cx.set_menus([
        Menu::new("Xime Config Generator").items([
            MenuItem::action("关于 Xime Config Generator", AppAbout),
            MenuItem::separator(),
            MenuItem::action("设置…", Settings),
            MenuItem::separator(),
            MenuItem::action("退出", AppQuit),
        ]),
        Menu::new("文件").items([
            MenuItem::action("模板库…", FileTemplates),
            MenuItem::separator(),
            MenuItem::action("新建工程", FileNewProject),
            MenuItem::action("打开工程…", FileOpenProject),
            MenuItem::action("导入…", FileImport),
            MenuItem::separator(),
            MenuItem::action("保存", FileSave),
            MenuItem::action("另存为…", FileSaveAs),
            MenuItem::separator(),
            MenuItem::action("导出 YAML…", FileExportYaml),
            MenuItem::action("导出 .xly…", FileExportXly),
        ]),
        Menu::new("帮助").items([
            MenuItem::action("键盘快捷键", HelpShortcuts),
            MenuItem::separator(),
            MenuItem::action("关于 Xime Config Generator", AppAbout),
        ]),
        Menu::new("编辑").items([
            MenuItem::action("撤销", EditUndo),
            MenuItem::action("重做", EditRedo),
        ]),
        Menu::new("视图").items([
            MenuItem::action("命令面板…", ViewPalette),
            MenuItem::action("版本矩阵…", ViewMatrix),
            MenuItem::action("独立预览窗口", ViewPreviewWindow),
            MenuItem::separator(),
            MenuItem::action("静态预览", ViewStatic),
            MenuItem::action("选择模式", ViewSelect),
            MenuItem::action("模拟模式", ViewInteractive),
        ]),
    ]);
}
