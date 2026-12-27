//! 命令面板：命令注册表 + 过滤 + 执行分发。

use super::*;

/// 命令面板命令。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PaletteCmd {
    NewProject,
    OpenProject,
    Save,
    SaveAs,
    TemplateSaveAs,
    TemplateReset,
    Import,
    ExportYaml,
    ExportXly,
    Templates,
    Undo,
    Redo,
    ToggleLeft,
    ToggleInspector,
    StageYaml,
    LeftFiles,
    LeftResources,
    InspGeneral,
    InspTheme,
    InspAppearance,
    InspLayout,
    InspValidate,
    InspYaml,
    Settings,
    Matrix,
    Shortcuts,
    About,
    PreviewWindow,
    ResetView,
    DevicePortrait,
    DeviceLandscape,
    DeviceTablet,
    DarkSystem,
    DarkLight,
    DarkDark,
    OutputToggle,
}

/// 命令面板注册表（分组, 标签）。
pub(super) fn palette_commands() -> Vec<(&'static str, &'static str, PaletteCmd)> {
    vec![
        ("文件", "新建工程", PaletteCmd::NewProject),
        ("文件", "打开工程…", PaletteCmd::OpenProject),
        ("文件", "保存", PaletteCmd::Save),
        ("文件", "另存为…", PaletteCmd::SaveAs),
        ("文件", "另存为本地模板…", PaletteCmd::TemplateSaveAs),
        ("文件", "重置为模板", PaletteCmd::TemplateReset),
        ("文件", "导入…", PaletteCmd::Import),
        ("文件", "导出 YAML…", PaletteCmd::ExportYaml),
        ("文件", "导出 .xly…", PaletteCmd::ExportXly),
        ("文件", "模板库…", PaletteCmd::Templates),
        ("编辑", "撤销", PaletteCmd::Undo),
        ("编辑", "重做", PaletteCmd::Redo),
        ("视图", "折叠左栏", PaletteCmd::ToggleLeft),
        ("视图", "折叠右栏", PaletteCmd::ToggleInspector),
        ("视图", "YAML 视图", PaletteCmd::StageYaml),
        ("视图", "设置…", PaletteCmd::Settings),
        ("视图", "版本矩阵…", PaletteCmd::Matrix),
        ("视图", "独立预览窗口", PaletteCmd::PreviewWindow),
        ("视图", "重置视图缩放", PaletteCmd::ResetView),
        ("视图", "设备：手机竖屏", PaletteCmd::DevicePortrait),
        ("视图", "设备：手机横屏", PaletteCmd::DeviceLandscape),
        ("视图", "设备：平板", PaletteCmd::DeviceTablet),
        ("外观", "外观：跟随系统", PaletteCmd::DarkSystem),
        ("外观", "外观：浅色", PaletteCmd::DarkLight),
        ("外观", "外观：深色", PaletteCmd::DarkDark),
        ("视图", "输出区开关", PaletteCmd::OutputToggle),
        ("帮助", "键盘快捷键", PaletteCmd::Shortcuts),
        ("帮助", "关于", PaletteCmd::About),
        ("面板", "文件（左栏）", PaletteCmd::LeftFiles),
        ("面板", "资源（左栏）", PaletteCmd::LeftResources),
        ("检查器", "常规", PaletteCmd::InspGeneral),
        ("检查器", "主题配色", PaletteCmd::InspTheme),
        ("检查器", "键盘外观", PaletteCmd::InspAppearance),
        ("检查器", "布局与手势", PaletteCmd::InspLayout),
        ("检查器", "版本校验", PaletteCmd::InspValidate),
        ("检查器", "原始 YAML（中栏）", PaletteCmd::InspYaml),
    ]
}

/// 打开命令面板（清空输入 + 聚焦在 render 消费——on_action 无 Window）。
impl Workspace {
    pub(super) fn open_palette(&mut self, cx: &mut Context<Self>) {
        self.open_overlay(Overlay::Palette);
        self.palette_selected = 0;
        self.palette_focus_pending = true;
        cx.notify();
    }

