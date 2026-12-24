# Xime 配置规格（config-spec）

> 状态：骨架（阶段 0.1），阶段 0.2 逐字段填写。
> 内容来源：`docs/config-coverage.md`（盘点）→ 本文档（规格）。
> 权威依据：Xime 源码 `KeysConfigHelper.kt`、`KeyBinding.kt`、`KeyActionRegistry.kt`、`GestureAction.kt`、基座 `xime.yaml`（`fixtures/xime/base/`）、`docs/config_examples/`。
> 每行字段表列：**路径 / 类型 / 默认值 / 合并语义 / 平台（android/pc）/ 引入版本 / 视觉·交互映射 / 源码定位**。

## 0. 顶层结构

| 路径 | 类型 | 默认值 | 合并语义 | 版本 | 说明 |
| --- | --- | --- | --- | --- | --- |
| `metadata.app_name` | string | — | 覆盖 | — | TODO |
| `metadata.app_version` | string | — | 覆盖 | — | 不满足仅警告（如 `>=3.5.0`） |
| `metadata.config_version` | ? | — | 覆盖 | — | TODO |
| `metadata.platform` | enum | — | 覆盖 | — | `android` / `windows` / `linux` |
| `metadata.generator` 等其余字段 | ? | — | 保留 | — | TODO 全量盘点 |
| `xime_index.base_urls` | list<string> | 内置 | **整段替换**；空列表回退内置 | — | TODO |
| `style.color_scheme` | string \| `{light,dark}` | — | 覆盖 | — | TODO |
| `style.dark_mode` | 0/1/2 | — | 覆盖 | — | 浅/深/跟随系统 |
| `style.font_size` | ? | — | 覆盖 | PC-only | 疑似死字段（见 quirks） |
| `style.candidate_count` / `show_code_hint` / `horizontal` | ? | — | 覆盖 | PC-only | TODO |
| `correction.schemas` | list | — | **并集追加** | — | 非视觉 |
| `fuzzy_pinyin.schemas` | list | — | **并集追加** | — | 非视觉 |

## 1. `keyboard` 通用

### 1.1 `keyboard.actions`（动作预设）
> `{ use: 名称 }` 引用展开；未知预设告警不崩。字段表 TODO（阶段 0.2）。

### 1.2 `keyboard.colors`
> 全局后备配色；字段表 TODO。

### 1.3 `keyboard.background`（v3.6.0+，内部类 `KeyboardGlassConfig`）
- `alpha`（10–100）/ `alpha_dark`（缺省沿用）/ `blur_radius`（0–150）/ `corner_radius`（0–96，仅顶部两角）。
- 玻璃态（`key.alpha/alpha_dark < 100`）阴影禁用、暗色补偿。
- TODO：源码定位、怪癖全表。

### 1.4 `keyboard.key`
- `corner_radius` / `spacing_x` / `spacing_y` / `alpha` / `alpha_dark` / `rim`（0–1）。
- 按键盘覆盖：`qwerty` / `t9` / `number` / `stroke` / `symbol` / `handwriting`；`<名>_tablet` 合并覆盖。
- `spacingFor` 命中覆盖后忽略全局；`cornerRadiusFor` 回退全局；平板圆角下限 14dp。
- TODO：默认值、逐覆盖键核对。

### 1.5 `keyboard.shadow`
- `enabled` / `elevation`（源码默认 1，xime.yaml 写 0.5 —— 核对）/ `shape_radius`。

### 1.6 `keyboard.fonts`
- `key_font` / `key_label_font`（默认回退内置 ChaiPUA）/ `candidate_font` / `comment_font`。
- 路径规则与回退链见 `docs/font-policy.md`。

### 1.7 `keyboard.<section>` 键盘段
- `type`: `full` / `t9` / `stroke` / `handwriting` / `columns`；缺省按段名推断。
- 内置段：`qwerty`、`qwerty_en`、`qwerty_tablet`、`qwerty_en_tablet`、`number`、`common_symbols`、`number_tablet`、`common_symbols_tablet`、`t9`、`stroke`、`handwriting`、`voice`；自定义段任意命名。
- 每段公共结构：`type` / `schemas`（并集追加）/ `layout` / `keys` / 段级覆盖。
- TODO：逐段字段表（full 行/键、t9 三列、stroke、handwriting、columns 面板）。

#### 1.7.1 行解析（`layout.rows` 等）
> 数组行 / 对象行（`keys`+`align`+`width`）/ 标量行 / 合并键组 `[[q,w]]→qw` / `columns` / `row_align`（uniform/stretch）/ 最多 5 行 / 缺行补齐规则（阶段 0 核对）。

#### 1.7.2 按键（`keys.<id>`）
- 手势 7 槽位：`tap` / `double_tap`（仅 shift 生效）/ `long_press {display?, values≤10}` / `swipe_up/down/left/right`；字符串简写默认动作。
- 外观覆盖（style-only merge）：`corner_radius` / `background` / `background_dark` / `text_color` / `text_color_dark`。
- `width`（≤0 忽略）、`button_layout: standard/compact`。
- TODO：各 section 支持的覆盖范围差异（26 键全支持；t9/stroke 仅背景+文字色）。

#### 1.7.3 手势动作
> 槽位规则、`action`/`command` 全集表、`display`（key/bubble/both）与 `bubble`（默认 true）独立语义、`label` 字符串/数组、`@` 图标、`icon`、`use` 预设引用。全集以 `GestureAction.kt` / `KeyActionRegistry.kt` 为准。TODO 表格。

## 2. `color_schemes`

| 字段 | 说明 |
| --- | --- |
| 13 组常规颜色（`key_bg_color` 等 + `_dark` 变体） | TODO 全表 |
| `keyboard_background` / `key_background` / `candidate_bar_background` | 同一 `BackgroundConfig`：solid / gradient（≥2 色标、`angle`）/ image（`src(_dark)`、`fit` 六种、`overlay_alpha(_dark)`） |
| `candidate_selected_text_color(_dark)` / `candidate_selected_bg_color(_dark)` | 支持 `0xAARRGGBB` |
| `dynamic_color` | Material You，Android 12+，预览近似 |
| 主题色记号 | `accent/primary/special/key/keyboard`，`theme.` 前缀，大小写不敏感 |
| 派生规则 | 对比文字色（亮度 >0.5 → `#202124` 否则 `#E8EAED`）、暗色提亮、alpha 只压低不抬高 |

## 3. 面板

- `number`（`type: columns`）：`layout.left/rows/right`、固定列宽 0.8/3.4/0.8、功能键 `back/open_symbols/space_bar/emoji/enter/delete`、`back` 图标与位置记忆。TODO 详表。
- `common_symbols`（`type: full`）：行布局、中文形态符号/半角例外、功能键 id、`symbol` 键名怪癖。TODO 详表。
- `*_tablet` 变体整段替换。

## 4. 版本差异 / 能力门控

> 与 `docs/version-model.md`、`xime-versions` 能力集联动；逐字段标注引入版本。锚点见 `config-coverage.md` §0.14。TODO：阶段 0.3 完成后回填。

## 5. 校验规则汇总

> 从 `crates/xime-config-core/src/validator.rs` + 规格推导：颜色格式、行结构、手势槽、`values≤10`、`double_tap` 仅 shift、资源引用、版本兼容级别（错误/警告/提示）。TODO。

---

**填写约定**：每个字段一行；`源码定位` 写 `文件:类/函数`；未知默认值标 `?` 并在阶段 0.2 核对；发现怪癖同时在 `config-quirks.md` 登记。