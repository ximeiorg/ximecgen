# Xime 配置项覆盖盘点（对照文档与 Xime 源码）

> 对照对象：
> - 文档：`https://ime.ximei.me/features/keyboard-config-v2.html`（新版）、`.../keyboard-config.html`（旧版）
> - 源码/基座：`Xime/app/src/main/assets/xime.yaml`、`KeysConfigHelper.kt`、`KeyBinding.kt`、`KeyActionRegistry.kt`、`GestureAction.kt`、`docs/config_examples/*`
> - 结论：**旧计划只覆盖了大部分「布局/按键」主路径，并未覆盖全部配置项**；以下为完整盘点与已发现的缺口。
> - **阶段 0.2 已完成**：详细字段/默认值/合并/几何/配色/字体/怪癖/测试矩阵已转入 `docs/config-spec.md`、`docs/config-merge-rules.md`、`docs/layout-geometry.md`、`docs/theme-color-rules.md`、`docs/font-policy.md`、`docs/config-quirks.md`、`docs/parity-matrix.md`（源码基线 Xime `b9e7b678` ≈ v3.7.2；2026-12-25 跟进 `eca73d57` 工作区：候选栏底色/图标、keys icon、键帽背景图、inherit_default_color_schemes）。

## 0. 已发现的关键遗漏/修正（需回写计划）

1. **`keyboard.actions` 动作预设 + `{ use: 名称 }` 引用**：旧计划完全未列，需在合并/Resolved/编辑器/预览中支持（预设解析、未知预设告警、手势/长按项引用）。
2. **`keyboard.<section>.type` 段类型声明**：`full` / `t9` / `stroke` / `handwriting` / `columns`；未声明时按保留段名推断（`t9`/`stroke`/`handwriting` 为代码布局，其余全键盘）。支持任意自定义段名、多个九键/笔画变体并存。
3. **自定义 keyboard section + `schemas` 绑定**：任意段名（如 `qwerty_30`、`t9_compact`）通过 `layout.rows`/`keys`/`schemas` 生效；**`schemas` 是追加/并集语义（不是整段替换）**——旧计划把 `schemas` 误归入「列表整段替换」，必须修正。只有 `layout.rows` / 面板 `layout` / t9 `layout` / `side_symbols` / `base_urls` 等是整段替换。
4. **数字 / 常用符号面板的完整布局配置**（v3.2.0+）：
   - `number`：`type: columns`，`layout.left`（支持纵向键柱子数组，首尾键自动合并圆角、柱内无间隙）/ `layout.rows` / `layout.right`；三列宽度比例固定 0.8 / 3.4 / 0.8（不受 keys.width 影响）；功能键 `back` / `open_symbols` / `space_bar` / `emoji` / `enter` / `delete` 等内置行为；`back` 默认图标、进入位置记忆由渲染层交换键位。
   - `common_symbols`：`type: full`，行布局；中英共用一套、默认中文形态（`＠＃…`，`@ , .` 半角）；功能键 `back` / `number` / `open_symbols` / `space_key` / `delete` / `enter` 内置；键间距沿 `keyboard.key.symbol`（段名 `common_symbols` 与渲染查找名 `symbol` 不同）。
   - 平板变体 `number_tablet` / `common_symbols_tablet` 整段替换；`back_right` 等新键。
