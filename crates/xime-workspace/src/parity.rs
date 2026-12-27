//! 桌面/GUI 领域操作 ↔ CLI 命令映射清单（共享核心计划 §2/§3.2/§4）。
//! `xcg tools parity` 输出本清单；`apps/cli/tests/parity_test.rs` 验证结构
//! （状态枚举、非排除条目必有命令）。手工维护：里程碑验收时更新 status。

use serde::Serialize;

/// 映射状态：`done` 已落地 / `planned` 规划 / `ui_only` 纯界面 /
/// `desktop_only` 桌面会话状态（不提供 CLI 命令）。
pub const DONE: &str = "done";
pub const PLANNED: &str = "planned";
pub const UI_ONLY: &str = "ui_only";
pub const DESKTOP_ONLY: &str = "desktop_only";

/// 单条映射。`cli` 为空串表示不提供 CLI（原因写在 `gui` 内）。
#[derive(Debug, Clone, Serialize)]
pub struct ParityEntry {
    /// GUI 领域操作。
    pub gui: &'static str,
    /// CLI 等价命令（含典型参数）；`ui_only` 时为空串。
    pub cli: &'static str,
    /// [`DONE`] / [`PLANNED`] / [`UI_ONLY`]。
    pub status: &'static str,
}

/// 桌面菜单快捷键（`apps/desktop/src/menu.rs` 绑定表同源；
/// `xcg tools shortcuts` 素材，`cli` 为空 = 桌面会话/纯界面操作）。
#[derive(Debug, Clone, Serialize)]
pub struct ShortcutEntry {
    /// macOS 加速键 id（`bind` 同形）。
    pub keys: &'static str,
    /// 人类可读（其他平台按 Cmd→Ctrl 习惯映射）。
    pub display: &'static str,
    /// GUI 动作。
    pub action: &'static str,
    /// 等价 CLI 命令（空 = 桌面会话状态/纯界面）。
    pub cli: &'static str,
}

/// 菜单快捷键清单（menu.rs `bind` 顺序）。
pub const SHORTCUTS: &[ShortcutEntry] = &[
    ShortcutEntry {
        keys: "cmd-n",
        display: "⌘N",
        action: "新建工程",
        cli: "xcg project init <dir>",
    },
    ShortcutEntry {
        keys: "cmd-o",
        display: "⌘O",
        action: "打开工程",
        cli: "",
    },
    ShortcutEntry {
        keys: "cmd-shift-t",
        display: "⇧⌘T",
        action: "模板库",
        cli: "xcg template list|show|use",
    },
    ShortcutEntry {
        keys: "cmd-i",
        display: "⌘I",
        action: "导入 .yaml/.xly",
        cli: "xcg import <file> [dir]",
    },
    ShortcutEntry {
        keys: "cmd-e",
        display: "⌘E",
        action: "导出 YAML",
        cli: "xcg export <dir> --format yaml",
    },
    ShortcutEntry {
        keys: "cmd-shift-e",
        display: "⇧⌘E",
        action: "导出 .xly",
        cli: "xcg export <dir> --format xly",
    },
    ShortcutEntry {
        keys: "cmd-z",
        display: "⌘Z",
        action: "撤销",
        cli: "",
    },
    ShortcutEntry {
        keys: "cmd-shift-z",
        display: "⇧⌘Z",
        action: "重做",
        cli: "",
    },
    ShortcutEntry {
        keys: "cmd-s",
        display: "⌘S",
        action: "保存",
        cli: "",
    },
    ShortcutEntry {
        keys: "cmd-shift-s",
        display: "⇧⌘S",
        action: "另存为",
        cli: "xcg project save-as <from> <to>",
    },
    ShortcutEntry {
        keys: "cmd-q",
        display: "⌘Q",
        action: "退出",
        cli: "",
    },
    ShortcutEntry {
        keys: "cmd-,",
        display: "⌘,",
        action: "设置",
        cli: "xcg settings get|set|reset",
    },
    ShortcutEntry {
        keys: "cmd-slash",
        display: "⌘/",
        action: "快捷键帮助",
        cli: "xcg tools shortcuts",
    },
    ShortcutEntry {
        keys: "cmd-p",
        display: "⌘P",
        action: "命令面板",
        cli: "xcg tools commands",
    },
    ShortcutEntry {
        keys: "cmd-shift-p",
        display: "⇧⌘P",
        action: "独立预览窗口",
        cli: "",
    },
    ShortcutEntry {
        keys: "cmd-1",
        display: "⌘1",
        action: "设备：手机竖屏",
        cli: "",
    },
    ShortcutEntry {
        keys: "cmd-2",
        display: "⌘2",
        action: "设备：手机横屏",
        cli: "",
    },
    ShortcutEntry {
        keys: "cmd-3",
        display: "⌘3",
        action: "设备：平板",
        cli: "",
    },
    ShortcutEntry {
        keys: "cmd-shift-d",
        display: "⇧⌘D",
        action: "舞台明暗循环",
        cli: "",
    },
    ShortcutEntry {
        keys: "cmd-shift-m",
        display: "⇧⌘M",
        action: "预览模式循环",
        cli: "",
    },
];

