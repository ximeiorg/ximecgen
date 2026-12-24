//! 可复用 GPUI 组件 `KeyboardPreview`（计划 §3.9）。
//!
//! 薄适配层：向上暴露声明式 props/events，向下驱动 `xime-keyboard-core`（状态机）
//! 与 `xime-keyboard-render`（纹理）。零键盘绘制逻辑在本 crate 内重复实现。
//!
//! ## 组件状态（阶段 4 实现）
//!
//! - **props**：文档状态 + revision、目标版本/能力集、设备档与尺寸、明暗/方案、
//!   section/面板、模式（`Interactive` / `Select` / `Static`）、选中键、输出区开关、
//!   缩放策略、资源解析器（字体/背景图）。
//! - **events**：`key_selected(key_id, config_pointer)`、`action_previewed(cmd)`、
//!   `commit_text(text)`、`panel_changed(section)`、`gesture_*`。
//! - **内部**：交互状态机实例、动画时钟、长按计时、后台渲染任务（revision 单飞）、
//!   纹理缓存/LRU、脏区/overlay 合成、指针捕获、语义/无障碍映射。
//!
//! 依赖 `gpui-kit = "1.1.0"` 于阶段 4 接入；当前为占位 crate，保证 workspace
//! 结构与依赖方向（`core ← render ← gpui ← apps/desktop`）先立起来。