5. **九键 `keyboard.t9` 完整配置**：`schemas`、`layout.left/rows/right`（三列）、`keys`（数字键 1-9 + 功能键 `candidates/symbol/number/space/earth/delete/clear/enter` + 自定义键；键面 `tap.label`、长按气泡、四向滑、宽度覆盖默认 candidates=3/space=1.8/enter=2）、`side_symbols`（≤4 等分、>4 滚动）、内置默认 `2=ABC…9=WXYZ` / 1=分词、数字键上滑直接输入键面数字、`candidates` 候选占位、按键级背景/文字色（`corner_radius` 不支持，沿用 keyboard.key）、不支持 `button_layout`。旧计划只有一句「T9 主布局」。
6. **笔画 `keyboard.stroke`**：`schemas`、`side_symbols`（>3 滚动，默认 `。？！~`）、`keys`（键 id 为键面标签 `一丨丿丶乛* 分词 ， 英`，其中 `分词`/`英` 随界面语言变化；功能键 `symbol/number/space/./delete/clear/enter`；默认上滑输入对应数字、tap bubble:false）；按键级背景/文字色 + `side_symbols` 整块面板配色；`corner_radius` 不生效。
7. **手写 `keyboard.handwriting`**：`schemas`；`keys` 支持完整按键级外观（`corner_radius/background/background_dark/text_color/text_color_dark`），右侧标点列 id `"，" "。" "？" "！" delete`、底栏 id `symbol/number/space/ime_switch/enter`。
8. **合并键布局 `qwerty_14/17/18`**：不止合并语法（`[[q,w],...]` → id `qw`），还有内置默认分组与默认手势规则（tap label=组字母/value=首字母、swipe_up 前 10 键输出 1-0、long_press 保留组内字母）；内置 `schemas` 绑定；任何自定义全键盘段都能用合并语法。
9. **`layout.rows` 细则**：最多 5 行、超过忽略；**少于 4 行时缺失行用内置默认补齐（如只写 3 行字母，第 4 行补默认控制行）**（与「rows 是唯一来源、漏写功能键不出现」的表述需以实际版本/代码行为为准，阶段 0 核对）；行对象支持 `keys` / `align` / `width`；`columns` / `row_align`（uniform/stretch）；数字行 `"1"~"0"` 键 id；标量行拆分与合并键组（现有实现已有）；`width <= 0` 忽略；横屏每行前后各取一半、奇数中间键重复出现。
10. **手势/显示细则缺口**：
    - `double_tap` 仅 `shift` 生效；其余键写 `double_tap` 不生效（需校验提示）。
    - `long_press` 新版统一 `{ display?, values: [...] }`（旧版数组简写不兼容）；`values` 最多前 10 项；`display` 仅支持 `bubble`（写 `key`/`both` 按 bubble 处理并告警）；但源码也兼容直写单动作字段（`action/value/label/icon/use`，等价单元素列表）`bubble: false` 时不弹气泡直接执行；`label` 支持字符串或数组（多行）；`icon` 字段。
    - 字符串简写按槽位默认动作（tap=send_rime；swipe/long_press/double_tap=commit）——需在预览/校验中区分。
    - `display` 与 `bubble` 完全独立；`display` 支持 `key/bubble/both`；`bubble` 默认 true。
    - `swipe_left/right` 未配置时横向滑动默认移动光标；某键配置后该键上的横向滑动由按键接管（边缘键朝屏幕外可能被系统返回手势抢占，需在文档/预览提示）。
    - `width` 适用于任意键（含字母/功能键），只改占比不显示成文字。
    - 长按/手势动作里 `use` 预设引用。
11. **动作/命令全集**（文档与源码有差异，以 `GestureAction.kt` / `KeyActionRegistry.kt` 校验）：
    - `action`：`commit`、`send_rime`、`command`、`select_all`、`copy`、`cut`、`paste`、`line_start`、`line_end`、`cursor_left`、`cursor_right`、`tab`、`undo`、`none`、`repeat`、`switch_route`（`emoji`/`symbol`/`clipboard`）、`toggle_ascii`、`cycle_schema`、`delete`、`toggle_symbols`、`toggle_shift`、`voice`、`enter`、`newline`、`space`、`select_candidate`（1 起，越界退化空格）、`clear_all`、`undo_clear`、`repeat_space`（value 次数，默认 5）；源码另有内部 `commit_literal_digit`。
    - `command`：`clear_composition`、`show_ime_picker`、`mode_change`、`mode_change_number`、`mode_change_common_symbol`、`shift_single`、`shift_caps`、`emoji`、`symbol`（需从 `KeyActionRegistry` 命令表最终核对，文档未列全/存在旧写法差异）。
12. **颜色/主题字段缺口**：
    - `color_schemes.<id>` 除 13 组常规颜色外，源码还有 `keyboard_background`、**`key_background`**、**`candidate_bar_background`**（同一 `BackgroundConfig` 结构：solid/gradient/image/**overlay_alpha(_dark)**/`angle`/`src(_dark)`/`fit` 等）。`key_bg_color/special_key_bg_color/candidate_bar_bg_color/keyboard_bg_color` 有亮/暗变体；`candidate_selected_text_color(_dark)`、`candidate_selected_bg_color(_dark)`（支持 `0xAARRGGBB` 透明度）；`dynamic_color`（Material You；仅 Android 12+，需标注预览近似）。
    - 按键文字自动对比规则：显式 `text_color` 优先（暗色优先 `text_color_dark`，否则沿用 `text_color`）；未写时按背景亮度 `>0.5 → #202124` 否则 `#E8EAED`；特殊键无全局独立文字色，按特殊键背景亮度自动选择；只写 `text_color` 可只改前景；主题色记号支持 `accent/primary/special/key/keyboard` 且可带 `theme.` 前缀、大小写不敏感。
    - 按键级外观作用范围（v3.7.0+）：26 键/面板/手写支持圆角+背景+文字色；九键/笔画只支持背景+文字色（圆角沿用 keyboard.key）；仅外观字段覆盖保留原手势（style-only merge）。
    - 背景类型细节：gradient 至少 2 个色标、`angle` 0=左→右、90=下→上；image `fit` 六种取值；`src` 相对 `rime/`（用户目录优先，回退 assets）；`overlay_alpha(_dark)`。
