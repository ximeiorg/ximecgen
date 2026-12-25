# 手势模型（gesture-model）

> 状态：阶段 0.2 产出，源码逐行核对（Xime `b9e7b678` ≈ v3.7.2；2026-12-25 跟进 `eca73d57` 工作区：候选栏底色三级回退生效）。
> 源码定位：`settings/KeyBinding.kt`（数据结构）、`settings/KeysConfigHelper.kt`（解析）、`keyboard/GestureAction.kt` + `keyboard/KeyActionRegistry.kt`（动作，见 `docs/action-registry.md`）。
> 用途：config-core 手势解析/合并/校验的权威语义；编辑器手势表单与预览交互状态机的依据。

## 1. 数据结构（KeyBinding.kt）

```kotlin
KeyBinding {
  tap / double_tap / long_press / swipe_up / swipe_down / swipe_left / swipe_right: KeyAction?/LongPressAction?
  width: Float?          // 布局宽度权重；null = 功能键内置默认、字母键 1
  corner_radius: Int?    // 按键圆角（dp）；null = 沿用 keyboard.key
  background / background_dark / text_color / text_color_dark: KeyColor?  // Hex 或 Token
  sound: String?         // 内置名 / none / 相对 rime/ 路径
}

KeyAction {
  action: GestureAction?   // null = 无动作
  value: String            // 动作参数（commit 文本 / command 名）
  label: String            // 显示标签（数组 label 多行 join "\n"）
  icon: String             // 图标名（label "@mic" 与 icon: mic 等价）
  display: DisplayMode     // key / bubble / both（缺省 both）
  bubble: Boolean          // 运行时是否弹气泡（与 display 无关，默认 true）
  explicitAction: Boolean  // YAML 是否显式写了 action（区分显式 commit 与槽位默认 commit）
}

LongPressAction { display: DisplayMode, values: List<KeyAction> }

KeyColor = Hex(argb) | Token(name)   // Token: accent/primary/special/key/keyboard（可带 theme. 前缀，小写）
```

- **DisplayMode**：`key`（画键面）/ `bubble`（留给气泡）/ `both`（都画）；未知值回退 `both`。
- **explicitAction 语义**：显式 `action: commit` 直接上屏不经引擎；槽位默认 commit 保持按键路由语义（4373aa16，v3.5.0）。
- **COMMIT_LITERAL_DIGIT 推导**：`explicitAction && action == commit && composition: literal && value 为单字符 0-9` → 内部动作 `commit_literal_digit`（字面数字组合）。

## 2. 槽位与默认动作

| 槽位 | 缺省动作 | 说明 |
| --- | --- | --- |
| `tap` | `send_rime` | 点按：键值送引擎 |
| `double_tap` | `commit` | **仅 shift 生效**（其余键写了告警） |
| `long_press` | （结构，见 §4） | 长按气泡/列表 |
| `swipe_up/down/left/right` | `commit` | 未配置 swipe_left/right 时横向滑动默认移光标 |

- 字符串简写：`tap: "q"` → `KeyAction(action=槽位默认, value="q", label="q")`；`@` 前缀提取为 icon。
- 对象简写：`{label, action, value, composition, display, bubble, icon, use}`；未知字段告警忽略。
- `{ use: 预设名 }`：引用 `keyboard.actions` 预设；未知预设告警 → 返回空 KeyAction（无动作）。

## 3. 颜色解析（parseKeyColor）

- `0xRRGGBB` / `0xAARRGGBB`（去 `0x`/`0X` 前缀，6–8 位十六进制）→ `Hex`。
- `accent/primary/special/key/keyboard`（小写、可带 `theme.` 前缀）→ `Token`；其它值视为未配置。

## 4. long_press 解析（parseLongPress）

两种写法：

1. **列表形式** `{ display?, values: [...] }`
   - `display` 缺省 `bubble`；**只支持 `bubble`**（`key`/`both` 告警回退 bubble——键面绘制未实现）。
   - `values` 最多 **10 项**（`MAX_LONG_PRESS_VALUES`），超出告警截断。
   - 每项解析为 KeyAction（缺省动作 `commit`）。
   - 校验告警：项既无 label 也无 value（无法展示）；多项时 `bubble: false`（无法选中，忽略）。
2. **单项直写**（不写 `values`）：`{ action, value, label, icon, use }` 任一存在 → 等价单元素列表；配 `bubble: false` 即「不弹气泡直接执行」。
- 数组简写（v2.x 旧写法）：告警「需写成 { display, values } 形式」→ 返回 null（不生效）。

## 5. 键级合并（mergeKeyBinding / mergeGestureMaps）

