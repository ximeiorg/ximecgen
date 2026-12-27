# Xime 配置规格（config-spec）

> 状态：阶段 0.2 完成（源码逐行核对 Xime `b9e7b678` ≈ v3.7.2；对照官方 v2/v1 配置文档；2026-12-25 跟进 `eca73d57` 工作区：§1.2 候选栏底色、§1.4 键帽背景图、§2.4 `icon`、§3 `candidate_bar_icons`/`style.inherit_default_color_schemes`）。
> 权威依据：`fixtures/xime/base/xime.yaml`、`KeysConfigHelper.kt`、`KeyBinding.kt`、`GestureAction.kt`、`KeyActionRegistry.kt`、`ui/keyboard/*`、`ui/theme/*`。
> 配套文档：合并规则 `config-merge-rules.md`；手势 `gesture-model.md`；动作 `action-registry.md`；几何 `layout-geometry.md`；配色 `theme-color-rules.md`；字体 `font-policy.md`；怪癖 `config-quirks.md`；版本 `version-model.md`。
> 约定：未标默认值 = 无内置默认/仅透传；`平台` 列：A=Android Xime 有效，PC=桌面 Xime 文档标注 PC-only，—=非视觉/保留字段；版本锚点以 `docs/research/03-version-feature-matrix.md` 与 `version-model.md` 为准。

## 0. 顶层结构

| 路径 | 类型 | 默认 | 合并语义 | 平台 | 引入版本 | 视觉/交互映射 | 源码定位 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `metadata.app_name` | string | — | 字段级回退 | — | v2.4.2 | 展示/来源 | `MetadataConfig`、`mergeMetadata` |
| `metadata.app_version` | string | — | 字段级回退 | — | v2.4.2 | 版本约束校验，**不满足仅日志警告**（简单比较支持 `>= <= > < ^ ~`；无操作符直接 true） | `checkVersionConstraint`（KeysConfigHelper.kt:1360 附近） |
| `metadata.platform` | string | — | 字段级回退 | — | v2.4.2 | 文档枚举 `android/windows/linux`；本解析器不据此分支 | `MetadataConfig` |
| `metadata.config_version` | int | — | 字段级回退 | — | v2.4.2 | 配置版本（当前 1），运行时未校验 | 同上 |
| `metadata.generator` / `modified_time` | string | — | 字段级回退 | — | v2.4.2 | 元信息，导出建议维护 | 同上 |
| `xime_index.base_urls` | list<string> | `[https://index.ximei.me/]` | custom **非空整段替换**；空/缺省回退基座 | — | v2.4.0 | 市场下载端点，末尾建议 `/` | `XimeIndexConfig.resolvedBaseUrls`、`mergeXimeIndex` |
| `style.color_scheme` | string \| `{light,dark}` | 基座 `{light: lavender_purple, dark: slate_gray}` | light/dark 字段级回退 | A | 早期 | 选择明/暗主题；字符串 → `light=值, dark=null` | `ColorSchemeModeConfigSerializer`、`mergeColorSchemeMode` |
| `style.dark_mode` | `0`/`1`/`2` | 2 | 覆盖 | A | 早期 | 0 浅/1 深/2 跟随系统 | `StyleConfig`、`loadDefaultDarkMode` |
| `style.font_size` / `candidate_count` / `show_code_hint` / `horizontal` | 混合 | 示例 14/5/true/true | 不参与 Android 解析 | PC（Android 忽略） | 旧文档 | 文档标注仅 PC 生效；Android `StyleConfig` 无这些字段（kaml strict=false 丢弃） | v1/v2 文档；`StyleConfig` |
| `style.key_font` / `key_label_font` / `candidate_font` / `comment_font` | string | — | **未合并/未读取** | — | 旧字段 | 旧字体别名；实际字体读 `keyboard.fonts`（见 font-policy） | `StyleConfig`、`mergeStyle` |
| `color_schemes.<id>` | map | 基座内置 25+ 主题 | **按 id 字段级深合并**（见 §3） | A | v2.4.0（v2.6 扩容） | 主题配色/背景/动态色 | `ColorSchemeEntry`、`mergeColorSchemes` |
| `correction.schemas` | list<string> | 基座 `[wubi86, wubi86_pinyin, pinyin_simp]` | **并集追加**（基座 ∪ custom） | — | v3.x | 非视觉（邻键纠错方案白名单） | `parseTopLevelSchemasYamlText`、`correctionSchemas` |
| `fuzzy_pinyin.schemas` | list<string> | 基座 `[pinyin_simp, rime_ice, rime_frost]` | **并集追加** | — | v3.5.0 | 非视觉（模糊拼音方案白名单） | 同上（`fuzzyPinyinSchemas`） |

