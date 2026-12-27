# xcg GUI 全能力对齐开发计划

> 目标：**GUI 能做的每一个领域操作，`xcg` 都能通过命令行完成**，且桌面与 CLI 共用同一套语义实现，不维护第二套逻辑。
> 基线：`docs/cli-spec.md`（阶段 1/2/3 已落地）、`docs/refactor-plan.md` §3.11、`docs/TODO.md` 阶段 4/7。
> 状态：计划草案（2026-12-27，按评审意见收敛：配置类操作直接走 YAML key/value，不再逐个包装子命令）。
> 实施时每阶段验收后更新本文件与 `docs/TODO.md`。

## 1. 目标与原则

### 1.1 目标

1. **操作全覆盖**：桌面 GUI 的每个领域操作都有 `xcg` 等价入口。
2. **配置编辑统一走 YAML key/value**：配色/外观/布局/手势/预设等**配置修改不单独造命令**，直接用
   `xcg doc get/set/remove/apply/replace` 传 YAML 键路径与值；只有**非配置状态或带副作用**的操作
   （保存/另存/删除、历史、设置、恢复缓冲、模板缓存、预览交互、设备推送、导出清理等）才提供专用命令。
3. **语义单一来源**：桌面与 CLI 调用共享 crate 的同一组函数；表单写回、校验、模板/资源、预览状态机、
   设备推送逻辑全部下沉共享，CLI 只做参数解析与输出。
4. **机器可读**：所有新命令支持 `--json`、统一信封 `ximecgen.cli/1`、稳定退出码、`-` stdin/stdout、
   `--dry-run`、破坏性操作 `--yes`、`--atomic`。
5. **可验证**：同一工程、同一操作序列，GUI 与 CLI 的规范化 YAML、校验/资源报告、场景/PNG、`.xly` 导出结果一致。

### 1.2 明确不纳入 CLI 的纯界面状态

只影响窗口呈现、不改变工程/用户数据的操作不提供 CLI 命令（在 `tools parity --json` 中列出）：

| GUI 行为 | 不纳入原因 |
| --- | --- |
| 窗口尺寸/位置、独立预览窗口、焦点/悬浮态 | 运行时窗口系统状态 |
| 左栏/右栏折叠、检查器页签切换、布局模式切换、YAML 视图切换、缩放 | 临时视图状态，不落盘 |
| 弹层层级/Esc 关闭、悬停提示 | 纯交互呈现 |
| 命令面板的模糊搜索交互 | 等价能力为 `xcg tools commands` + `doc schema/describe` |

> 有领域语义的设置项（外观、字号、等宽字号、UI 字体、默认设备、模板源）必须 CLI 化，见 §4.6。

## 2. 现状盘点（2026-12-27）

### 2.1 xcg 已有能力

| 命令族 | 已有子命令 | 对应 GUI 能力 |
| --- | --- | --- |
| `project` | `init` `import` `info` `set-version` `format` `save` `reset-template` | 新建/导入/版本/保存/格式化/重置模板 |
| `doc` | `get` `set` `remove` `apply` `resolve` `validate` `compat` `diff` `describe` `schema` `actions` | 表单/YAML 编辑、校验、兼容清理 |
| `version` | `list` `show` `features` `matrix` | 版本矩阵浏览 |
| `preview` | `scene` `render` `hitmap`（设备/明暗/section/scale/交互单步/backdrop/candidates/scheme/shift/ascii/安全区/字体） | 静态预览与单步状态渲染 |
| `template` | `list` `show` `use` `save-as` `sync` | 模板库/详情/套用/本地模板/远端同步 |
| `resource` | `list` `add` `remove` | 资源清单/添加/删除/引用校验 |
| `export` / `import` / `bundle` | YAML 规范化、`.xly`、安全导入、多工程捆绑 | 导出/导入 |
| `snapshot` | `layouts` `xime` | fixtures 维护（开发向） |
| `tools` | `help` `commands` `schema-version` `completions` | 自描述/补全 |

### 2.2 缺口（本计划要补）