    /// 面板过滤列表（query 匹配分组/标签）。
    pub(super) fn palette_matches(
        &self,
        cx: &mut Context<Self>,
    ) -> Vec<(&'static str, &'static str, PaletteCmd)> {
        let q = self.palette_input.read(cx).value().to_lowercase();
        palette_commands()
            .into_iter()
            .filter(|(sec, label, _)| {
                q.is_empty() || sec.to_lowercase().contains(&q) || label.to_lowercase().contains(&q)
            })
            .collect()
    }

    /// 执行命令并关面板。
    pub(super) fn palette_exec(&mut self, cmd: PaletteCmd, cx: &mut Context<Self>) {
        self.close_overlay(OverlayKind::Palette);
        match cmd {
            PaletteCmd::NewProject => self.new_project(cx),
            PaletteCmd::OpenProject => self.open_project(cx),
            PaletteCmd::Save => self.save(cx),
            PaletteCmd::SaveAs => self.save_as_dialog(cx),
            PaletteCmd::TemplateSaveAs => self.template_saveas_dialog(cx),
            PaletteCmd::TemplateReset => self.template_reset_request(cx),
            PaletteCmd::Import => self.import_dialog(cx),
            PaletteCmd::ExportYaml => {
                self.export_xly = false;
                self.open_overlay(Overlay::Export);
            }
            PaletteCmd::ExportXly => {
                self.export_xly = true;
                self.open_overlay(Overlay::Export);
            }
            PaletteCmd::Templates => self.router.set_page(Page::Start),
            PaletteCmd::Undo => self.undo(cx),
            PaletteCmd::Redo => self.redo(cx),
            PaletteCmd::ToggleLeft => self.left_collapsed = !self.left_collapsed,
            PaletteCmd::ToggleInspector => self.inspector_collapsed = !self.inspector_collapsed,
            PaletteCmd::StageYaml => self.stage_yaml = !self.stage_yaml,
            PaletteCmd::LeftFiles => self.left_tab = LeftTab::Projects,
            PaletteCmd::LeftResources => self.left_tab = LeftTab::Resources,
            PaletteCmd::InspGeneral => self.inspector_tab = InspectorTab::General,
            PaletteCmd::InspTheme => self.inspector_tab = InspectorTab::Theme,
            PaletteCmd::InspAppearance => self.inspector_tab = InspectorTab::Appearance,
            PaletteCmd::InspLayout => self.inspector_tab = InspectorTab::Layout,
            PaletteCmd::InspValidate => self.inspector_tab = InspectorTab::Validate,
            PaletteCmd::InspYaml => self.stage_yaml = true,
            PaletteCmd::Settings => {
                self.font_sync_pending = true;
                self.open_overlay(Overlay::Settings);
            }
            PaletteCmd::Matrix => {
                self.open_overlay(Overlay::Matrix);
                self.matrix_sel = 0;
            }
            PaletteCmd::Shortcuts => self.open_overlay(Overlay::Shortcuts),
            PaletteCmd::About => self.open_overlay(Overlay::About),
            PaletteCmd::PreviewWindow => self.open_preview_window(cx),
            PaletteCmd::ResetView => {
                let pv = self.preview.clone();
                pv.update(cx, |p, cx| p.reset_view(cx));
                self.status = "视图已重置".into();
            }
            PaletteCmd::DevicePortrait => self.apply_tool_pick(ToolPick::Device(0), cx),
            PaletteCmd::DeviceLandscape => self.apply_tool_pick(ToolPick::Device(1), cx),
            PaletteCmd::DeviceTablet => self.apply_tool_pick(ToolPick::Device(2), cx),
            // 明暗 = 应用主题（设置·外观）；舞台预览明暗在检查器「预览」页签
            PaletteCmd::DarkSystem => {
                self.settings.appearance = "system".into();
                self.change_settings(cx);
                self.status = "外观：跟随系统".into();
            }
            PaletteCmd::DarkLight => {
                self.settings.appearance = "light".into();
                self.change_settings(cx);
                self.status = "外观：浅色".into();
            }
            PaletteCmd::DarkDark => {
                self.settings.appearance = "dark".into();
                self.change_settings(cx);
                self.status = "外观：深色".into();
            }
            PaletteCmd::OutputToggle => self.apply_tool_pick(ToolPick::OutputToggle, cx),
        }
        cx.notify();
    }
}