## 1. `keyboard` 全局段

### 1.1 `keyboard.actions` — 动作预设

| 路径 | 类型 | 默认 | 合并语义 | 说明/源码 |
| --- | --- | --- | --- | --- |
| `keyboard.actions.<name>` | KeyAction 对象/标量 | — | 基座预设表 + custom 预设表（同名 custom 覆盖）；**预设解析时 presets 为空，不能嵌套引用其他预设** | `parseKeyboardActionsYamlText`（KeysConfigHelper.kt:2333）：默认 action = `commit`（对象内写 `{use}` 也因 presets 为空 → 未知预设告警并返回空 KeyAction） |
| 引用方式：任意手势/长按项 `{ use: <name> }` | map | — | 解析期展开 | 未知预设：日志警告 + 空 `KeyAction`（无动作）；基座 keys 用基座 presets 解析，custom keys 用「基座+custom」presets 解析（KeysConfigHelper.kt:1405-1432） |

预设字段：`label`（字符串/数组）、`action`、`value`、`icon`、`display`、`bubble`、`composition`（同 KeyAction 解析，见 gesture-model §2）。

### 1.2 `keyboard.colors`

| 字段 | 类型 | 默认（代码兜底） | 合并 | 说明/源码 |
| --- | --- | --- | --- | --- |
| `kb_colors.key_bg_color` / `key_bg_color_dark` | hex | `0xFFFFFF` / `0x4A4A4A` | 字段级 custom→base→代码 | 普通键底色（支持 alpha） |
| `keyboard.colors.special_key_bg_color` / `special_key_bg_color_dark` | hex? | null | 字段级 | null 时回退主题 special（`specialKeyLight/Dark`） |
| `keyboard.colors.key_text_color` / `key_text_color_dark` | hex | `0x202124` / `0xE8EAED` | 字段级 | 按键文字色 |
| `keyboard.colors.candidate_text_color` / `candidate_text_color_dark` | hex | `0x1A73E8` / `0x8AB4F8` | 字段级 | 候选文字色 |
| `keyboard.colors.keyboard_bg_color` / `keyboard_bg_color_dark` | hex | 兜底 `0xE3E4E8` / `0x202020` 常量 | **Android 解析器不读取**（背景由 `color_schemes.keyboard_background` 接管） | `KeyboardColorsConfig` 无字段；常量 `FALLBACK_BG_LIGHT/DARK` |
| `keyboard.colors.candidate_bar_bg_color` / `_dark` | hex? | null（透明） | 字段级 | **3.7.3-dev.eca73d57 起生效**（afb2dd43）：候选栏底色三级回退（scheme → 此处 → 透明）；scheme 无字段回退全局（Q-27/Q-33） |

源码：`KeyboardColorsConfig`、`mergeColorsConfigs`（KeysConfigHelper.kt:1442）、`parseKeyboardColorsYamlText`（:1455）。

### 1.3 `keyboard.background`（v3.6.0+，内部类 `KeyboardGlassConfig`）

| 字段 | 类型 | 默认 | 范围 | 说明/源码 |
| --- | --- | --- | --- | --- |
| `background.alpha` | int | 100 | 10–100 | 底板最终不透明度%（亮色）；clamp；对纯色/渐变/图片底一律生效 |
| `background.alpha_dark` | int | 同 alpha | 10–100 | 暗色底板不透明度；缺省沿用亮色 alpha |
| `background.blur_radius` | int | 0 | 0–150 | 系统窗口模糊半径（px）；Android 12+ 且系统允许才生效；多数 ROM 输入法窗口实际不模糊 |
| `background.corner_radius` | int | 0 | 0–96 | 键盘顶部两角圆角（dp）；底部贴屏幕边不做圆角 |