1. **工程生命周期与会话状态**：`save-as`、`rename`、`duplicate`、`delete`、`open`（记录最近工程）、
   最近工程 `recent`、恢复缓冲 `recovery`、撤销/重做 `history`、自动保存语义。
2. **应用设置**：`settings.json` 的读取/修改/重置（外观、字号、等宽字号、UI 字体、默认设备、模板源）及模板索引缓存。
3. **key/value 编辑体验与共享语义**：现有 `doc set` 只收 JSON Pointer 且值类型靠猜；GUI 表单背后的规范化/不变量
   （颜色 hex、数字/布尔、平台多选、空值剪枝、`dynamic` 方案只读、配色唯一 id 等）没有共享封装。
   计划补 YAML 键路径 `--key` 与共享「字段提交」函数，桌面表单写回改调同一函数。
4. **原始 YAML 整篇替换与格式化**：`doc replace`、`doc format`。
5. **交互式预览**：GUI 可连续点按/长按/滑动/切面板/切路由/选候选/清空/撤回/循环方案；CLI 只有单步
   `--interaction`，缺多步事件脚本 `preview interact`。
6. **版本对比/搜索**：GUI 版本矩阵支持两版本对比与特性搜索；CLI 只有全量矩阵。
7. **导出对话框语义**：导出前按目标版本清理不支持字段、应用 `app_version` 建议；CLI 需
   `export --prune --apply-app-version`。
8. **模板远端缓存**：桌面已用本地索引缓存，CLI 每次重新拉取，需统一缓存文件与离线模式。
9. **资源替换语义**：GUI 支持替换，CLI 需明确 `--overwrite`/`resource replace`。
10. **设备推送**：`device scan` / `device push`（阶段 7，TODO 7.2 未完成），与桌面同用 `xime-device-link`，默认载荷 `.xly`。
11. **parity 清单**：缺 GUI 操作 ↔ CLI 命令映射表/门禁，GUI 新增操作容易漏 CLI。

## 3. 总体设计

### 3.1 配置编辑：通用 `doc` 命令为主，不逐项造命令

配置数据（`xime.custom.yaml` 的一切字段）只通过 `doc` 命令编辑：

- `xcg doc get <target> --key <yaml-path>`：读单个键（`--pointer` JSON Pointer 兼容保留）。
- `xcg doc set <target> --key <yaml-path> --value <yaml> [--type yaml|json|auto] [--dry-run] [--atomic]`：
  直接传 YAML 键与值；值按 YAML 解析（`true`/数字/`0x...`/列表/映射/`@file`/`-` stdin）。
- `xcg doc remove <target> --key <yaml-path>`：删除键/数组元素。
- `xcg doc apply <target> --ops <file|->`：批量 `set/add/remove/insert/replace/rename`（保留）。
- `xcg doc replace <target> --file <yaml|->`：整篇 YAML 替换（先解析校验，失败不落盘）。
- `xcg doc format <target>`：规范化输出（与 GUI「格式化」同源）。
- `xcg doc validate / resolve / compat / diff / describe / schema / actions`：检查与发现。

**键路径语法**：`--key` 采用点/方括号 YAML 路径，例如 `keyboard.qwerty.keys.q.tap`、
`color_schemes.snow.primary_color`、`keyboard.rows[0][2]`；含 `.`/`[` 的键用引号方括号
`metadata["app.version"]`；数组下标为数字。JSON Pointer（`/keyboard/qwerty/...`）继续支持。

**共享字段提交语义**（放 `xime-config-core`，桌面表单与 `doc set/remove/apply/replace` 共用）：

- 颜色类键（名称含 `color`）落盘统一 `0x` 十六进制；数字/布尔按原类型写回；
- `metadata.platform` 等标量↔数组归一；空串/清除按钮的剪枝规则；
- 表单不可写/只读保护（如 `dynamic` 配色方案只读）以 `warning`/`error` 报告；
- 写入前 `validate`，失败不落盘；`--dry-run` 返回变更 diff（before/after/ops）。

