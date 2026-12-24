# 配置合并规则（config-merge-rules）

> 状态：骨架（源自计划 §3.1.2、`config-coverage.md` §0）。
> 对照对象：Xime `KeysConfigHelper.kt` 合并逻辑 + 基座 `xime.yaml`。
> 合并输入：`基座（按目标版本选择） + xime.custom.yaml 覆盖层` → Resolved。

## 1. 总规则

| 类别 | 规则 |
| --- | --- |
| 标量 / 映射 | 逐字段覆盖，未写回退基座 |
| 列表（整段替换） | `layout.rows`、面板 `layout`、t9 `layout`、`side_symbols`、`base_urls` 等 |
| 列表（并集追加） | `keyboard.<s>.schemas`、`correction.schemas`、`fuzzy_pinyin.schemas` |
| 空 `base_urls` | 回退内置 |
| 未知字段 | 保留原文不丢失（文档层）；能力门控判断是否被版本理解 |

## 2. `keyboard.actions` 预设

- 动作预设字段：`label` / `action` / `value` / `icon` / `display` 等。
- 引用：`{ use: 名称 }` 展开；未知预设 → 告警不崩。
- TODO：预设内部可引用预设？展开时机（合并期 vs 渲染期）核对。

## 3. 按键合并（`keyboard.<s>.keys.<id>`）

- **普通覆盖**：整键替换（未写字段回退该键基座配置）。
- **仅外观覆盖（style-only merge）**：只写 `corner_radius` / `background` / `background_dark` / `text_color` / `text_color_dark` 时，保留基座该键的点按/长按/滑动配置。
- 判定条件、混合写法（外观 + 手势同写）行为：TODO 核对源码。
- T9 / 笔画按键级配色同理保留内置行为（背景/文字色，无圆角）。

## 4. section 类型与自定义段

- `keyboard.<s>.type`：`full` / `t9` / `stroke` / `handwriting` / `columns`；缺省按保留段名推断（t9/stroke/handwriting 为代码布局）。
- 任意自定义 section 经 `layout + keys + schemas` 生效；多 T9/笔画变体并存。
- `*_tablet` 段**整段替换**、keys 不继承基础段（核对）。

## 5. 行解析

- 数组行 / 对象行（`keys` + `align` + `width`）/ 标量行 / 合并键组 `[q, w] → qw`（含合并键默认手势规则）/ `columns` / `row_align`。
- 上限 5 行（超过忽略）；缺行补齐规则**以实际代码行为为准**（阶段 0 核对）。
- `width <= 0` 忽略。

## 6. 手势解析

- 7 槽位：`tap` / `double_tap` / `long_press` / `swipe_up` / `swipe_down` / `swipe_left` / `swipe_right`。
- 字符串简写按槽位默认动作（tap=send_rime；swipe/long_press/double_tap=commit）。
- `long_press`：`{ display?, values≤10 }` + 直写单动作兼容（等价单元素列表）。
- `display`（key/bubble/both）与 `bubble`（默认 true）独立。
- `label` 字符串或数组；`@` 图标；`icon`；`use` 引用。
- `double_tap` 仅 shift 生效；`swipe_left/right` 未配置时默认移动光标。

## 7. 颜色解析

- `0xAARRGGBB` / `0xRRGGBB`；`_dark` 变体；主题记号 `accent/primary/special/key/keyboard`（`theme.` 前缀、大小写不敏感）。
- 派生：选中文字/背景、暗色提亮、对比文字色（亮度 >0.5 → `#202124` 否则 `#E8EAED`）、`alpha`/`alpha_dark` 只压低不抬高、玻璃暗色补偿。
- `color_schemes` 三种 Background（solid/gradient/image + overlay_alpha）+ `dynamic_color`。
- 按键级文字色优先序：显式 `text_color(_dark)` > 背景亮度自动对比。

## 8. 字体

- `keyboard.fonts` 四字体优先级 vs `style` 旧字体别名：TODO 核对。
- 路径规则与回退链见 `docs/font-policy.md`。

## 9. 版本门控

- 目标版本 `CapabilitySet`：不支持字段按该版本行为忽略 + 列入 `unsupported_fields`。
- v3.0 破坏性 schema 迁移提示（旧 `'`、长按数组、3 行 rows）。

## 10. 回归测试基线

- `fixtures/xime/config_examples/` 全部样例 + 基座 + `fixtures/xime-layouts/` 15 模板。
- Xime 行为对照：从 Kotlin 抽取关键合并/解析用例表（测试数据形式）。