源码：`KeyboardGlassConfig`/`GlassBackgroundConfig`、`parseKeyboardGlassYamlText`（:1555）、`mergeGlassConfigs`（:1522）；注意 Kotlin 注释写 `keyboard.glass`，实际解析 `keyboard.background`（quirk #7）。玻璃态判定：`key.alpha < 100 || key.alpha_dark < 100`（`glassKeysEnabled`）。

### 1.4 `keyboard.key`

| 字段 | 类型 | 默认 | 说明/源码 |
| --- | --- | --- | --- |
| `key.corner_radius` | int | 8（若未配置：回退同层 `shadow.shape_radius`；再缺省 8） | 键圆角 dp；按键盘覆盖见下；平板未覆盖时 max(global,14) |
| `key.spacing_x` / `key.spacing_y` | float | null（各布局自身默认：QWERTY 2/4.25、面板 4/2 等） | 键面内衬（视觉间距 = 2×）；平板 QWERTY 固定 4/6 忽略此项 |
| `key.alpha` / `key.alpha_dark` | int | 100（dark 沿用 alpha） | 键帽不透明度上限%（10–100）；只压低不抬高；暗色半透明键帽按底板 alpha 等比压低 |
| `key.rim` | float | 0 | 0–1；玻璃态高光边强度；上下两条边亮、左右中段归零 |
| `key.background_image` / `background_image_dark` / `background_image_special` / `background_image_special_dark` | string? | null（纯色键帽） | **3.7.3-dev.eca73d57 起**：键帽九宫格背景图（`.9.png`，路径规则同主题图片）；先铺纯色键帽底再叠图，透明区露出底色（保留按键级配色），固定角 1:1 最近邻；按压叠黑 0.18/高亮 0.12；`_dark` 未配置回退 `background_image`；`_special(_dark)` 为功能键变体（`FUNCTION_KEY_IDS`/T9 集），未配置回退普通源（`FunctionKeyCell` 接线，Q-37）；方案级 `key_background`(image) 优先于全局（ximecgen 超集语义） |
| `key.<keyboard>.corner_radius` / `spacing_x` / `spacing_y` | 覆盖对象 | null | `<keyboard>`：`qwerty`/`t9`/`number`/`stroke`/`symbol`（`handwriting` 圆角也被 `keyCornerRadiusFor` 识别）；字段级 custom→base 合并 |
| `key.<keyboard>_tablet.*` | 覆盖对象 | null | 仅平板加载时生效：`applyTabletKeyOverrides` 用 tablet 条目**整体替换**同名基础条目（实际非字段合并） |

源码：`KeyboardKeyConfig`、`mergeKeyConfigs`（:1652）、`mergeSpacingOverrides`（:1661）、`applyTabletKeyOverrides`（:1641）、`parseKeyboardKeyYamlPartial`（:1698）；`keyCornerRadiusFor`/`spacingFor`（KeyboardLayout.kt、KeysConfigHelper.kt:195）。

### 1.5 `keyboard.shadow`

| 字段 | 类型 | 默认 | 说明/源码 |
| --- | --- | --- | --- |
| `shadow.enabled` | bool | true | 阴影开关；玻璃态强制关闭（`keyShadowEnabled`） |
| `shadow.elevation` | int | 1 | 阴影向下偏移 dp；基座写 `0.5` 但 `toIntOrNull()` 解析失败 → 回退 1（quirk #13） |
| `shadow.shape_radius` | int | 8 | 阴影圆角 dp；未写 `key.corner_radius` 时会被回退用作 key 圆角（quirk）；平板 max(shapeRadius,14) |

源码：`KeyboardShadowConfig`、`parseKeyboardShadowYamlText`（:1602）、`mergeShadowConfigs`（:1508）。

### 1.6 `keyboard.fonts`