> 配色方案复制基座、布局行拖拽换序、手势槽清除等 GUI 操作，本质上都是若干 `doc set/apply` 组合；
> CLI 用 `doc apply` 的 ops 即可完成，**不再单列 `scheme` / `layout` / `preset` 等子命令**。
> 为便于 AI/脚本，`doc schema/describe` 给出每个键的路径与值类型，`doc apply --dry-run` 给出 diff。

### 3.2 非配置操作：共享服务层 + 专用命令

新增共享 crate `crates/xime-workspace`（依赖 `xime-config-core` / `xime-versions` / `xime-layouts` /
`xime-device-link` / `xime-keyboard-*`，位于 `apps/desktop` 与 `apps/cli` 之下），承载有副作用/跨文件的逻辑：

```
apps/desktop (GPUI) ─┐
                     ├─► xime-workspace（ProjectSession / 用户状态 / 模板缓存 / 历史）
apps/cli (xcg)    ───┘        │
                              ├─► xime-config-core（解析/校验/字段提交/ops）
                              ├─► xime-layouts（模板/资源/xly/导入导出）
                              ├─► xime-versions（版本/特性/兼容）
                              ├─► xime-device-link（发现/推送）
                              └─► xime-keyboard-core/render（预览/交互状态机/渲染）
```

- 桌面 `state.rs` / `project.rs` / `export.rs` / `device_push.rs` / 表单写回逻辑逐步迁入共享 crate；
  GPUI 只保留收集参数、文件对话框与展示。
- `tools parity --json` 输出 GUI 操作 → CLI 命令映射清单（人工维护 + 测试校验关键入口），
  作为文档和回归检查依据，不做运行时注册表/`action run` 框架。
- GUI 新增操作时：补 CLI 命令或 `doc` key 示例 + 测试 + parity 清单条目。

### 3.3 状态与文件

| 状态 | 位置 | 读写方 |
| --- | --- | --- |
| 工程配置 | `<project>/xime.custom.yaml` | `ProjectSession`（校验后原子写） |
| 工程元数据 | `<project>/.ximecgen/project.toml` | 同上（不进导出） |
| 撤销/重做历史 | `<project>/.ximecgen/history/`（JSON 快照 + 索引，上限可配置，导出忽略） | `history` 命令与桌面共用 |
| 最近工程 | `$XIMECGEN_HOME/recent.json`（缺省 `~/.local/share/ximecgen`） | `recent` 命令 |
| 恢复缓冲 | `$XIMECGEN_HOME/recovery.json` | 工程变更写、显式保存/放弃清；`recovery` 命令 |
| 应用设置 | `$XIMECGEN_HOME/settings.json` | `settings` 命令与桌面设置对话框 |
| 模板索引缓存 | `$XIMECGEN_HOME/template_index.yaml` | 桌面与 `template sync` 共用 |
| 本地模板库 | `$XIMECGEN_HOME/templates/`（可被 `XIMECGEN_TEMPLATES` 覆盖） | `template` 命令 |

统一支持 `XIMECGEN_HOME` 环境变量隔离测试；工程外写入仅限用户状态目录与显式输出路径。

### 3.4 命令约定

- 全局 `--json` 信封复用 `ximecgen.cli/1`；写入类支持 `--dry-run`/`--atomic`；破坏性操作必须 `--yes`。
- 可选 `--expect-sha256 <hash>` 乐观锁保护长流程/脚本并发写。
- 二进制输出写 `-o` 或 stdout；批量输入 `-` stdin。

## 4. 操作清单与 CLI 映射

状态：✅ 已实现 · 🟡 部分 · ❌ 缺失。

### 4.1 工程生命周期与历史（专用命令）

