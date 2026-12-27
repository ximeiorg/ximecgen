# Xime 特性矩阵初稿（阶段 0.3）

> 配套：`docs/version-model.md`（数据模型/版本条目/规则）、`docs/research/03-version-feature-matrix.md`（锚点证据）、`fixtures/xime/base/MANIFEST.json`（25 个基座快照）。
> 用途：阶段 1.2 直接转换为 `crates/xime-versions/catalog/features.toml`；预览状态随阶段 2 更新。当前除 `approximate`（动态取色、窗口模糊）外均为 `unsupported`。

## 1. 按类别分组的特性清单（introduced / changed / removed）

### 1.1 Theme / Background

| Feature ID | 特性 | introduced | changed / removed | 平台 | preview |
| --- | --- | --- | --- | --- | --- |
| `theme.color-schemes` | 配色方案体系（primary 派生/亮暗/选中态） | 2.4.0 | 2.6.0 扩容；3.4.1 special 暗色；3.5.0 selected bg；3.7.0 文字色优先级 | both | unsupported |
| `theme.background-types` | keyboard_background solid/gradient/image + fit/overlay/angle | 2.6.0 | — | both | unsupported |
| `theme.dynamic-color` | Material You 动态取色 | 2.5.0（快照确认；低版本未逐版） | — | android_only | approximate |
| `theme.special-key-dark-colors` | 内置主题 special_key_bg_color_dark 补齐 | 3.4.1 | — | both | unsupported |
| `glass.background` | `keyboard.background` alpha/alpha_dark/blur_radius/corner_radius | 3.6.0 | 内部类名 KeyboardGlassConfig；blur 系统近似 | both（blur android_only 行为） | approximate |

### 1.2 KeyStyle / Glass / Font / Sound

| Feature ID | 特性 | introduced | changed / removed | 平台 | preview |
| --- | --- | --- | --- | --- | --- |
| `keyboard.colors` | 全局键盘颜色后备（8 字段） | 2.4.0 | docs 含 keyboard_bg/candidate_bar_bg 但解析器未读（Q-27） | both | unsupported |
| `keyboard.shadow` | 按键阴影 enabled/elevation/shape_radius | 2.4.0 | 3.6.0 玻璃态禁用；elevation 0.5 解析失败回退 1（Q-14） | both | unsupported |
| `keyboard.button-layout` | button_layout standard/compact | 2.5.0（beta10 首发） | 仅全键盘段；合并键段继承规则 | both | unsupported |
| `keyboard.fonts` | 自定义字体四字段 + 路径规则 + ChaiPUA 回退 | 2.8.0 | style 旧别名无效（Q-03/Q-29） | both | unsupported |
| `key.appearance-override` | 按键级外观（圆角/背景/暗色）+ style-only 保留手势 | 3.5.0 | 写行为字段即整键替换（Q-12） | both | unsupported |
| `key.theme-color-tokens` | 按键背景/文字主题色记号（theme. 前缀） | 3.5.0 | — | both | unsupported |
| `key.text-color-override` | 按键级文字色 + 自动对比 | 3.7.0 | — | both | unsupported |
| `key.scope-panels-t9-stroke-handwriting` | 按键级配色作用范围扩展 | 3.7.0 | T9/笔画仅背景+文字色；手写完整 | both | unsupported |
| `glass.key-alpha-rim` | 键帽玻璃 alpha/alpha_dark/rim + 阴影禁用/按压压暗 | 3.6.0 | — | both | approximate |
| `key.sound` | 按键音效 `keys.<id>.sound` | 3.7.3-dev.b9e7b678（未发版） | 内置名/none/相对路径；大小/时长/数量上限 | both | unsupported |

### 1.3 Layout / Panel / Tablet

| Feature ID | 特性 | introduced | changed / removed | 平台 | preview |
| --- | --- | --- | --- | --- | --- |
| `layout.sections` | keyboard section 段化（qwerty/qwerty_en） | 2.5.0 | 3.0 新 schema 替换旧 3 行/硬编码 | both | unsupported |
| `layout.rows` | layout.rows 行布局（数组/对象/标量/合并键组） | 2.5.2 | 3.0 支持 5 行/数字行；3.3.0 row_align/columns | both | unsupported |
| `layout.merged-groups` | 合并键布局 qwerty_14/17/18 | 2.8.2 | 3.5.1 补功能键键值 | both | unsupported |
| `layout.schemas-binding` | `<section>.schemas` 方案绑定（并集追加） | 2.8.6 | 3.0 起不再猜方案名；多 T9/笔画变体 | both | unsupported |
| `layout.new-schema-v3` | 新版键盘 schema（破坏性） | 3.0.0 | 旧 schema 废弃（`'`/长按数组/3 行 rows） | both | unsupported |
| `layout.section-type` | `<section>.type` 声明 | 3.1.0 | full/t9/stroke/handwriting/columns | both | unsupported |
| `layout.panels-config` | number/common_symbols 面板布局 | 3.2.0 | columns 三列 / full 行布局 | both | unsupported |
| `layout.tablet-variants` | 平板变体 `*_tablet` + 平板档规则 | 3.2.0（基座） | `key.*_tablet` 整体替换（Q-23/Q-24） | tablet | unsupported |
| `layout.row-align-columns` | row_align / columns / 行级 align+width | 3.3.0 | — | both | unsupported |
| `layout.merged-section-functions` | 合并键段功能键键值补全 | 3.5.1 | — | both | unsupported |
| `layout.numbers-pad` | 大写数字专用 full 段 numbers_pad | 3.6.0 | — | both | unsupported |
| `panel.number-common-symbols` | 数字/常用符号面板（功能键/back 记忆/动作覆盖） | 3.2.0 | 3.7.0 按键级配色 | both | unsupported |