| 字段 | 类型 | 默认/回退 | 说明/源码 |
| --- | --- | --- | --- |
| `fonts.key_font` | string | `""` → 系统默认字体 | 键帽主文案；null/空白 custom 清空有效（空串是显式值） |
| `fonts.key_label_font` | string | `""` → 内置 `ChaiPUA-0.2.7-snow.ttf` | 手势提示/气泡/字根标签；CJK 扩展区字根 |
| `fonts.candidate_font` | string | `""` → 系统默认 | 候选项 |
| `fonts.comment_font` | string | `""` → 系统默认 | 候选注释/拆分 |

合并：custom→built（builtIn 空白丢弃）→`""`；路径/回退见 `font-policy.md`；源码 `mergeFontConfigs`（:1871）、`parseKeyboardFontsYamlText`（:1882）、`AppFonts`（Fonts.kt）。

## 2. 键盘段（`keyboard.<section>`）通用模型

### 2.1 段级字段

| 字段 | 类型 | 默认 | 说明/源码 |
| --- | --- | --- | --- |
| `<section>.type` | `full`/`t9`/`stroke`/`handwriting`/`columns` | 按段名推断：`t9`/`stroke`/`handwriting` → 对应类型；其余 `full` | 显式 type 优先；custom 覆盖 builtIn；未知值告警并回退推断；`columns` 仅面板列布局语义（`number` 也由 layout.left/right 推断 columns） |
| `<section>.schemas` | list<string> | 内置绑定见 §2.2 | **并集追加**（builtIn 映射 + custom 映射，同一 schemaId custom 后写覆盖 section 归属；同一 YAML 内多 section 声明同 schema 后出现者生效）；未声明 scheme 一律默认全键盘 26 键 |
| `<section>.button_layout` | `standard`/`compact` | `standard` | 仅全键盘段（含合并键/自定义全键盘；`type: full`）支持；九键/笔画/手写不支持（固定 standard）。活动合并键段配置优先，未配置回退 `qwerty`（中文）/`qwerty_en`（英文）；英文态恒用 `qwerty_en` 的值；未知/空白值视为未配置 |
| `<section>.layout` | map | — | full: `rows`/`columns`/`row_align`（见 §2.3）；columns 面板: `left`/`rows`/`right`；T9: `left`/`rows`/`right`；笔画/手写无行布局 |
| `<section>.keys.<id>` | KeyBinding | 内置默认/空 | 手势 + 宽度 + 外观 + 声音（见 §2.4/gesture-model） |
| `<section>.side_symbols` | list<string> | T9: `[，,。,？,！]`；笔画: `[。,？,！,~]` | 整段替换（custom 非空覆盖，空视为未配置回退）；默认值 `DEFAULT_T9_SIDE_SYMBOLS` / `DEFAULT_STROKE_SIDE_SYMBOLS` |

段类型解析/绑定源码：`parseSectionTypesYamlText`（:2045）、`parseSchemaBindingsYamlText`（:2021）、`sectionKindOf`（:1008）、`setActiveKeyboardSchema`（:1090）、`resolveButtonLayout`（:1068）。

### 2.2 内置段与默认绑定

| section | type | 说明 | 内置 schemas / 默认内容 |
| --- | --- | --- | --- |
| `qwerty` | full | 中文 26 键 | 默认布局/手势/外观见 xime.yaml 588 行 |
| `qwerty_en` | full | 英文 26 键 | 基座 662 行（无长按变音/五笔下滑等差异） |
| `qwerty_tablet` | full | 平板中文整段替换 | 基座 737 行 |
| `qwerty_en_tablet` | full | 平板英文整段替换 | 基座 800 行 |
| `qwerty_14` | full | 合并键布局 | `schemas: [pinyin_14jian]`；基座 860 行 |
| `qwerty_17` | full | 合并键布局 | `schemas: [pinyin_17jian]`；基座 899 行 |
| `qwerty_18` | full | 合并键布局 | `schemas: [pinyin_18jian]`；基座 941 行 |
| `numbers_pad` | full（推断） | 大写数字方案专用（自定义段示例，4 行含单位行） | `schemas: [numbers]`；`row_align: stretch`；基座 989 行 |
| `t9` | t9 | 九键 | `schemas: [t9_pinyin, t9, wanxiang_t9, rime_frost_t9]`；基座 1027 行 |
| `stroke` | stroke | 笔画 | `schemas: [stroke]`；基座 1103 行 |
| `handwriting` | handwriting | 手写 | `schemas: [handwriting]`；基座 1138 行 |
| `number` | columns（layout.left/right 推断） | 数字面板 | 基座 1150 行；`number_tablet` 整段替换 |
| `common_symbols` | full | 常用符号面板（中英共用） | 基座 1171 行；`common_symbols_tablet` 整段替换 |