| GUI 操作 | 现状 | 目标 CLI |
| --- | --- | --- |
| 新建空白工程 / 从模板新建 | ✅ `project init`、`template use` | 保持 |
| 打开工程（校验/记录最近） | 🟡 CLI 直接传路径 | `project open <dir> [--no-record]` |
| 保存 / 格式化 | ✅ `project save` / `project format` | 保持 |
| 另存为（含资源与元数据） | ❌ | `project save-as <src> <dst>` |
| 重命名工程 | ❌ | `project rename <dir> --name <n>` |
| 复制工程 | ❌ | `project duplicate <src> <dst>` |
| 删除工程（确认） | ❌ | `project delete <dir> --yes` |
| 设置目标版本 / 重置模板 | ✅ `project set-version` / `reset-template` | 保持 |
| 撤销 / 重做 | ❌ | `history list/show/undo/redo/restore`（桌面改用同一实现） |
| 自动保存/防抖 | 🟡 CLI 单次写盘即保存 | 共享 `ProjectSession::mutate` 统一落盘；无需额外命令 |
| 恢复缓冲（恢复/丢弃） | ❌ | `recovery list/show/restore/discard` |
| 最近工程管理 | ❌ | `recent list/remove/clear`（`project open/save-as/delete` 自动维护） |

### 4.2 配置编辑（全部走 `doc` key/value）

| GUI 操作 | 现状 | 目标方式 |
| --- | --- | --- |
| 常规（metadata/style/显示模式/主题/平台/市场端点） | 🟡 `doc set` 可写，语义未共享 | `doc set --key ... --value ...` + 共享字段提交（hex/类型/平台数组/剪枝） |
| 主题配色：方案新建/复制/删除、基座方案整套复制、13 组颜色、背景三类 | 🟡 `doc apply` 手拼 | 同一组 `doc set/apply`（如 `color_schemes.<id>` 整段 `--value @file` 或多条 ops）；`dynamic` 只读保护共享 |
| 键盘外观（后备色/背景/圆角/间距/阴影/字体） | ✅ `doc set/apply` | 同上 |
| 布局：布局类型、行/键增删、行内重排、跨行移动、侧列、`_tablet` | 🟡 `doc apply` 数组 ops | `doc apply` 的 `add/remove/insert/replace/rename` 组合；`--dry-run` 看 diff |
| 手势槽设置/清除、`use`/`composition`/`icon`、`display` | 🟡 `doc set/remove` | `doc set/remove/apply`；动作合法性走共享校验 |
| `keyboard.actions` 预设增删改 | 🟡 `doc set` | `doc set/remove`（映射键） |
| 校验面板/错误定位 | ✅ `doc validate --json` | 保持，补齐与 GUI 同源的 errors/warnings/compat/resources |
| 版本兼容清理 | ✅ `doc compat --prune` | 保持并接入 `export --prune` |
| 原始 YAML 整篇编辑/格式化 | 🟡 `project import` 等 | `doc replace --file -`（校验后写）、`doc format` |
| 字段描述/枚举/动作表 | ✅ `doc describe/schema/actions` | 保持，补 `--key` 路径回显 |

### 4.3 模板、资源、导入导出

| GUI 操作 | 现状 | 目标 CLI |
| --- | --- | --- |
| 模板列表/搜索/兼容/详情/套用 | 🟡 `list/show/use` | 补 `template list --query <q>`；其余保持 |
| 远端模板源同步/缓存 | 🟡 CLI 每次拉取 | `template sync` 复用 `settings.template_source` 与 `$XIMECGEN_HOME/template_index.yaml`；加 `--offline` / `--refresh` |
| 本地模板另存/重置 | ✅ `template save-as` / `project reset-template` | 保持 |
| 资源列表/校验、添加、删除 | ✅ `list/add/remove` | 保持；补 `--overwrite` 语义 |
| 资源替换 | ❌ | `resource replace <dir> <src> --as ...`（等价先删后加，共用实现） |
| 导入 `.yaml` / `.xly`、导出 YAML/`.xly`、捆绑 | ✅ `import/export/bundle` | 保持 |
| 导出前清理不支持字段/应用 `app_version` 建议/资源转 `.xly` 提示 | 🟡 手动组合 `doc compat` | `export --prune --apply-app-version`（与 GUI 导出弹窗同源，warnings 输出） |

### 4.4 预览与交互模拟