- **整体替换**（默认）：custom 键覆盖 default 键（同名键整体替换）。
- **仅外观覆盖**（style-only）：override 只写 `corner_radius/background/background_dark/text_color/text_color_dark/sound` 且 **7 槽位与 width 全为 null** 时，保留 base 的 tap/长按/滑动/宽度，仅覆盖外观与声音。
- 作用域：`keys.<id>` 级合并（同段内 custom vs 内置默认）；合并键段（qwerty_14/17/18）与面板段同机制。
- `isStyleOnlyOverride()` 判定含 `sound`（v3.6 钢琴音效场景）。

## 6. 功能键 id（渲染内置组件，位置任意）

- **26 键/全键盘**（`FUNCTION_KEY_IDS`）：`shift delete enter space mode_change symbol emoji earth voice comma cursor_left cursor_right tab caps shift_left shift_right back back_right number open_symbols space_bar space_key`。
- **T9**（`T9_FUNCTION_KEY_IDS`）：`candidates symbol number space earth delete clear enter`（组件内置不可改绑；宽度可 `keys.<id>.width` 覆盖）。
- 其余 id = 自定义键：无配置时键面为键名、点按提交键名。

## 7. section type 与段解析

- `keyboard.<section>.type`：`full / t9 / stroke / handwriting / columns`（`SECTION_TYPES_KNOWN`）；未声明按段名推断（`t9/stroke/handwriting` 为代码布局段，其余 full）。
- 段类型常量：`CODE_LAYOUT_SECTIONS = {t9, stroke, handwriting}`；推断函数 `sectionType(section) = section in CODE_LAYOUT_SECTIONS ? section : full`。
- 手势取键 `getGestureFor(section, key, isAsciiMode)`：qwerty → 主键盘缓存（含合并键段激活态 + ascii 模式）；t9/stroke/handwriting → 各自缓存；其余 → 面板缓存。

## 8. T9 / 笔画默认（内置）

- T9 布局默认：左列 `[candidates, symbol]`；主区 4 行（`1-9` 三行 + `[number, space, earth]`）；右列 `[delete, clear, enter]`。
- T9 side_symbols 默认 `，。？！`（≤4 等分，>4 滚动）；笔画默认 `。？！~`（>3 滚动）。
- T9 键面：数字键 `tap.label` 可配（默认 2=ABC…9=WXYZ），1=分词；数字键上滑直接输入键面数字。

## 9. 布局相关枚举

- `ButtonLayout`：`standard / compact`（未知值返回 null 视为未配置回退下一层）。
- `RowAlign`：`uniform`（键宽按列对齐，行居中，缺省）/ `stretch`（行内均分铺满）。
- `PanelLayoutConfig`：`columns=true` 三列（left 键柱/rows 中列/right）；`columns=false` 行模式。
- 面板段清单：`PANEL_SECTIONS = [number, common_symbols]`。

## 10. 默认布局兜底（首帧）

- `DEFAULT_ZH_ROWS`：3 字母行（第三行带 shift/delete，控制行由 `normalizeQwertyRows` 补齐）——首帧早于配置装载时的兜底，缺键会表现为 shift/退格不显示（5fcd58f3 修复，v3.4.1）。
- `DEFAULT_EN_ROWS` 同构。

## 11. 解析告警全集（config-core 校验对照）

| 告警 | 触发 |
| --- | --- |
| 未知 action | `GestureAction.fromValue` 未命中（该手势不生效） |
| 未知预设 | `{use}` 未命中（返回空动作） |
| 未知手势字段 | 槽位对象含未知键（拼写错误，忽略） |
| long_press 数组简写 | v2.x 写法（需改 `{display, values}`） |
| long_press display 非 bubble | 回退 bubble（键面绘制未实现） |
| long_press values > 10 | 截断 + 告警 |
| long_press 项无 label/value | 无法展示、不生效 |
| long_press 多项 bubble:false | 忽略（无法选中） |
| `double_tap` 非 shift 键 | 校验提示（写了不生效） |

## 12. 落地映射（config-core / 编辑器 / 预览）

- config-core：`GestureSlot` 解析器（§2 规则）+ `KeyBinding`/`LongPressAction` 强类型 + `KeyColor`（§3）+ style-only 合并（§5）。
- 校验：§11 告警全集 + 动作/命令闭集（`docs/action-registry.md`）。
- 编辑器手势表单：7 槽位 + long_press 列表编辑 + `use` 预设选择 + display/bubble 独立控件。
- 预览交互状态机：槽位语义（tap/double/long/swipe×4）+ `explicitAction` 上屏语义 + 功能键 id 渲染分支（§6）。