自定义段：任意段名 + `layout`/`keys`（+`schemas`/可选 `type`）即可生效；同一文件可并存多个全键盘布局、多份 `type: t9`/`stroke` 变体。源码：`mergedSectionForSchema` / `codeLayoutForSchema`。

### 2.3 `layout`（全键盘 full）

| 字段 | 类型 | 默认 | 说明/源码 |
| --- | --- | --- | --- |
| `layout.rows` | list<row> | 内置默认 4 行 | 数组行/对象行/标量行/合并键组，见 layout-geometry §2.1；**整段替换**（custom 写了 rows 不看 builtIn rows）；最多 5 行；缺行补齐见 quirk |
| `layout.columns` | int>0 | 首行键数 | 参考列数；仅 `uniform` 行宽计算用；无效/≤0 忽略 |
| `layout.row_align` | `uniform`/`stretch`（不区分大小写；trim） | `uniform` | 行级 `align` 可覆盖；含功能键的行恒铺满（见 layout-geometry §2.1） |
| 行对象 `align` / `width` | enum / float | null | 行级覆盖；`width` clamp 0..1 |

合并：`mergeRowsLayout`：rows/columns/row_align 三者**各自独立** custom→builtIn→默认（custom 只写 columns 不丢 builtIn rows）。源码：`mergeRowsLayout`（:1962）、`parseKeyboardRowsYamlText`（:2184）、`parseKeyboardColumnsYamlText`（:2196）、`parseKeyboardRowAlignYamlText`（:2207）。

### 2.4 `keys.<id>`（KeyBinding）

字段全集：`tap` / `double_tap` / `long_press` / `swipe_up` / `swipe_down` / `swipe_left` / `swipe_right` / `width` / `corner_radius` / `background` / `background_dark` / `text_color` / `text_color_dark` / `sound` / `icon`。

- 手势结构/默认动作/告警见 `docs/gesture-model.md`；`width` 默认/权重见 layout-geometry §2.1；外观语义见 theme-color-rules §5。
- `sound`：string?；内置名 / `none` / 相对 `rime/` 路径；null = 沿用旧内置兜底；解析 trim 非空；`collectSoundRefs` 收集所有段引用供预加载；仅外观+声音覆盖保留原手势（`isStyleOnlyOverride` 含 sound）。
- `icon`：string?；**3.7.3-dev.eca73d57 新增**——键面图标（相对 `rime/` 的单色 SVG/PNG/WebP 路径）；null = 沿用内置图标；仅写 icon 属外观覆盖（`hasStyleOverride` 含 icon），保留该键原有手势；适用于 shift/delete/earth、数字面板 back/emoji/delete、常用符号面板 delete、九键 earth/delete/clear 等图标键（Q-35）。
- 合并：style-only（7 槽位 + width 全 null，且至少一个外观/声音字段非 null）→ 保留 base 手势/宽度，只覆盖外观/声音；否则**整键替换**（未写字段变成 null，渲染回退代码默认，而非 base 值）。源码：`isStyleOnlyOverride` / `mergeKeyBinding`（KeyBinding.kt:87-120）、`parseKeyBinding`（KeysConfigHelper.kt:254）。

### 2.5 功能键 id 与默认宽度/行为