| GUI 操作 | 现状 | 目标 CLI |
| --- | --- | --- |
| 设备/明暗/方案/section/候选/语言/ascii/shift/安全区/backdrop/字体 | ✅ `preview render/scene/hitmap` | 保持；默认设备读 `settings.default_device` |
| 点按/双击/长按/四向滑动/切面板/切路由/Shift/候选/清空/撤回/循环方案 | 🟡 仅单步 `--interaction` | `preview interact <target> --events <json|-> [--out-dir] [--json]` 多步驱动 `InteractionMachine`，逐步输出状态/可选 PNG/hitmap/scene |

### 4.5 版本矩阵

| GUI 操作 | 现状 | 目标 CLI |
| --- | --- | --- |
| 版本列表/详情/特性/全量矩阵 | ✅ `version list/show/features/matrix` | 保持 |
| 两版本对比 | ❌ | `version compare <a> <b>`（新增/变更/移除特性 + 基座差异） |
| 特性搜索/分类 | 🟡 全量后本地过滤 | `version matrix --query <q> [--category <c>]` |

### 4.6 设置与全局状态

| GUI 操作 | 现状 | 目标 CLI |
| --- | --- | --- |
| 外观/字号/等宽字号/UI 字体/默认设备/模板源 | ❌ | `settings get/set/reset`（同一组 `AppSettings` 字段，共享校验） |
| 最近工程、恢复缓冲 | ❌ | `recent *`、`recovery *`（见 §4.1） |

### 4.7 设备推送

| GUI 操作 | 现状 | 目标 CLI |
| --- | --- | --- |
| 自动扫描同网段设备 | ❌ | `device scan [--timeout <ms>] [--host <ip>]` |
| 手填 URL 推送 | ❌ | `device push <project|file> --address <host:port|url> [--format xly|yaml] [--dry-run]` |
| 推送回执/失败提示 | ❌ | 默认 `.xly` 载荷（同 GUI），输出 `PushReceipt`；错误码 `device-not-found`/`device-unreachable`/`push-failed` |

### 4.8 自描述与信息类弹层

| GUI 操作 | 现状 | 目标 CLI |
| --- | --- | --- |
| 命令面板（查找并执行） | 🟡 `tools commands` | `tools commands` + `doc schema/describe` 足够；补 `tools parity --json` 映射清单 |
| 关于 / 快捷键帮助 | ❌ | `tools info --json` / `tools shortcuts --json`（低优先级，信息与桌面同源） |
| 自描述/补全 | ✅ `tools help/commands/schema-version/completions` | 随新增命令同步更新命令树 |

## 5. 分阶段实施计划

### M0 · 规格冻结、parity 清单与共享层骨架（约 3–4 天）

- [ ] 建立 `crates/xime-workspace` 骨架与 `XIMECGEN_HOME` 状态目录约定；桌面 `state.rs` 逐步改为共享读取。
- [ ] 盘点 GUI 全部领域操作（菜单、命令面板、表单/配色/布局/手势、启动屏、导出、设备、设置），写入
  `tools parity --json` 映射清单：每条 = GUI 操作 + CLI 命令示例（`doc set ...` 或专用命令）+ 状态（实现/计划/ui-only）。
- [ ] 新增 parity 测试：非 `ui-only` 操作都有可执行命令示例；关键配置键示例在 fixture 工程上可跑通。
- [ ] 定义 `doc --key` YAML 路径语法与 `--dry-run` diff 输出格式（先写规格与测试用例）。

### M1 · 工程会话、历史与用户状态（约 1 周）

- [ ] `ProjectSession`：打开/保存/另存为/重命名/复制/删除、资源与元数据拷贝、白名单安全检查、自动保存写盘语义。
- [ ] 共享快照历史 `.ximecgen/history/`：`history list/show/undo/redo/restore`；桌面撤销/重做切换为共享实现。
- [ ] `recent`、`recovery`、`settings` 存储与命令；桌面设置/恢复/最近列表复用同一模块。
- [ ] 桌面 `project.rs` / `state.rs` 删除重复实现，仅保留文件对话框与 GPUI 状态。
- **验收**：CLI 完整复现「新建→编辑→撤销/重做→另存为→重命名→复制→删除」与「恢复→恢复/丢弃」；
  `settings` 写入被桌面正确读取；测试用 `XIMECGEN_HOME` 隔离。

