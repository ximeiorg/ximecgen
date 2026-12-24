# Xime 配置怪癖清单（config-quirks）

> 状态：阶段 0.2 完成（源码核对 Xime `b9e7b678` ≈ v3.7.2）。
> 规则：每条带 **Xime 源码定位 + 配置路径 + 影响 + 测试用例编号（规划）**；新增须附源码证据。

| # | 怪癖 | 配置路径 | Xime 源码定位 | 影响 | 状态/测试 |
| --- | --- | --- | --- | --- | --- |
| 1 | `common_symbols` 段名 vs 渲染层间距/圆角查找键名是 `symbol` | `keyboard.key.symbol` | `KeyboardLayoutScreen.kt:114-121`、`KeyboardView.kt:1315-1319`、`KeysConfigHelper.spacingFor("symbol")` | 外观查找 | 已确认 · Q-01 |
| 2 | `style` 的 PC 字段（`font_size`/`candidate_count`/`show_code_hint`/`horizontal`）Android 不解析；`StyleConfig` 无这些字段（Kaml strict=false 丢弃） | `style.*` | `KeysConfigHelper.StyleConfig`（仅 colorScheme/darkMode/keyFont 等）、v1 文档 PC-only 说明 | 校验提示/保留 | 已确认 · Q-02 |
| 3 | `style.key_font` 等旧字体别名在 `StyleConfig` 中存在但 `mergeStyle` 不合并、无读取点；实际读 `keyboard.fonts` | `style.key_*` / `keyboard.fonts` | `StyleConfig`（:765）、`mergeStyle`（:2435，只合并 colorScheme+darkMode）、`parseKeyboardFontsYamlText` 只读 keyboard.fonts | 解析/校验 | 已确认 · Q-03 |
| 4 | 字号规则：`KeyButton` 主文案 `len>2 ? 14sp : 16sp`；`SwipeableKeyButton` 标准 `>2 ? 14sp : 18sp`、compact `>2 ? 13sp : 16sp`；面板 `common_symbols` 值键 20sp、ctrl 14sp（number ctrl null 走默认）；自适应缩放见 layout-geometry §2.4 | 键 label | `KeyButton.kt:483,963,1039`、`PanelKeyboardLayout.kt:128,154-158,399-402`、`KeyboardLayout.kt:941-945` | 渲染字号 | 已确认 · Q-04 |
| 5 | `mode_change` 记忆目标 vs `mode_change_number/common_symbol` 显式目标：`mode_change` 读 `SettingsPreferences.getModeChangeTargetIsNumber`，显式命令切换时写记忆 | 手势 command | `KeyboardView.kt`（modeChangeTarget/remember）、`KeyboardGestureRouting.kt`（命令闭集）、`KeyboardLayout.kt` 手势路由 | 交互 | 已确认 · Q-05 |
| 6 | `earth` 默认 `label: "@language"`（`@` 前缀提取为 icon `language`）；部分段 `bubble:false`，长按 `show_ime_picker` | `keys.earth.*` | `fixtures/xime/base/xime.yaml`（qwerty/tablet/en 段）、`parseKeyAction`（:439）、`EarthCell`（KeyboardLayout.kt:1526） | 渲染/交互 | 已确认 · Q-06 |
| 7 | Kaml / YAML 1.2 core schema：`y`/`n` 等保持字符串；布尔字段用 `toBooleanStrictOrNull`（只认 true/false） | 全局 | `KeysConfigHelper`（kaml `Yaml(strictMode=false)`；`parseKeyboardShadowYamlText` 等） | 解析 | 已确认 · Q-07 |
| 8 | `keyboard.background` 源码内部类 `KeyboardGlassConfig`（注释写 `keyboard.glass`，`parseKeyboardGlassYamlText` 实际解析 `keyboard.background`） | `keyboard.background.*` | `KeysConfigHelper.kt:149-183,1555`、`KeyboardGlass.kt`、`KeyboardBackground.kt` | 解析 | 已确认 · Q-08 |
| 9 | `schemas` 是并集追加而非常规列表替换；`xime.yaml` 顶部注释「列表 layout.rows/schemas/base_urls 需整段写出」与实现不一致（实际 `parseSchemaBindingsYamlText` 以 map 合并、顶层 schemas 取并集） | `keyboard.<s>.schemas`、`correction.schemas`、`fuzzy_pinyin.schemas` | `parseSchemaBindingsYamlText`（:2021）、`mergeXimeIndex`（:2414）、`topLevelSchemas`（:1205） | 合并 | 已确认 · Q-09 |
| 10 | `long_press` 新版 `{display?, values}`：display 仅支持 `bubble`（写 key/both 告警回退 bubble）；源码兼容直写单动作字段（action/value/label/icon/use，等价单元素列表）与 `bubble:false`（单元素直执行）；旧数组简写告警返回 null | 手势槽 | `parseLongPress`（:328）、`parseKeyAction`（:386）、`longPressDisplayItems`（:2652） | 解析/合并/交互 | 已确认 · Q-10 |
| 11 | `double_tap` 仅 `shift`/`shift_left`? 渲染上 `ShiftCell` 读取双击；其它键写 double_tap 不生效（`ShiftCapsKeyButton`/`ShiftCell`） | `keys.<id>.double_tap` | `parseKeyBinding`（:274）、`ShiftCell`/`ShiftCapsKeyButton`（KeyboardLayout.kt:1116,1962）、`KeyboardLayoutScreen` 使用 | 校验提示/交互 | 已确认（仅 shift 系列）· Q-11 |
| 12 | style-only 合并：只写 `corner_radius/background/background_dark/text_color/text_color_dark/sound` 且 7 槽位+width 全 null → 保留 base 手势/宽度；写任一行为字段则整键替换（未写字段回退渲染默认，不是 base） | `keys.<id>.*` | `isStyleOnlyOverride`/`mergeKeyBinding`（KeyBinding.kt:87-120）、`mergeGestureMaps`（:123） | 合并 | 已确认 · Q-12 |
| 13 | 玻璃态（`key.alpha < 100 || key.alpha_dark < 100`）阴影一律不画；暗色半透明键帽按底板 alpha 等比压低（只压低不抬高）；玻璃按压为 RGB×0.7（非玻璃 Swipeable 为 alpha 绝对 0.7 / KeyButton RGB×0.8） | `keyboard.key.alpha` 等 | `keyShadowEnabled`、`tintKeyForGlass`（KeyboardLayout.kt:704）、`glassFillPressed`/`pressedKeyFill`（KeyButton.kt:183-207） | 渲染 | 已确认 · Q-13 |
| 14 | `shadow.elevation` 基座写 `0.5` 但解析用 `toIntOrNull()` → 失败回退 1；`shape_radius` 默认 8；`key.corner_radius` 缺失时从同层 `shadow.shape_radius` 回退取值 | `keyboard.shadow.*` / `keyboard.key.corner_radius` | `parseKeyboardShadowYamlText`（:1602）、`mergeShadowConfigs`（:1508）、`parseKeyboardKeyYamlPartial`（:1730 附近） | 渲染/合并 | 已确认 · Q-14 |
| 15 | T9 `layout` 是三列 left/rows/right（不是 rows 二维数组）；`side_symbols` 空列表视为未配置；T9 数字按键点按默认「标签-only 的 SEND_RIME」不改绑（`t9DigitTapRebinds`） | `keyboard.t9.*` | `parseT9LayoutNode`（:1812）、`mergeT9Layouts`（:1782）、`t9DigitTapRebinds`（KeyboardLayout.kt:436） | 布局/交互 | 已确认 · Q-15 |
| 16 | 笔画键 id 为键面标签；`分词`/`英` id 随语言（繁中为 `分詞` 等）；`side_symbols` 面板用 `keys.side_symbols` 覆外观 | `keyboard.stroke.*` | `StrokeKeyboardLayout.kt:553,581,347,420-470`、`parseKeyboardStrokeYamlPartial`（:1842） | 布局/解析 | 已确认 · Q-16 |
| 17 | T9 功能键默认权重：`candidates=3`、`space=1.8`、`enter=2`，其余 1（纵向也按 weight，右列 enter 占 2 份高） | `keyboard.t9.keys.*` | `T9KeyboardLayout.keyWeight`（:471）、`t9Layout` 渲染（:835） | 布局 | 已确认 · Q-17 |
| 18 | v3.0 破坏性 schema：旧 `'` 逗号 → `comma`、旧长按数组、旧 3 行 rows 语义等；新版本不再按方案名关键字推断布局，只认 `schemas` 声明 | 全键盘段/绑定 | 文档 v2/v1；`resolveMergedSection`（:1049）；`parseSchemaBindingsYamlText` | 版本门控/迁移 | 已确认 · Q-18 |
| 19 | 合并键 `[[q,w]] → id "qw"`：键面/默认手势（tap=组字母/首字母、swipe_up 前 10 键 1-0、long_press 组内字母）；合并键作为普通键权重默认 1（不是组长度） | `layout.rows` 合并组 | `rowListToKeyIds`（:2260 附近）、`letterKeyWidth`（KeyboardLayout.kt:648）、基座 qwerty_14/17/18 | 布局/默认手势 | 已确认 · Q-19 |
| 20 | 数字面板三列宽度比例固定 0.8/3.4/0.8（`keys.width` 只作用于行内/列内键，不影响列比例）；列间 gap 2dp，左列柱/底部键纵向 gap 4dp；键柱首尾圆角、柱内无间隙 | `keyboard.number.layout` | `ColumnsPanelContent`（PanelKeyboardLayout.kt:420 起）、`OperatorPillarKey`（:526） | 布局 | 已确认 · Q-20 |
| 21 | 渐变 `angle` 0=左→右、90=下→上（非数学 +y 向上）；`reset` 见 `angleToFractionalPoints` | background gradient | `KeyboardBackground.kt:27-44` | 渲染 | 已确认 · Q-21 |
| 22 | `layout.rows` 少于 4 行只补齐缺失行索引（第 4 行默认控制行），**不会给已有第 3 行自动加 shift/delete**；`DEFAULT_QWERTY_ROWS` 第 3 行无功能键；横屏纯字母布局会在最后字母行两端补 shift/delete | `layout.rows` | `normalizeQwertyRows`/`DEFAULT_QWERTY_ROWS`/`landscapeQwertyRows`（KeyboardLayout.kt:785-846） | 布局 | 已确认 · Q-22 |
| 23 | 平板 `keyboard.key.<名>_tablet` 是**整体替换**同名基础 override（不是字段合并），缺字段回退全局；平板 QWERTY 间距硬编码 4/6 忽略配置；显式键盘圆角覆盖可低于 14dp（只有未覆盖时才有 14dp 下限） | `keyboard.key.*` | `applyTabletKeyOverrides`（KeysConfigHelper.kt:1641）、`KeyboardLayout.kt:257-268,682-684` | 布局/外观 | 已确认 · Q-23 |
| 24 | 平板段 `<section>_tablet` 整段替换、不继承基础段 keys；若内置无平板段而 custom 写了平板段，default 才回退基础段解析；平板变体 custom 只写部分字段时覆盖内置变体，不跨基础段混拼布局 | `qwerty_tablet` / `number_tablet` 等 | `resolveQwertySection`（:870）、`parseKeyboardGestureTexts`（:1410）、`parsePanelLayoutSection`（:2134）、`parsePanelGesturesSection`（:2149） | 合并 | 已确认 · Q-24 |
| 25 | `keyboard.actions` 预设解析时 presets 为空 → 不可嵌套 `{use}`；预设缺省 action = `commit`（不是 send_rime）；custom 同名 preset 覆盖基座；未知 use → 空动作告警 | `keyboard.actions.*` / `{use}` | `parseKeyboardActionsYamlText`（:2333）、`parseKeyAction`（:399-406） | 合并/校验 | 已确认 · Q-25 |
| 26 | `metadata.app_version` 不满足只 `Log.w` 不阻塞；支持简单 `>= <= > < ^ ~` 前缀比较（无操作符恒 true）；`0.5` 这类小数点版本号用 Int 解析可能异常 | `metadata.app_version` | `checkVersionConstraint`（KeysConfigHelper.kt:1352 附近） | 校验/版本 | 已确认 · Q-26 |
| 27 | `keyboard.colors.keyboard_bg_color(_dark)` / `candidate_bar_bg_color(_dark)` 文档列出但 Android 解析器不读取；背景由 `color_schemes.keyboard_background` 接管；`candidate_bar_bg_color` 读取字段但 Android 候选栏背景透明、实际用键盘整体背景；`key_background`/`candidate_bar_background` 解析存储但当前渲染未使用 | `keyboard.colors.*` / `color_schemes.*` | `parseKeyboardColorsYamlText`(:1455)、`KeyboardColorsConfig`(:229)、`KeyboardView.kt:516-524`、`KeyboardTheme.kt:228-242` | 配色/校验 | 已确认 · Q-27 |
| 28 | `color_schemes.dynamic_color` 合并为 OR（不能 custom=false 关闭）；`candidate_selected_text_color` 实际回退 `primary/lighten(primary,0.45)`（旧注释写回退 key_text_color）；无 primary 的图片主题走图片种子色提取算法并缓存 | `color_schemes.*` | `mergeColorSchemes`(:2479)、`buildSchemeFromConfig`(:176-243)、`extractImageSeedColor`(:292-380) | 配色 | 已确认 · Q-28 |
| 29 | `keyboard.fonts` 空串在 custom 是显式值（清空回系统默认）；builtIn 空白丢弃；`key_label_font` 空/失败回退内置 ChaiPUA；`style.key_font` 等旧别名无效 | `keyboard.fonts.*` | `mergeFontConfigs`(:1871)、`AppFonts`（Fonts.kt） | 解析/字体 | 已确认 · Q-29 |
| 30 | 内部 `GestureAction.COMMIT_LITERAL_DIGIT`：显式 `action: commit` + `composition: literal` + 单字符数字 value 推导为字面数字动作；`explicitAction` 区分显式 commit 与槽位默认 commit；`display`/`bubble` 独立默认：`display` 对象缺省 `key`（字符串简写无 display? 实际 `parseKeyAction` 默认 display="key" → DisplayMode.KEY），`bubble` 默认 true | 手势对象 | `parseKeyAction`（:386-470）、`GestureAction.kt`、`gesture-model.md` | 解析/交互 | 已确认 · Q-30 |
| 31 | 内建 dash/面板 `number_tablet` / `common_symbols_tablet` 是行模式（不是 columns），会整段替换手机三列数字面板；`numbers_pad` 是基座内置的自定义 full 段（schemas: [numbers]），旧文档未提 | 基座段 | `xime.yaml:989-1024,1201-1254`、`resolveQwertySection` | 布局/模板 | 已确认 · Q-31 |
| 32 | 手写底栏顺序/权重：`符号(symbol)` 1、`123(number)` 0.7、`空格(space)` 1.8、`ABC(ime_switch)` 0.7、`换行(enter)` 1；`symbol/enter` 用特殊键底色，其余普通键底色；右侧标点列默认背景 `0x12000000` | `keyboard.handwriting.keys.*` | `HandwritingKeyboardLayout.kt:292-350` | 布局/外观 | 已确认 · Q-32 |
| 33 | 候选栏背景 `backgroundColor = Color.Transparent`；图标圆底深色取 keyBgColor / 浅色 surface+primary 15% 混色，alpha 上限 0.5；候选选中背景未配置时 accent 20% alpha | 候选栏 | `KeyboardView.kt:516-525`、`CandidateBar.kt:145-160,779-830` | 渲染 | 已确认 · Q-33 |

## 追加格式

```md
| N | 一句话描述 | 配置路径 | 文件:类/函数 | 解析/合并/渲染/校验/导出 影响 | 已确认/待核对/已修复 · 测试编号 |
```

## 测试用例编号约定

- `Q-NN`：对应上方怪癖；阶段 2 写入 `docs/parity-matrix.md` 的测试列与 `xime-keyboard-core`/`xime-config-core` 单测。
- 新发现先标 `待核对`，源码/真机双证后改 `已确认` 并补源码行/函数。