### 1.4 Gesture / Action

| Feature ID | 特性 | introduced | changed / removed | 平台 | preview |
| --- | --- | --- | --- | --- | --- |
| `gesture.schema-v3` | 7 手势槽 + 简写 + long_press 统一 + display/bubble 独立 | 3.0.0 | double_tap 仅 shift（Q-11）；values≤10；未知降级 | both | unsupported |
| `gesture.long-press-direct` | long_press 直写单动作 + bubble:false | 3.2.1 | 多项 bubble:false 忽略 | both | unsupported |
| `gesture.actions-presets` | keyboard.actions 预设 + {use} | 3.0.0 | 不可嵌套、缺省 commit、未知降级（Q-25） | both | unsupported |
| `action.registry` | 27 动作 + 9 命令闭集 | 3.0.0 | `commit_literal_digit` 内部动作 | both | unsupported |

### 1.5 T9 / Stroke / Handwriting

| Feature ID | 特性 | introduced | changed / removed | 平台 | preview |
| --- | --- | --- | --- | --- | --- |
| `t9.config` | T9 layout/keys/side_symbols/默认键面与长按 | 2.8.0 | 3.0 T9 手势配置；多 type:t9 变体 | both | unsupported |
| `t9.appearance` | T9 按键级背景/文字色 | 3.7.0 | 圆角仍 keyboard.key | both | unsupported |
| `stroke.config` | 笔画键盘（标签 id/side_symbols/默认手势） | 2.8.2 | 2.8.6 schemas 绑定 | both | unsupported |
| `stroke.appearance` | 笔画按键级背景/文字色 + side_symbols 面板 | 3.7.0 | 圆角不支持 | both | unsupported |
| `handwriting.config` | 手写 schemas + 按键级外观（右列/底栏） | 2.8.6 | 3.7.0 完整外观（含圆角） | both | unsupported |

### 1.6 Config / Meta / Non-visual

| Feature ID | 特性 | introduced | changed / removed | 平台 | preview |
| --- | --- | --- | --- | --- | --- |
| `config.base-schema` | metadata/xime_index/style/correction/fuzzy 基础结构 | 2.4.0 | 2.4.2 metadata 取代 customization；style PC 字段移除 | both | unsupported |
| `config.field-fallback` | 字段级 fallback 合并规则 | 2.8.0 | **3.4.1 定型**：整块替换→逐字段回退 | both | unsupported |
| `meta.version-constraint` | metadata.app_version 约束校验（仅警告） | 2.4.2 | 简单比较 `>= <= > < ^ ~` | both | unsupported |
| `nonvisual.correction-schemas` | correction.schemas 并集 | 3.2.0 | — | both | unsupported |
| `nonvisual.fuzzy-pinyin` | fuzzy_pinyin.schemas 并集 | 3.5.0 | — | both | unsupported |

### 1.7 废弃/移除

| 项 | 版本 | 说明 |
| --- | --- | --- |
| 旧键盘 schema（`'` 逗号、长按数组、3 行 rows 自动功能键等） | v3.0.0 破坏性替换 | 旧配置需迁移（Q-18） |
| `style` PC 字段（font_size/candidate_count/show_code_hint/horizontal） | v2.4.0 基座移除；Android 不解析 | 文档 PC-only 保留说明（Q-02） |
| `wubi_radicals` | v2.4.0 移除 | 02-version-anchors |
| `style.key_font` 等旧字体别名 | 遗留无效 | 用 `keyboard.fonts`（Q-03） |
| `keyboard.colors.keyboard_bg_color(_dark)` / `candidate_bar_bg_color(_dark)` | 解析器忽略 | 用 color_schemes 背景（Q-27） |
| `candidate_bar_bg_color` 字段 | 解析但渲染未单独使用 | 候选栏背景透明用键盘整体背景（Q-27/Q-33） |

## 2. 版本 → 特性汇总（新增/关键变化）