/// 映射清单（计划 §1.2 + §4.1–§4.8 顺序）。
pub const PARITY: &[ParityEntry] = &[
    // —— §1.2 纯界面状态 ——
    ParityEntry {
        gui: "窗口尺寸/位置、独立预览窗口、焦点与悬浮态（运行时窗口系统状态）",
        cli: "",
        status: UI_ONLY,
    },
    ParityEntry {
        gui: "左/右栏折叠、检查器页签、布局模式切换、YAML 视图、缩放（临时视图状态）",
        cli: "",
        status: UI_ONLY,
    },
    ParityEntry {
        gui: "弹层层级/Esc 关闭、悬停提示（纯交互呈现）",
        cli: "",
        status: UI_ONLY,
    },
    ParityEntry {
        gui: "命令面板模糊搜索交互（等价能力为命令自省）",
        cli: "xcg tools commands",
        status: DONE,
    },
    // —— §1.2 桌面会话状态（不提供 CLI） ——
    ParityEntry {
        gui: "打开工程（记录最近工程）",
        cli: "",
        status: DESKTOP_ONLY,
    },
    ParityEntry {
        gui: "自动保存 / 600ms 防抖调度（CLI 命令成功即原子落盘）",
        cli: "",
        status: DESKTOP_ONLY,
    },
    ParityEntry {
        gui: "撤销/重做（桌面内存栈 + 快照历史）",
        cli: "",
        status: DESKTOP_ONLY,
    },
    ParityEntry {
        gui: "崩溃恢复缓冲（recovery.json 恢复/丢弃）",
        cli: "",
        status: DESKTOP_ONLY,
    },
    ParityEntry {
        gui: "最近工程列表（recent.json 管理）",
        cli: "",
        status: DESKTOP_ONLY,
    },
    // —— §4.1 工程文件操作 ——
    ParityEntry {
        gui: "工程初始化 / 从模板新建",
        cli: "xcg project init <dir> --target <v> / xcg template use <id> <dir>",
        status: DONE,
    },
    ParityEntry {
        gui: "保存（规范化写回）",
        cli: "xcg project save <dir>",
        status: DONE,
    },
    ParityEntry {
        gui: "格式化（YAML 规范化）",
        cli: "xcg project format <dir>",
        status: DONE,
    },
    ParityEntry {
        gui: "另存为",
        cli: "xcg project save-as <from> <to>",
        status: DONE,
    },
    ParityEntry {
        gui: "重命名（工程目录 + 元数据）",
        cli: "xcg project rename <dir> <name>",
        status: DONE,
    },
    ParityEntry {
        gui: "复制工程",
        cli: "xcg project duplicate <from> <to>",
        status: DONE,
    },
    ParityEntry {
        gui: "删除工程（--yes）",
        cli: "xcg project delete <dir> --yes",
        status: DONE,
    },
    ParityEntry {
        gui: "目标版本切换",
        cli: "xcg project set-version <dir> --target <v>",
        status: DONE,
    },
    ParityEntry {
        gui: "恢复模板基座",
        cli: "xcg project reset-template <dir> --yes",
        status: DONE,
    },
    // —— §4.2 领域操作（统一走 YAML key/value） ——
    ParityEntry {
        gui: "General 表单（版本/描述/作者/语言/标签/作者键）",
        cli: "xcg yaml set <dir> <key> <yaml-value>",
        status: DONE,
    },
    ParityEntry {
        gui: "ColorScheme（键色/文字/长按/边框/圆角/阴影/背景）",
        cli: "xcg yaml set/apply <dir> keyboard.<id>.style[...]",
        status: DONE,
    },
    ParityEntry {
        gui: "Appearance（背景图/缩放/模糊/按键背景九宫格）",
        cli: "xcg yaml set/apply <dir> keyboard.<id>.appearance[...] + resource add",
        status: DONE,
    },
    ParityEntry {
        gui: "Layout 表单（rows/spacing/size/padding/preview/row_align/section type/side_symbols）",
        cli: "xcg yaml apply <dir> <ops>",
        status: DONE,
    },
    ParityEntry {
        gui: "Gestures（启用/方向/键数/间隔/宽度）",
        cli: "xcg yaml set/apply <dir> gestures[...]",
        status: DONE,
    },
    ParityEntry {
        gui: "Actions 预设（插入候选/切 section/Shift/删除键）",
        cli: "xcg yaml apply <dir> <ops>",
        status: DONE,
    },
    ParityEntry {
        gui: "Validate 校验",
        cli: "xcg yaml validate <dir>",
        status: DONE,
    },
    ParityEntry {
        gui: "Compatibility 报告",
        cli: "xcg yaml compat <dir> [--prune]",
        status: DONE,
    },
    ParityEntry {
        gui: "Replace（整文件替换 + 资源重收集）",
        cli: "xcg yaml replace <dir> <file>",
        status: DONE,
    },
    ParityEntry {
        gui: "Format（规范化）",
        cli: "xcg yaml format <dir>",
        status: DONE,
    },
    ParityEntry {
        gui: "Describe/Schema/Actions（--key 回显同语法）",
        cli: "xcg yaml describe|schema|actions <dir> [--key <path>]",
        status: DONE,
    },
    ParityEntry {
        gui: "表单写回（桌面 formui 与 CLI 共享字段提交语义）",
        cli: "xcg yaml set/apply <dir>（同一共享实现）",
        status: DONE,
    },
    // —— §4.3 模板与资源 ——
    ParityEntry {
        gui: "模板列表（--query）",
        cli: "xcg template list [--query <q>]",
        status: DONE,
    },
    ParityEntry {
        gui: "模板索引同步（本地缓存）",
        cli: "xcg template sync [--offline|--refresh]",
        status: DONE,
    },
    ParityEntry {
        gui: "模板 save-as / reset-template",
        cli: "xcg template save-as <id> <dir> / xcg project reset-template <dir>",
        status: DONE,
    },
    ParityEntry {
        gui: "资源 list/add/remove",
        cli: "xcg resource list|add|remove <dir>",
        status: DONE,
    },
    ParityEntry {
        gui: "资源 replace / add --overwrite",
        cli: "xcg resource replace <dir> <target> <source>",
        status: DONE,
    },
    ParityEntry {
        gui: "Import（YAML/.xly 安全导入）",
        cli: "xcg import <file> [dir] [--target <v>]",
        status: DONE,
    },
    ParityEntry {
        gui: "Export（yaml 规范化 / .xly）",
        cli: "xcg export <dir> --format yaml|xly",
        status: DONE,
    },
    ParityEntry {
        gui: "导出清理（--prune）/ 版本同步（--apply-app-version）",
        cli: "xcg export <dir> --prune --apply-app-version",
        status: DONE,
    },
    ParityEntry {
        gui: "Bundle（多工程 .xly 打包）",
        cli: "xcg bundle <dir> --out <out>",
        status: DONE,
    },
    // —— §4.4 预览 ——
    ParityEntry {
        gui: "Preview 渲染（场景/位图/命中图）",
        cli: "xcg preview scene|render|hitmap <dir> [opts]",
        status: DONE,
    },
    ParityEntry {
        gui: "预览默认设备读 settings.default_device",
        cli: "xcg preview render <dir>（缺省读 settings）",
        status: DONE,
    },
    ParityEntry {
        gui: "预览交互状态机（--events 脚本）",
        cli: "xcg preview interact <dir> --events <json|->",
        status: DONE,
    },
    // —— §4.5 版本与能力 ——
    ParityEntry {
        gui: "版本 list/show/features/matrix",
        cli: "xcg version list|show|features|matrix",
        status: DONE,
    },
    ParityEntry {
        gui: "版本比较",
        cli: "xcg version compare <a> <b>",
        status: DONE,
    },
    ParityEntry {
        gui: "Matrix 查询（--category/--query）",
        cli: "xcg version matrix [--category <c>] [--query <q>]",
        status: DONE,
    },
    // —— §4.6 设置与用户状态 ——
    ParityEntry {
        gui: "设置 get/set/reset",
        cli: "xcg settings get|set <k> <v>|reset [k...]",
        status: DONE,
    },
    // —— §4.7 设备 ——
    ParityEntry {
        gui: "设备扫描",
        cli: "xcg device scan [--host <ip>] [--timeout <ms>]",
        status: DONE,
    },
    ParityEntry {
        gui: "设备推送（安全范围校验 + 回读）",
        cli: "xcg device push <dir|file> --address <addr> [--format xly|yaml]",
        status: DONE,
    },
    ParityEntry {
        gui: "二维码配对（拖入无线导入二维码截图 → 解码地址 + 指纹预检）",
        cli: "xcg device pair <image> / device push --qr <image>",
        status: DONE,
    },
    // —— §4.8 自省 ——
    ParityEntry {
        gui: "Parity 清单",
        cli: "xcg tools parity",
        status: DONE,
    },
    ParityEntry {
        gui: "tools info/shortcuts",
        cli: "xcg tools info / xcg tools shortcuts",
        status: DONE,
    },
    ParityEntry {
        gui: "help/commands/schema-version/completions",
        cli: "xcg tools help|commands|schema-version|completions <shell>",
        status: DONE,
    },
];

/// 统计（按状态计数）。
pub fn counts() -> [(&'static str, usize); 4] {
    [
        (DONE, PARITY.iter().filter(|e| e.status == DONE).count()),
        (
            PLANNED,
            PARITY.iter().filter(|e| e.status == PLANNED).count(),
        ),
        (
            UI_ONLY,
            PARITY.iter().filter(|e| e.status == UI_ONLY).count(),
        ),
        (
            DESKTOP_ONLY,
            PARITY.iter().filter(|e| e.status == DESKTOP_ONLY).count(),
        ),
    ]
}