### M2 · `doc` key/value 增强与共享字段语义（约 1 周）

- [ ] `doc get/set/remove` 支持 `--key` YAML 路径（保留 `--pointer`）；值支持 YAML 文本/`@file`/`-`；
  `--dry-run` 输出 before/after/ops。
- [ ] 共享字段提交函数入 `xime-config-core`：颜色 hex 落盘、数字/布尔类型、平台标量↔数组、空值剪枝、
  `dynamic` 只读保护、写入前校验；`doc set/apply/replace` 与桌面 `formui.rs` 表单写回共用（删除桌面副本）。
- [ ] `doc replace <target> --file <yaml|->`（先校验后写）与 `doc format <target>`；补 `--expect-sha256` 可选保护。
- [ ] 测试覆盖：常见 GUI 编辑（改颜色/改平台/增删键/移动行/删手势槽/复制方案段）用 `doc set/apply` 表达，
  GUI 与 CLI 写出的规范化 YAML 逐字节一致；只读/非法输入失败且不落盘。
- **验收**：`doc --key` 路径与 diff 测试稳定；桌面表单不再保留只属于 GUI 的配置写回逻辑。

### M3 · 预览交互脚本化（约 1 周）

- [ ] 定义事件脚本 JSON（`schemaVersion` + 初始 `PreviewContext` + 事件列表 + 输出选项），复用
  `xime-keyboard-core::interaction::InteractionMachine`。
- [ ] `preview interact`：逐事件输出状态摘要（面板/轨道/Shift/候选/气泡/上屏/选中键）、可选每步 PNG/hitmap/scene，
  `--out-dir`、`--json`；事件覆盖 tap/double_tap/long_press/swipe/面板切换/路由/shift/候选/清空/撤回/循环方案。
- [ ] 预览默认设备读取 `settings.default_device`；复用桌面预览事件语义并补关键回放回归测试。
- **验收**：一段 GUI 交互脚本（点按、长按、滑动、切 123、切符号、Shift、候选选择、清空/撤回）CLI 回放每步
  场景哈希/PNG 与共享渲染器一致，黄金快照固定。

### M4 · 模板/资源/版本矩阵/导出补齐（约 3–4 天）

- [ ] `template sync` 接共享缓存（默认索引取 `settings.template_source`，`--offline`/`--refresh`）；`template list --query`。
- [ ] `resource replace` / `--overwrite` 语义与测试。
- [ ] `export --prune --apply-app-version`（与 GUI 导出弹窗同源）。
- [ ] `version compare <a> <b>`、`version matrix --query/--category`。
- **验收**：缓存离线/刷新、资源替换、导出清理/`app_version` 与 GUI 一致；版本对比 JSON 快照稳定。

### M5 · 设备推送 CLI（约 3–4 天）

- [ ] `device scan`：`xime-device-link::discover`（网段+回环、超时可配、JSON 输出候选/指纹/模式）。
- [ ] `device push`：默认 `.xly` 打包、`--format yaml`、`--dry-run` 只打包校验、`/config` 校验、multipart 上传、回执解析；
  错误码/退出码映射；mock HTTP 服务测试发现/推送/回执/超时/不可达。
- [ ] 桌面 `device_push.rs` 复用同一编排函数。
- **验收**：mock 端点全链路通过，CLI 与 GUI 推送载荷字节一致；失败路径 JSON 稳定。

### M6 · 自描述、文档与收口（约 2 天）

- [ ] `tools parity --json`、`tools info`、`tools shortcuts`（低优先级）；`tools commands` 命令树同步新命令。
- [ ] 更新 README / `docs/cli-spec.md` / `docs/TODO.md`：命令树、`--key` 语法、事件脚本 schema、设置键、状态目录；清掉 `cli-spec` §8 已解决缺口。
- **验收**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `cargo test --workspace`、`cargo check -p xime-config-core --target wasm32-unknown-unknown`、
  `cd web && pnpm test && pnpm run build` 全部通过。