| 类别 | id | 默认宽度/说明 |
| --- | --- | --- |
| 全键盘功能键（`FUNCTION_KEY_IDS`） | `shift delete enter space mode_change symbol emoji earth voice comma cursor_left cursor_right tab caps shift_left shift_right back back_right number open_symbols space_bar space_key` | `shift/delete/shift_left/shift_right/caps=1.4`、`mode_change/enter=1.2`、`earth/comma=0.8`、`space=3`、其余 1；行为组件内置（见 layout-geometry §2.4）；`back/back_right/number/open_symbols/space_bar/space_key` 为面板专用 |
| T9 功能键（`T9_FUNCTION_KEY_IDS`） | `candidates symbol number space earth delete clear enter` | 行为内置不可改绑；宽度默认 `candidates=3`、`space=1.8`、`enter=2`、其余 1；可 `keys.<id>.width` 覆盖 |
| 面板内置功能键 | number：`back open_symbols space_bar delete emoji enter`；common_symbols：`back number open_symbols space_key delete enter` | 行为内置；`enter/delete` 支持配置动作覆盖（实际渲染 `PanelKeyCell` 对功能键走 FunctionKeyCell 内置；xime.yaml 中 number enter 配 `tap: send_rime value enter label 确定`、common_symbols enter 同，back 配置 label）；宽度默认 1，可 keys.width 覆盖 |
| 笔画功能键 | `symbol number space . delete clear enter` + 主键标签 id | 见 layout-geometry §6 |
| 手写 | 右侧 `"，" "。" "？" "！" delete`；底栏 `symbol number space ime_switch enter` | 见 layout-geometry §7 |
| 任意自定义键 | 其它 id | 无配置时：全键盘显示键名（小写转? 全键盘字母键显示 id；T9 自定义键含小写转大写）点按提交键名；T9 数字 `"0"~"9"` 为数字输入键 |

## 3. `color_schemes.<id>`

完整字段、BackgroundConfig、派生/兜底公式见 `docs/theme-color-rules.md` §2–§3。配置合并要点（`mergeColorSchemes`，KeysConfigHelper.kt:2479）：

- 基座主题表 + custom 新主题直接加入；
- 同名主题：自定义字段非 null 覆盖基座对应字段，`name` 为空串回退基座名，`dynamic_color` 取 OR；背景对象整体覆盖（不做对象内字段合并）；
- 无同名基座的新主题：`buildSchemeFromConfig` 用代码兜底值 + 全局 `keyboard.colors`；
- `primary_color` 缺失且 `keyboard_background.type == image` 时从图片提取种子色（theme-color-rules §3）；
- 方案级 `candidate_bar_bg_color(_dark)`（3.7.3-dev.eca73d57 起生效）：三级回退 scheme → `keyboard.colors` 同名字段 → 透明（Q-33）。

### 3.1 顶层段（`xime.custom.yaml`）

| 段 | 字段 | 说明/源码 |
| --- | --- | --- |
| `candidate_bar_icons` | `logo` / `logo_dark` / `logo_background`（bool，默认 false）/ `toolbar_icon_tint`（bool，默认 false=原图）/ `toolbar_icons` / `toolbar_icons_dark`（按按钮 id 的图标映射） | **3.7.3-dev.eca73d57 新增**（`xime.custom.yaml` 顶层，与 style/keyboard 平级）；资源路径规则同主题背景图（相对 `rime/`，支持 `rime/`、`/` 前缀；PNG/WebP/JPG/SVG）；logo 高 22dp 宽按比例最长 2.5 倍高（55dp）；加载失败回退内置图标；字段级合并（标量 custom 覆盖、图标映射按 id 合并）（Q-34）；`CandidateBarIconsConfig`、`mergeCandidateBarIcons`、`CandidateBarIcons.kt` |
| `style.inherit_default_color_schemes` | bool | 同上（style 段内字段，列此备查）：custom 声明 `color_schemes` 时主题设置是否同时保留内置默认配色（默认 false=只显示布局自带配色）；**工作区未提交**（Q-36）；`KeysConfigHelper.StyleConfig`、`KeyboardTheme.kt` |

## 4. 面板段（`number` / `common_symbols`）

