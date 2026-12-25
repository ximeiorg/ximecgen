# 动作 / 命令权威表（action-registry）

> 状态：阶段 0.2 产出，源码逐行核对（Xime `~/StudioProjects/Xime`，commit `b9e7b678`，≈v3.7.2；2026-12-25 跟进 `eca73d57` 工作区）。
> 源码定位：`keyboard/GestureAction.kt`（动作枚举）、`keyboard/KeyActionRegistry.kt`（注册表/域）、`ui/keyboard/KeyboardGestureRouting.kt`（命令闭集）、`service/ImeKeyRouter.kt` + `service/XimeInputMethodService.kt`（命令实现）。
> 用途：配置核心/编辑器/预览的动作解析与校验权威表；未知动作/命令降级告警依据。

## 1. GestureAction 全集（27 项）

| 动作 | 域 | value 语义 | 执行 |
| --- | --- | --- | --- |
| `commit` | SERVICE | 上屏文本（无 value 时按上下文取键值） | `ActionExecutor.commitText` |
| `send_rime` | SERVICE | 键值原样送引擎 | `dispatchKey(value)` |
| `command` | SERVICE | 命令名（闭集见 §2） | `executeCommand(value)` → 键盘按键路由 |
| `select_all` / `copy` / `cut` / `paste` / `undo` | SERVICE | — | 编辑器菜单动作 |
| `line_start` / `line_end` | SERVICE | — | 光标到行首/行尾 |
| `cursor_left` / `cursor_right` | SERVICE | — | 光标移动（组合态移编码光标，空闲态移编辑器光标） |
| `tab` | SERVICE | — | 插入 tab |
| `none` | SERVICE | — | 无操作 |
| `repeat` | SERVICE | — | 重复上一次输入 |
| `switch_route` | UI | 路由名（`emoji`/`symbol`/`clipboard`） | UI 切换（注册表内空实现，实际由路由层处理） |
| `toggle_symbols` | UI | — | 符号面板切换（回调 `mode_change`） |
| `toggle_shift` | UI | — | Shift 单击/双击切换 |
| `voice` | UI | — | 进入语音输入态 |
| `toggle_ascii` | CROSS | — | 中英切换（UI + 服务副作用） |
| `cycle_schema` | SERVICE | — | 轮换已启用输入方案 |
| `delete` | CROSS | — | 退格（`dispatchKey("delete")`） |
| `enter` | SERVICE | — | 回车（`dispatchKey("enter")`） |
| `newline` | SERVICE | — | 固定换行（`dispatchKey("newline")`） |
| `space` | SERVICE | — | 空格（`dispatchKey("space")`） |
| `select_candidate` | SERVICE | 候选序号（**1 起**；越界退化空格） | `selectCandidateOrSpace` |
| `commit_literal_digit` | — | 数字字面组合上屏 | 内部动作（无 register 公开项；见 KeyboardMergedLayoutTest/字面数字组合测试） |
| `clear_all` | SERVICE | — | 清空输入（`dispatchKey("clear_all")`） |
| `undo_clear` | SERVICE | — | 撤回清空 |
| `repeat_space` | SERVICE | 次数（默认 5） | 重复空格 |

> `GestureAction.fromValue` = `KeyActionRegistry.fromId(value)?.action`：动作名与注册 id 一一对应。

## 2. command 命令闭集（9 项）

来源：`KeyboardGestureRouting.SUPPORTED_COMMAND_NAMES`（注释：对齐文档《全键盘配置教程（新版）》，**闭集**）；实现经 `ImeKeyRouter` 按键路由，与「点击对应按键」等价。

| 命令 | 行为 |
| --- | --- |
| `clear_composition` | 清空组合态输入 |
| `show_ime_picker` | 系统输入法选择器 |
| `mode_change` | 按当前记忆目标（`SettingsPreferences.getModeChangeTargetIsNumber`）切数字/常用符号面板 |
| `mode_change_number` | 切数字面板，**并记忆**目标为数字 |
| `mode_change_common_symbol` | 切常用符号面板，并记忆目标为符号 |
| `shift_single` | Shift 单击态 |
| `shift_caps` | Shift 锁定大写 |
| `emoji` | 表情面板 |
| `symbol` | 符号面板 |

- 未知命令：服务层 `executeCommand` 落 `FileLogger.w("Unknown command: $name")`；配置核心应校验告警（预览按无操作降级）。
- 注意：`executeCommand`（服务层）只实现 `clear_composition`/`show_ime_picker` 两个；其余命令名走 `KeyboardGestureRouting` 的按键路由入口（唯一入口，tap/上滑与手势分发共用）。

## 3. 域与分发

- `ActionDomain.SERVICE`：服务层（按键路由/编辑器/内置命令）。
- `ActionDomain.UI`：仅 UI 状态（布局/Overlay/语音）。
- `ActionDomain.CROSS`：UI 触发 + 服务副作用（`toggle_ascii`、`delete`）。
- 动作执行链：`KeyBinding` 手势 → `GestureAction` + value → `KeyActionRegistry` Handler（域校验）→ 执行体。

## 4. 与文档差异（核对结论）

- `config-coverage.md` §0.11 的列表与源码一致；`commit_literal_digit` 为内部动作（源码有、文档未列）。
- 命令全集以 `SUPPORTED_COMMAND_NAMES` 闭集为准（文档未列全）；`mode_change*` 三个命令的记忆语义在 `KeyboardView.kt` `modeChangeTarget`（quirk #4）。
- `switch_route` 注册表为空实现，实际由 UI 路由层处理（value: emoji/symbol/clipboard）。

## 5. 解析/校验规则（config-core 落地依据）

- 手势槽动作：字符串简写按槽位默认（tap=`send_rime`；其余槽= `commit`）；对象 `{action, value, label, icon, display, bubble, use}`；`{use}` 引用 `keyboard.actions` 预设。
- 未知 `action` / 未知 `command`：告警 + 预览降级（none/无操作），不崩溃；`select_candidate` 越界退化空格。
- `long_press.values` 每项可带 `label/action/value/icon`（单动作等价展开）。