13. **非视觉/全局配置缺口**：
    - 顶层 `correction.schemas`、`fuzzy_pinyin.schemas`（非视觉、列表并集/追加语义；编辑器需保留/可编辑/校验）。
    - `metadata` 全字段（`app_version` 不满足时仅警告不阻塞加载；`platform` 取值 android/windows/linux）。
    - `style` 还有 PC 端字段 `font_size`（文档写仅 PC 生效，旧 gboard 注释称 Android 死字段）、`candidate_count`、`show_code_hint`、`horizontal`；`style` 还存在旧字体字段别名（`key_font/key_label_font/candidate_font/comment_font`，源码 `StyleConfig` 有，需核对与 `keyboard.fonts` 的优先级/兼容）；`style.color_scheme` 支持字符串或 `{light, dark}`；`dark_mode` 0/1/2。
    - **`keyboard.background`**（v3.6.0+）：`alpha`（10–100）、`alpha_dark`（缺省沿用 alpha）、`blur_radius`（0–150）、`corner_radius`（0–96，仅顶部两角）；源码内部类名 `KeyboardGlassConfig`（注释写 `keyboard.glass`，实际解析 `keyboard.background`——怪癖需记录）。玻璃态（`key.alpha`/`alpha_dark` < 100）阴影一律不画；暗色键帽透明度自动补偿（只压低不抬高）。
    - `keyboard.key`：`corner_radius`、`spacing_x/y`、`alpha/alpha_dark`（10–100，只压低不抬高）、`rim`（0–1，显示为上下两条高光边，左右留空）、按键盘覆盖 `qwerty/t9/number/stroke/symbol`（及 `handwriting` 圆角）、`<名>_tablet` 合并覆盖；`spacingFor(keyboard)` 命中覆盖后忽略全局、`cornerRadiusFor(keyboard)` 回退全局；平板圆角下限 14dp 等代码行为。
    - `keyboard.shadow`：`enabled`、`elevation`（文档写默认 1，xime.yaml 写 0.5；源码默认 1），`shape_radius`（xime.yaml/源码有，文档表未列）；玻璃态禁用。
    - `keyboard.fonts`：`key_font`、`key_label_font`（默认回退内置 ChaiPUA 字体，支持 CJK 扩展区字根）、`candidate_font`、`comment_font`；路径规则：以 `/` 开头相对应用数据根目录、`rime/` 前缀相对数据根目录、含 `/` 相对 `rime/`、仅文件名相对 `rime/`；支持 `.ttf/.otf/.woff/.woff2`（导入到 `rime/fonts/`）；加载失败回退默认字体。
14. **版本锚点（写入版本/特性矩阵）**：
    - v2.5.0：配置文件/手势基础；v2.5.0-beta10：`button_layout`；v2.5.2：`layout.rows`；
    - v2.6.0：`keyboard_background`（solid/gradient/image）；v2.8.0：`keyboard.fonts`、`t9.side_symbols`；v2.8.4：合并键布局；v2.8.6：`schemas` 绑定；
    - v3.0+：新版键盘 schema（破坏性：逗号 `comma`、7 手势槽、`long_press` 统一写法、`display`/`bubble` 分离、功能键可配等）；v3.2.0：`number`/`common_symbols` 面板配置；v3.3.0：`row_align`/`columns`；v3.5.0：按键级外观（圆角/背景）；v3.6.0：`keyboard.background`（`keyboard.glass` 内部名）；v3.7.0：按键级文字色 + 面板/T9/笔画/手写按键配色；`Xime-layouts` gboard 要求 `>=3.5.0`。
    - 说明：版本号需在阶段 0 对照 git tag 精确核验（文档只给出部分版本号）；旧版文档 `keyboard-config.html` 仅作为历史/迁移参考，编辑器默认服务新版 schema，旧版本用能力门控提示不兼容。
15. **平台维度**：部分字段标注 Android-only（动态取色、窗口模糊实际行为）或 PC-only（`style` 候选栏字段）；版本目录除版本外还需记录 `platform` 能力差异（至少标注「Android 配置 / PC 端不生效」而不是误判为死字段）。

## 1. 顶层结构覆盖表