| 版本 | 新增/变化特性（Feature IDs） | 备注 |
| --- | --- | --- |
| 2.4.0 | `config.base-schema`、`theme.color-schemes`、`keyboard.colors`、`keyboard.shadow` | 旧 style PC 字段/`wubi_radicals` 移除 |
| 2.4.2 | `meta.version-constraint` | metadata 取代 customization |
| 2.5.0 | `layout.sections`、`keyboard.button-layout`、`theme.dynamic-color`（快照确认） | button_layout beta10 首发 |
| 2.5.2 | `layout.rows` | — |
| 2.6.0 | `theme.background-types` | 主题大扩容 +235 路径 |
| 2.8.0 | `keyboard.fonts`、`keyboard.spacing-overrides`、`t9.config`、`config.field-fallback` | 字段级 fallback 初版 |
| 2.8.2 | `layout.merged-groups`、`stroke.config` | qwerty_14/17/18 |
| 2.8.6 | `layout.schemas-binding`、`handwriting.config` | — |
| 3.0.0 | `layout.new-schema-v3`、`gesture.schema-v3`、`gesture.actions-presets`、`action.registry` | 破坏性新 schema |
| 3.1.0 | `layout.section-type` | — |
| 3.2.0 | `layout.panels-config`、`panel.number-common-symbols`、`layout.tablet-variants`、`nonvisual.correction-schemas` | 基座 +267 路径 |
| 3.2.1 | `gesture.long-press-direct` | — |
| 3.3.0 | `layout.row-align-columns` | — |
| 3.4.1 | `config.field-fallback`（语义变更）、`theme.special-key-dark-colors` | 合并语义定型 |
| 3.5.0 | `key.appearance-override`、`key.theme-color-tokens`、`nonvisual.fuzzy-pinyin` | — |
| 3.5.1 | `layout.merged-section-functions` | — |
| 3.6.0 | `glass.key-alpha-rim`、`glass.background`、`layout.numbers-pad` | — |
| 3.7.0 | `key.text-color-override`、`key.scope-panels-t9-stroke-handwriting`、`t9.appearance`、`stroke.appearance` | 手写外观并入 `handwriting.config`（3.7.0 变更） |
| 3.7.1 / 3.7.2 | 无新特性 | 基座无变化 |
| 3.6.1（非 tag） | 无新配置特性 | 模板 `>=3.6.1` 兼容处理：近似 3.6.0 基座 |
| 3.7.3-dev.b9e7b678（未发版快照） | `key.sound` | fixtures 当前基线 HEAD |

## 3. 模板 × 版本兼容初稿（15 模板）

| 模板 | app_version | 满足的最低目录版本 | 不满足时的提示/处理 |
| --- | --- | --- | --- |
| adcd | `>=3.4.0` | 3.4.0 | 选 <3.4.0 时提示需升级 |
| colorful | 无 | 任意（按最新/选定） | 使用的按键级外观/面板/T9 配色特性需 ≥3.5.0/3.7.0（由路径推导提示） |
| comma_period | `>=3.0.0` | 3.0.0 | — |
| fcitx5 | `>=3.0.0` | 3.0.0 | — |
| flypy | `>=2.4.2` | 2.4.2 | 实际用到 compact 等 v2.5 特性，路径推导补充提示 |
| gboard | `>=3.5.0` | 3.5.0 | — |
| liquidglass | `>=3.6.1` | 3.6.1（非 tag，按 3.6.0 基座近似） | 提示 3.6.1 无 tag 近似 |
| liquidglass-round | `>=3.6.1` | 同上 | 同上 |
| msdouble | `>=2.5.0` | 2.5.0 | — |
| no_bubble | 无 | 任意 | 按键级外观/气泡控制需对应版本（路径推导） |
| number_rows | `>=3.0.0` | 3.0.0 | — |
| piano | 无 | 任意 | 使用 `sound` 需 3.7.3-dev/未来稳定版；按键级外观需 3.5.0 |
| sougou | `>=3.5.0` | 3.5.0 | — |
| wetype | `>=3.5.0` | 3.5.0 | — |
| wubi_compact | `>=2.4.2` | 2.4.2 | compact 特性需 ≥2.5.0（路径推导提示） |

## 4. 落地清单（阶段 1.2）

- [x] 初稿完成（本文档 + `version-model.md` §2/§3）
- [ ] 转 `crates/xime-versions/catalog/versions.toml`（29 条：25 快照 + 3.6.1 + 3.7.3-dev 快照 + 3.7.2/patch 版本说明）
- [ ] 转 `crates/xime-versions/catalog/features.toml`（上述全部 Feature 条目；确保 introduced_in 均存在）
- [ ] 基座字段全覆盖映射（`always` 清单 + Feature path_patterns 校验）
- [ ] 模板兼容计算与测试（15 模板 × 4 目标版本样例）
