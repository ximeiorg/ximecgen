//! 页面路由：底页（启动屏/工作台）+ 模态覆盖层栈。
//!
//! 覆盖层用**栈**而不是并列布尔：后开置顶、Esc 弹栈顶、渲染按栈序叠放
//! （打开顺序即 z 序）；确认卡/恢复卡需显式选择，Esc 不关。
//! 载荷类数据仍在 `pending` / `recovery`，路由栈只管「开着哪些页」。

use super::*;

/// 底页（互斥；任何时候都有且只有一个）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Start,
    Workbench,
}

/// 覆盖层类别（无载荷身份；`open`/`close`/`overlay_open` 用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKind {
    Confirm,
    TemplateDetail,
    TemplateSaveAs,
    ImportResult,
    Palette,
    Settings,
    Export,
    Matrix,
    Recovery,
    About,
    Shortcuts,
    DevicePush,
}

/// 模态覆盖层（带载荷）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Overlay {
    /// 未保存确认卡（数据在 `pending`）。
    Confirm,
    /// 模板详情（templates 下标）。
    TemplateDetail(usize),
    /// 另存为本地模板（输入 id/标题/描述）。
    TemplateSaveAs,
    /// 导入结果详情（数据在 `import_report`）。
    ImportResult,
    /// 命令面板（⌘P）。
    Palette,
    /// 设置对话框（⌘,）。
    Settings,
    /// 导出对话框。
    Export,
    /// 版本矩阵查看器。
    Matrix,
    /// 恢复缓冲区卡片（数据在 `recovery`）。
    Recovery,
    /// 关于。
    About,
    /// 快捷键帮助。
    Shortcuts,
    /// 导出到手机（Xime 无线导入推送）。
    DevicePush,
}

impl Overlay {
    pub fn kind(&self) -> OverlayKind {
        match self {
            Overlay::Confirm => OverlayKind::Confirm,
            Overlay::TemplateDetail(_) => OverlayKind::TemplateDetail,
            Overlay::TemplateSaveAs => OverlayKind::TemplateSaveAs,
            Overlay::ImportResult => OverlayKind::ImportResult,
            Overlay::Palette => OverlayKind::Palette,
            Overlay::Settings => OverlayKind::Settings,
            Overlay::Export => OverlayKind::Export,
            Overlay::Matrix => OverlayKind::Matrix,
            Overlay::Recovery => OverlayKind::Recovery,
            Overlay::About => OverlayKind::About,
            Overlay::Shortcuts => OverlayKind::Shortcuts,
            Overlay::DevicePush => OverlayKind::DevicePush,
        }
    }

    /// Esc 可随手关闭（需要显式选择的确认/恢复卡不可）。
    pub fn dismissible(&self) -> bool {
        !matches!(self, Overlay::Confirm | Overlay::Recovery)
    }
}

/// 路由状态：底页 + 覆盖层栈（栈顶 = 最上层）。
#[derive(Debug, Default)]
pub struct Router {
    page: Page,
    stack: Vec<Overlay>,
}

impl Router {
    pub fn page(&self) -> Page {
        self.page
    }

    pub fn set_page(&mut self, page: Page) {
        self.page = page;
    }

    pub fn stack(&self) -> &[Overlay] {
        &self.stack
    }

    pub fn contains(&self, kind: OverlayKind) -> bool {
        self.stack.iter().any(|o| o.kind() == kind)
    }

    /// 打开覆盖层：同类已在栈中 → 先移除再压栈顶（重开置顶，不重复）。
    pub fn open(&mut self, ov: Overlay) {
        let kind = ov.kind();
        self.stack.retain(|o| o.kind() != kind);
        self.stack.push(ov);
    }

    /// 关闭指定类别（无论栈中位置）。
    pub fn close(&mut self, kind: OverlayKind) {
        self.stack.retain(|o| o.kind() != kind);
    }

    /// Esc：弹栈顶可随手关闭的覆盖层；顶是确认/恢复卡则不动。
    pub fn escape(&mut self) -> bool {
        match self.stack.last() {
            Some(o) if o.dismissible() => {
                self.stack.pop();
                true
            }
            _ => false,
        }
    }

    /// 模板详情下标（栈中查找）。
    pub fn template_detail(&self) -> Option<usize> {
        self.stack.iter().rev().find_map(|o| match o {
            Overlay::TemplateDetail(i) => Some(*i),
            _ => None,
        })
    }
}

impl Workspace {
    /// 打开覆盖层（置顶；同种不重复）。
    pub(super) fn open_overlay(&mut self, ov: Overlay) {
        self.router.open(ov);
    }

    /// 关闭覆盖层类别。
    pub(super) fn close_overlay(&mut self, kind: OverlayKind) {
        self.router.close(kind);
    }

    /// 覆盖层是否开着。
    pub(super) fn overlay_open(&self, kind: OverlayKind) -> bool {
        self.router.contains(kind)
    }

    /// 未保存确认：挂起动作 + 开确认卡。
    pub(super) fn ask_confirm(&mut self, action: PendingAction) {
        self.pending = Some(action);
        self.router.open(Overlay::Confirm);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stack_orders_and_escape_pops_dismissible() {
        let mut r = Router::default();
        assert_eq!(r.page(), Page::Start);
        r.open(Overlay::Settings);
        r.open(Overlay::Matrix);
        assert_eq!(r.stack(), &[Overlay::Settings, Overlay::Matrix]);
        // 重开置顶不重复
        r.open(Overlay::Settings);
        assert_eq!(r.stack(), &[Overlay::Matrix, Overlay::Settings]);
        // Esc 弹栈顶
        assert!(r.escape());
        assert_eq!(r.stack(), &[Overlay::Matrix]);
        assert!(r.escape());
        assert!(r.stack().is_empty());
        assert!(!r.escape());
    }

    #[test]
    fn confirm_blocks_escape_until_closed() {
        let mut r = Router::default();
        r.open(Overlay::Palette);
        r.open(Overlay::Confirm);
        assert!(!r.escape(), "确认卡不可 Esc 关闭");
        assert_eq!(r.stack().len(), 2);
        r.close(OverlayKind::Confirm);
        assert!(r.escape());
        assert!(r.stack().is_empty());
    }

    #[test]
    fn template_detail_payload() {
        let mut r = Router::default();
        r.open(Overlay::TemplateDetail(3));
        assert_eq!(r.template_detail(), Some(3));
        r.open(Overlay::TemplateDetail(5));
        assert_eq!(r.template_detail(), Some(5));
        assert_eq!(r.stack().len(), 1);
        r.close(OverlayKind::TemplateDetail);
        assert_eq!(r.template_detail(), None);
    }
}