| 配置路径 | 覆盖内容 | 计划归属 | 状态 |
| --- | --- | --- | --- |
| `metadata.*` | 全部字段、版本约束仅警告语义、platform 取值 | config-core / 常规编辑器 | 需补齐 |
| `xime_index.base_urls` | 列表整段替换，空列表回退内置 | 常规编辑器 | 已列 |
| `style.color_scheme` / `dark_mode` | 字符串或 `{light,dark}`、0/1/2 | 常规/主题 | 需补对象形式 |
| `style.font_size` / `candidate_count` / `show_code_hint` / `horizontal` | PC-only 字段，保留/编辑/提示 | 常规 + 能力标注 | 遗漏 |
| `style.key_font` 等旧别名 | 与 `keyboard.fonts` 优先级核对 | config-spec / 怪癖 | 待核对 |
| `color_schemes.<id>` | name/primary_color/dynamic_color/全部颜色 + `_dark` + selected 变体 + keyboard/key/candidate_bar 三种 Background + 派生规则 | 主题配色 + 渲染核心 | 部分遗漏 |
| `correction.schemas` / `fuzzy_pinyin.schemas` | 并集追加、非视觉 | config-core / 常规或高级 | 遗漏 |
| `keyboard.actions` | 动作预设（label/action/value/icon/display 等）+ `{use}` | 配置核心 + 手势编辑器 | 完全遗漏 |

## 2. `keyboard` 全局段覆盖表

| 配置路径 | 覆盖内容 | 计划归属 | 状态 |
| --- | --- | --- | --- |
| `keyboard.colors` | 6 组亮/暗色（keyboard/key/special/candidate_bar/key_text/candidate_text） | 键盘外观 | 已列需细化 |
| `keyboard.background` | alpha/alpha_dark/blur_radius/corner_radius、范围、玻璃态与阴影关系、暗色补偿 | 键盘外观 + 共享渲染器 | 需细化（含 KeyboardGlassConfig 怪癖） |
| `keyboard.key` | corner_radius/spacing_x/y/alpha/alpha_dark/rim/按键盘覆盖/`_tablet` 覆盖、只压低不抬高、平板圆角规则 | 键盘外观 + 布局核心 | 需补齐 alpha/rim/手写圆角等 |
| `keyboard.shadow` | enabled/elevation/shape_radius、默认值差异、玻璃态禁用 | 键盘外观 + 渲染 | 需补 shape_radius |
| `keyboard.fonts` | 四个字体、查找规则、默认 ChaiPUA、格式/失败回退 | 字体管理 + 渲染 | 需补查找规则/ChaiPUA |

## 3. 键盘 section 覆盖表

| section / 能力 | 覆盖内容 | 状态 |
| --- | --- | --- |
| `type` / 自定义段名 / `schemas` 绑定 | 5 种类型、推断规则、任意段名、多个变体、schemas 并集追加 | 遗漏（需新任务） |
| `qwerty` / `qwerty_en` | button_layout、layout.rows（最大 5 行/对象行/合并键/columns/row_align）、keys 全部手势/宽度/外观覆盖/动作预设、数字行 | 部分覆盖 |
| `qwerty_tablet` / `qwerty_en_tablet` | 整段替换、内置默认、keys 不继承基础段 | 已列需细化 |
| `qwerty_14/17/18` + 自定义合并键 | 合并语法、内置默认分组与手势规则、schemas 绑定、自定义覆盖 | 需补全 |
| `number` | columns 布局（left 键柱/rows/right）、固定列宽比例、功能键 id、enter/delete 动作覆盖、平板 `number_tablet` | 遗漏细节 |
| `common_symbols` | full 行布局、功能键 id、中文形态符号/半角例外、key.symbol 间距怪癖、`common_symbols_tablet` | 需补齐 |
| `t9` | 三列 layout、keys 数字/功能/自定义键、side_symbols、内置默认、外观限制、button_layout 不支持 | 遗漏 |
| `stroke` | keys 标签 id/locale 差异、side_symbols、功能键、默认手势、外观范围、button_layout 不支持 | 遗漏 |
| `handwriting` | schemas、keys 右侧标点列/底栏 id、完整按键外观 | 遗漏 |
| 旧版 schema 兼容 | `'` 逗号、旧 long_press 数组、3 行 rows 等 | 版本门控/迁移提示 |

## 4. 手势/动作覆盖表