## 6. 建议的新命令树（目标态）

```
xcg
├── project  init / open / import / info / set-version / save / save-as
│            rename / duplicate / delete / format / reset-template
├── doc      get / set / remove / apply / replace / format / resolve / validate
│            compat / diff / describe / schema / actions      # --key 直接传 YAML 键值
├── history  list / show / undo / redo / restore
├── recent   list / remove / clear
├── recovery list / show / restore / discard
├── settings get / set / reset
├── template list / show / use / save-as / sync               # 补 --query / --offline / --refresh
├── resource list / add / replace / remove
├── preview  scene / render / hitmap / interact
├── version  list / show / features / matrix / compare
├── device   scan / push
├── export / import / bundle / snapshot
└── tools    help / commands / schema-version / completions / parity [info / shortcuts]
```

> 不再提供 `scheme` / `layout` / `preset` / `action run` 等包装命令：配置编辑统一是 `doc set/apply/replace`。

## 7. 关键命令草案

### 7.1 直接用 YAML key/value 编辑

```bash
# 读
xcg doc get ./proj --key color_schemes.snow.primary_color --json

# 改单个键（值按 YAML 解析；--dry-run 看 before/after）
xcg doc set ./proj --key color_schemes.snow.primary_color --value 0x8F73E2 --dry-run --json
xcg doc set ./proj --key keyboard.qwerty.keys.q.tap --value q --atomic --json
xcg doc set ./proj --key metadata.platform --value '[android, harmonyos]' --json

# 整段映射（@file 传 YAML）
xcg doc set ./proj --key color_schemes.snow_dark --value @snow_dark.yaml --json

# 批量 ops：布局行重排 / 手势槽删除 / 新建配色等
xcg doc apply ./proj --ops - --dry-run --json <<'EOF'
[
  {"op":"remove","path":"/keyboard/qwerty/keys/q/swipe_up"},
  {"op":"replace","path":"/keyboard/rows/0","value":["q","w","e","r","t","y"]},
  {"op":"set","path":"/keyboard/actions/enter_delay","value":{"tap":{"action":"enter"}}}
]
EOF

# 整篇 YAML 替换 / 格式化
xcg doc replace ./proj --file - --validate --atomic < new.custom.yaml
xcg doc format ./proj --json
```

### 7.2 工程 / 历史 / 状态

```bash
xcg project open ./proj --json
xcg project save-as ./proj ./proj-copy --json
xcg project rename ./proj --name "我的布局" --json
xcg project duplicate ./proj ./proj-copy --json
xcg project delete ./proj-copy --yes --json
xcg history undo ./proj --json
xcg history redo ./proj --json
xcg history list ./proj --json
xcg recent list --json
xcg recovery list --json
xcg recovery restore <entry> --json
xcg settings get --json
xcg settings set --appearance dark --font-size 15 --default-device tablet --json
xcg settings reset --json
```

### 7.3 预览交互

```bash
xcg preview interact ./proj --device phone-portrait --dark \
  --events - --out-dir ./shots --json <<'EOF'
[
  {"type":"tap","key":"q"},
  {"type":"long_press","key":"q"},
  {"type":"tap","key":"mode_change"},
  {"type":"tap","key":"1"},
  {"type":"tap","key":"shift"},
  {"type":"clear_all"}
]
EOF
```

每步输出：事件序号、状态摘要（panel/track/shift/candidates/output/bubbles/selected_key）、
可选 `shots/step-03.png` 与 `meta.step03.json`。

### 7.4 设备推送

```bash
xcg device scan --timeout 1500 --json
xcg device push ./proj --address 192.168.1.23:5000 --json
xcg device push ./proj --address http://192.168.1.23:5000 --format yaml --dry-run --json
```

## 8. 测试与验收策略

1. **parity 清单门禁**：`tools parity --json` 列出 GUI 操作 → CLI 命令示例；测试断言所有非 `ui-only` 条目可执行、
   关键 fixture 示例跑通；GUI 新增操作需同步补条目。