| 字段 | 类型 | 默认/说明 | 源码 |
| --- | --- | --- | --- |
| `layout` | `columns`/`full` | number 默认 `type: columns`（layout 含 left/right）；common_symbols 默认 full（rows） | `parsePanelLayoutPartialYamlText`（:2078） |
| `layout.left` | list<键柱/单键> | 仅 columns；列项标量 = 单键，子数组 = 纵向键柱；`left.dropLast(1)` 为键柱区，最后一个单键为底部键（参与 back 换位） | `parsePanelColumnItems`（:2119） |
| `layout.rows` | list<list<id>> | columns 的中列数字区行 / full 的全部行 | `parseRowsNode` |
| `layout.right` | list<键柱/单键> | 仅 columns；每项取首元素渲染为纵向等分 | `parsePanelColumnItems` |
| `keys.<id>` | KeyBinding | 值键：tap 的 value/label 可覆盖（label 影响键面、value 提交值）；功能键：宽度/键面文本；enter/delete 等支持动作覆盖（面板渲染实现按组件：值键走 `PanelKeyCell` 用 tap.value 或 id；功能键走 `FunctionKeyCell`，`number`/`space_bar`/`space_key`/`back` 的 label/width 生效；详见 layout-geometry §4） | `parsePanelGesturesSection`（:2149） |

- **合并**：`layout` 按 left/rows/right **字段级 partial 合并**（custom 只写 right 不丢内置 rows/left）；存在 custom 平板前景时按 resolved section（`<section>_tablet`）优先，若内置无该变体才回退基础段；若变体只有 custom：default 解析回退基础段；**跨段按字段混拼防护**：内置 variant 缺失时整体回退基础段（`parsePanelLayoutSection` 注释）。
- 平板变体 `number_tablet` / `common_symbols_tablet`：整段替换；键间距查找名固定 `number` / `symbol`（不是 common_symbols）。
- 源码：`PanelLayoutConfig`、`mergePanelLayouts`（:2104）、`PANEL_SECTIONS = [number, common_symbols]`。

## 5. 九键 / 笔画 / 手写

### 5.1 `keyboard.t9`（type: t9）

| 字段 | 类型 | 默认 | 合并 | 说明 |
| --- | --- | --- | --- | --- |
| `layout.left` | list<string> | `[candidates, symbol]` | 整段替换（非空）；否则回退 builtIn 非空→默认 | 左列自上而下（candidates 为候选/符号面板占位） |
| `layout.rows` | list<list<id>> | `[[1,2,3],[4,5,6],[7,8,9],[number,space,earth]]` | 同上 | 主区行；支持合并键/标量行解析 |
| `layout.right` | list<string> | `[delete, clear, enter]` | 同上 | 右列自上而下 |
| `side_symbols` | list<string> | `[，,。,？,！]` | 整段替换（非空） | ≤4 等分高度；>4 固定 32dp（compact 26dp）滚动 |
| `keys.<id>` | KeyBinding | 数字 1-9 键面/长按默认（见 layout-geometry §5）；上滑提交键面数字；space 上滑 0 | 键级 style-only/整体替换 | 支持背景/文字色；不支持按键圆角；`button_layout` 不支持 |

### 5.2 `keyboard.stroke`（type: stroke）

| 字段 | 类型 | 默认 | 合并 | 说明 |
| --- | --- | --- | --- | --- |
| `side_symbols` | list<string> | `[。,？,！,~]` | 整段替换（非空） | ≤4 等分；>4 固定 32/26dp 滚动；`keys.side_symbols` 可设整块面板外观 |
| `keys.<id>` | KeyBinding | 主键 id 标签（`一/丨/丿/丶/乛/*/分词/，/英`，`分词/英` 随语言）；默认上滑数字 1-9，空格上滑 0；tap bubble:false | 键级 style-only/整键替换 | 支持背景/文字色（含 `_dark`）；不支持按键圆角；功能键 `symbol/number/space/./delete/clear/enter` 组件内置 |

### 5.3 `keyboard.handwriting`（type: handwriting）

