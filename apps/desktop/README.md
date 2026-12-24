# apps/desktop（占位，阶段 4 实现）

GPUI Kit 1.1.0 桌面应用（macOS / Windows / Linux；若阶段 0.5 spike 通过则同源 Web/Android 入口）。

- 三栏工作台：模板库 / 我的工程 / 资源 + 预览舞台（`xime-keyboard-gpui::KeyboardPreview`）+ 检查器（常规 / 配色 / 外观 / 布局手势 / 版本校验 / 原始 YAML）。
- 顶栏：项目、导入导出、目标 Xime 版本选择器、命令面板、设置。
- 工程模型：`xime.custom.yaml` + 资源目录 + `project.json`。
- 平台能力统一走 `PlatformServices` 接口（文件/存储/剪贴板/通知/字体/下载），为统一 GPUI Web 预留。

设计详见 `docs/refactor-plan.md` §3.4 / §3.10，任务见 `docs/TODO.md` 阶段 4。

> 有意暂不加入 workspace members（gpui-kit 依赖较重）；阶段 4 搭建时再挂入。