| 项 | 覆盖内容 | 状态 |
| --- | --- | --- |
| 槽位 | tap/double_tap(仅 shift)/long_press/swipe_up/down/left/right | 已列需补约束 |
| 取值格式 | 字符串简写默认动作、对象字段（label 字符串/数组、action、value、display、bubble、icon）、`{use}` 预设 | 需补全 |
| long_press | `{display?, values}`、最多 10 项、display 仅 bubble 告警、直写单动作兼容、item 可带 label/action/value | 需补全 |
| display/bubble | 独立语义、key/bubble/both、bubble 默认 true、长按仅 bubble | 已列需细化 |
| width | 任意键、默认宽度表、<=0 忽略、T9 功能键默认宽度、面板固定比例 | 已列需细化 |
| 动作/命令 | 完整 `GestureAction` 列表 + `command` 全集 + 未知动作告警降级 | 需建立权威表 |
| 特殊约束 | 左右滑接管/光标、边缘键系统返回手势、双击仅 shift、shift 长按不支持 | 需记录 |

## 5. 阶段 0 必须产出的权威文件

- `docs/config-spec.md`：按上述覆盖表逐字段写类型/默认值/合并/版本/平台/作用范围/源码定位。
- `docs/config-quirks.md`：`schemas` 追加 vs 整段替换、`common_symbols`→`symbol`、`keyboard.glass`/`background`、shadow 默认值 0.5 vs 1、`style.font_size` 平台语义、`long_press` 兼容、T9 引号 Y/N、初始 3 行补齐规则等。
- `docs/version-model.md`：把 §0.14 版本锚点与 Breaking schema（v3.0+）写入特性矩阵，增加 platform 维度。

## 6. 对原计划的主要修正

1. 合并规则：`schemas` 为并集追加（`correction`/`fuzzy_pinyin` 同样并集），不要归为整段替换；`layout.rows`/面板 layout/t9 layout/side_symbols/base_urls 才是整段替换；`actions` 预设按键级合并；旧版 breaking schema 需要版本门控。
2. 预览覆盖范围 P0/P1 需扩展到：actions 预设与完整动作/命令集、面板 columns/full 布局、T9/stroke/handwriting 配置与外观、自定义 section/type、合并键布局、颜色方案的三种 Background 与 selected 变体、keyboard.background（玻璃）、字体路径规则、非视觉顶层字段（correction/fuzzy）。
3. 版本模型需增加「Schema 代际（旧版 vs 新版破坏性变更）」与 platform 维度；版本锚点用文档版本号做初始值，阶段 0 用 git tag 核验。

## 7. 增量补录（2026-12-26，Xime 适配轮 `59890e48` / layouts `7712351`）

上表为阶段 0.2 口径；本轮新覆盖/接渲染的字段与语义：

| 配置路径 | 覆盖内容 | 状态 |
| --- | --- | --- |
| `candidate_bar_icons`（顶层段） | logo/logo_dark/logo_background/toolbar_icon_tint/toolbar_icons(_dark)；字段级合并；空闲态 18 工具栏 id 全映射；logo 55×22 槽；tint 载体 `Fill::Image.tint`；缺图内置占位（Q-34） | 已实现（core 15 + render 3 测试） |
| `keyboard.key.background_image(_dark\|_special\|_special_dark)` | 键帽九宫格（引导线/填充蒙版/阴影蒙版/最近邻）；功能键 special 变体；scheme `key_background`(image) 优先；缺图回退纯色（Q-37） | 已实现（`nine_patch.rs` + q37 测试 ×2） |
| `keys.<id>.icon` | 图标键 src 接线（rows/t9/columns）+ 文本键图标覆盖（app `customKeyIcon`）+ T9 数字键 26dp 角标消失 + 空格键 customArt FillBounds 无 tint（qwerty/T9）（Q-35） | 已实现 |
| `color_schemes.<id>.key_background` / `candidate_bar_background` | image/solid/gradient 三型消费（key_background 仅 image 型进键帽管线；candidate_bar_background 对象 > token > 透明，Q-27 超集语义） | 已实现 |
| `style.inherit_default_color_schemes` | 建模 + merge + 校验（Q-36；主题设置列表语义，预览无消费者） | 已实现（解析层） |
| `keys.<id>.sound` | 建模/校验/资源对账（piano 33 文件存在）；**渲染/预览未接**（P2-01） | 解析已实现 |

### 语料口径备注（corpus_test 对账）

- 模板库 27 模板 557 条资源引用 0 缺失；`app_version >= 3.8.0` 白名单：goat/jelly/pudding/snow。
- sougou scheme id 拼写 `sogou`（上游原样）；no_bubble resolve 层 `bubble:false` 295 处（文档口径 184）；newyear 无 per-key icon；`inherit_default_color_schemes` 并入 16+ 默认方案使 schemes 计数虚高（fcitx5 6→28）。