- 仅 `schemas` + `keys`（按键级完整外观：corner_radius/background/background_dark/text_color/text_color_dark）。
- 键 id：右侧标点列 `"，"`、`"。"`、`"？"`、`"！"`、`delete`；底栏 `symbol`、`number`、`space`、`ime_switch`、`enter`。
- 未配置沿用代码默认（见 layout-geometry §7）。

## 6. 面板/T9/笔画/手写外观作用范围（v3.7.0+）

| 键盘 | corner_radius | background(_dark) | text_color(_dark) | 备注 |
| --- | --- | --- | --- | --- |
| 全键盘（qwerty/qwerty_en/tablet/合并键/自定义 full/numbers_pad） | ✓ | ✓ | ✓ | style-only 保留手势 |
| 数字 / 常用符号面板 | ✓ | ✓ | ✓ | 值键与功能键均支持 |
| 手写 | ✓ | ✓ | ✓ | 右列/底栏全部按钮 |
| T9 | ✗（沿用 keyboard.key） | ✓ | ✓ | 含 candidates 面板、数字/自定义/功能键 |
| 笔画 | ✗（沿用 keyboard.key） | ✓ | ✓ | 含主键/功能键/`side_symbols` 整块面板 |

## 7. 校验规则汇总（config-core 目标）

- **结构**：类型不匹配告警/忽略（遵循源码容错：多数解析失败字段忽略并回退，不崩）；未知字段保留（文档层）但解析时忽略。
- **版本**：`metadata.app_version` 不满足 → 警告（不阻塞）；目标版本能力集不支持的字段/字段版本 → 版本兼容警告/提示（见 version-model）。
- **手势**：未知 action/命令/预设/手势字段告警；long_press 数组简写告警失效；long_press values>10 截断告警；display 仅 bubble；项无 label/value 丢弃告警；多项 bubble:false 告警；double_tap 非 shift 提示；`width<=0` 忽略提示。
- **动作/命令**：闭集见 `docs/action-registry.md`（27 动作 + 9 命令）；未知降级无操作。
- **布局**：rows>5 截断；row width clamp 0..1；columns<=0 忽略；空 row 忽略；合并键 id 拼接；T9/笔画不支持 corner_radius（提示）；`button_layout` 只在 full 段（其它段提示忽略）。
- **颜色**：hex 解析失败忽略并回退；`key_bg_color` 等 ≤0xFFFFFF 补 FF；背景 gradient 不足 2 色标回退；angle 任意整数；overlay_alpha 渲染时 clamp 0..1；alpha/alpha_dark clamp 10..100；blur 0..150；key corner_radius 0..96。
- **资源引用**：背景图片 `src(_dark)` 相对路径解析与存在性/越界检查；字体路径；`.xly` 归档安全（阶段 3）；sound 路径/名称。
- **平台**：PC-only `style` 字段在 Android 配置中保留并提示平台语义；动态配色/窗口模糊标注预览近似。

## 8. 源码定位总索引

- 数据类/解析/合并：`settings/KeysConfigHelper.kt`、`settings/KeyBinding.kt`、`keyboard/GestureAction.kt`、`keyboard/KeyActionRegistry.kt`。
- 渲染几何：`ui/keyboard/KeyboardLayout.kt`、`PanelKeyboardLayout.kt`、`T9KeyboardLayout.kt`、`StrokeKeyboardLayout.kt`、`HandwritingKeyboardLayout.kt`、`KeyButton.kt`、`SwipeBubble.kt`、`CandidateBar.kt`、`KeyboardView.kt`、`KeyboardLayoutScreen.kt`、`icons/IconButtonMetrics.kt`。
- 主题：`ui/theme/KeyboardTheme.kt`、`KeyboardBackground.kt`、`KeyboardGlass.kt`、`GlassRim.kt`、`DynamicThemes.kt`、`ui/keyboard/KeyStyle.kt`。
- 字体：`ui/keyboard/Fonts.kt`。
- 设备/高度：`ui/Adaptive.kt`、`settings/SettingsPreferences.kt`、`service/XimeInputMethodService.kt`、`ui/keyboard/KeyboardHostFit.kt`。
- 基座：`fixtures/xime/base/xime.yaml`（SHA-256 见 `fixtures/xime/SOURCE.json`）。