2. **双端一致性黄金测试**：
   - 配置编辑序列（`doc set/apply/replace` 与桌面表单同一共享提交函数）→ 规范化 `xime.custom.yaml` 字节一致；
   - `preview render` / `preview interact` 最终帧 PNG 哈希或像素指标一致；
   - `export --format xly` 解包内容/清单一致（固定时间戳保证可复现）；
   - `doc validate` / `resource list` / `doc compat` 报告 JSON 一致；
   - 设备推送对 mock 服务的请求载荷一致。
3. **状态隔离**：`settings`/`recent`/`recovery`/`history`/模板缓存测试使用临时 `XIMECGEN_HOME`，不污染本机状态。
4. **失败路径**：非法 key 值、校验失败、只读 `dynamic` 方案、缺少 `--yes`、路径越界、资源缺失、陈旧
   `--expect-sha256`、设备超时均断言退出码 + JSON error{code,message,path,hint}。
5. **CI**：沿用 `.github/workflows/test.yml`（Linux Rust/Web）；macOS 本地补打包/设备 mock 冒烟；
   `cargo check -p xime-config-core --target wasm32-unknown-unknown` 保持通过（共享配置逻辑不得引入平台专属依赖）。

## 9. 风险与决策点

| 风险/问题 | 应对 |
| --- | --- |
| YAML `--key` 路径与含特殊字符的键冲突 | 规定点/方括号语法 + 引号键转义；保留 JSON Pointer `--pointer` 作精确兜底；测试覆盖含 `.`/数字键 |
| 桌面改为调用共享逻辑的改造面大 | 分模块迁移（先 session/state，再字段提交，再预览/设备）+ 现有测试套件与 E2E 回归；每阶段独立可交付 |
| 撤销/重做快照占磁盘、与 GUI 内存栈语义不同 | 历史存 `.ximecgen/history/`（默认上限 50 步、原子写、导出忽略）；桌面切换为同一实现 |
| 原始 YAML 注释/格式保留 | 沿用「导出规范化、不保留注释」口径；`doc replace` 解析校验后写入，`doc format` 规范化；测试明确行为 |
| 数组编辑 ops 对 AI 不够直观 | `doc schema/describe` 给出路径与类型；`--dry-run` 输出 diff；文档提供布局/手势/配色的 ops 示例 |
| 并发修改同一工程 | `--expect-sha256` 乐观锁 + 原子写；冲突返回明确错误码 |
| 设备扫描耗时/受网络影响 | 超时可配、默认仅主网卡 /24 + 回环；mock 测试不依赖真实网络；JSON 区分未发现/不可达/回执失败 |
| 预览事件 schema 演进 | 事件带 `schemaVersion`；新增 GUI 交互时同步补事件与测试 |
| parity 漂移（GUI 新增操作漏 CLI） | CI 检查 parity 清单 + PR 清单 + `docs/TODO.md` 勾选项 |

## 10. 里程碑总览

| 里程碑 | 内容 | 预估 | 依赖 |
| --- | --- | --- | --- |
| M0 | parity 清单 + 状态目录 + 共享层骨架 | 3–4 天 | 无 |
| M1 | 工程会话 / 历史 / recent / recovery / settings | 约 1 周 | M0 |
| M2 | `doc --key`/key-value 增强 + `replace/format` + 共享字段语义 | 约 1 周 | M0、M1 |
| M3 | `preview interact` 事件脚本 | 约 1 周 | M0 |
| M4 | 模板缓存 / 资源替换 / 导出清理 / 版本对比 | 3–4 天 | M0 |
| M5 | `device scan` / `device push` | 3–4 天 | M0 |
| M6 | 自描述、文档、全量验收 | 约 2 天 | M1–M5 |

> 合计约 4.5–5.5 周（单人、含测试）。M3 与 M4/M5 可并行；每个里程碑结束跑
> fmt / clippy `-D warnings` / `cargo test --workspace` / wasm check / Web 测试，并更新
> `docs/TODO.md` 与 `docs/cli-spec.md`。
