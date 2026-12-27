# Xime Config Generator (ximecgen)

可视化编辑 Xime 输入法 `xime.yaml` / `xime.custom.yaml` 的跨平台工具，当前在重构为「纯 Rust 共享核心 + GPUI 桌面（三端）+ Web」。Android 已废弃（根目录 `app/` 已删除）；`web/` 保留为 fallback。规划与进度见 `docs/refactor-plan.md`、`docs/TODO.md`、`docs/config-coverage.md`。

## 常用命令

```bash
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check -p xime-config-core --target wasm32-unknown-unknown
cargo run -p ximecgen-cli -- --help   # 二进制名 xcg

cd web && pnpm install && pnpm test && pnpm run build   # 前端只用 pnpm
```

## 硬性规则

- **中文回复**；文档/注释以中文为主。
- **前端统一 pnpm，禁止 npm / npx**；只维护 `web/pnpm-lock.yaml`。
- **Android 已废弃**：`app/` 已删除（内置默认模板移至 `fixtures/xime/default_custom.yaml` 保留回归）；不要编写/修改 Android 代码、不做 Android 适配或 spike、不主动跑 Android 构建。
- 不自行 `git commit`（除非用户明确要求）；最小修改，一次只做一个功能点并端到端验证。
- 禁止 clean 构建、不要覆盖用户未提交改动或删除未知产物。
- 代码注释简洁；不执行布局包内容；`.xly` 解包必须白名单 + 防路径穿越。
- 新增逻辑复用共享 crate，不在桌面/Web/CLI 间复制粘贴；遵守 GPL-3.0-or-later 与 fixtures 来源许可。

## 架构约束

- 单向依赖：`xime-versions` ← `xime-config-core` ← `xime-keyboard-core` ← `xime-keyboard-render` ← `xime-keyboard-gpui` ← `apps/desktop`；CLI 只依赖共享核心。
- core / render 纯 Rust，不依赖 GPUI/Compose/JS；共享渲染器（`tiny-skia` + `cosmic-text`/`swash` + `image`）输出 RGBA 位图/PNG（SVG 不作预览/基线）。
- 预览必须可交互（命中图 + 状态机驱动按压/气泡/滑动/面板切换/输出区，overlay 分层更新），由可复用 GPUI 组件 `KeyboardPreview`（Interactive/Select/Static）承载。
- 配置语义对齐 Xime（见 `docs/config-coverage.md`）：`schemas` 并集追加、`keyboard.actions` + `{use}`、section `type`/自定义段、面板/T9/笔画/手写等；实现前先补 `docs/config-spec.md` / `docs/parity-matrix.md`。
- 支持目标 Xime 版本（最新/固定）、分版本基座、能力门控、Schema 代际；实时预览按 `docs/preview-pipeline.md`（后台计算、revision 单飞、分层哈希缓存、脏区更新）。
- 路线：桌面三端优先 → Web 优先评估统一 GPUI WASM（spike），否则 React 壳 + 共享渲染器位图。CLI 面向 AI：`--json`、stdin/stdout、`--dry-run`、稳定退出码与错误 path。

## 工作流程

- 开工：读 `docs/TODO.md` 和对应规格文档，检查 `git status`，选一个未完成任务。
- 完工：勾选 `docs/TODO.md` 子项；跑相关测试/fmt/clippy；有配置/版本/交互变化同步更新 `docs/`。
- 收尾：向用户简报完成内容、验证命令、阻塞项；不要 git commit。
