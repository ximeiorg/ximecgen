# 主题与配色规则（theme-color-rules）

> 状态：阶段 0.2 产出，源码逐行核对（Xime `b9e7b678` ≈ v3.7.2；2026-12-25 跟进 `eca73d57` 工作区：候选栏底色三级回退生效）。
> 源码定位：`ui/theme/KeyboardTheme.kt`、`KeyboardBackground.kt`、`KeyboardGlass.kt`、`GlassRim.kt`、`DynamicThemes.kt`、`ui/keyboard/KeyStyle.kt`、`KeyButton.kt`、`KeyboardLayout.kt`、`settings/KeysConfigHelper.kt`（`BackgroundConfig` / `ColorSchemeEntry` / `parseKeyboardGlass*`）。
> 用途：`xime-keyboard-core` 配色解析与共享渲染器的唯一语义依据。

## 1. 颜色解析与模式

- **十六进制**：`0xRRGGBB`（≤0xFFFFFF）→ 补不透明 `0xFF000000 | v`；`0xAARRGGBB`（>0xFFFFFF）→ 保留 alpha（如 `0x60FFFFFF` = 38% 白）。
- **模式**：`style.dark_mode`：`0` 浅色 / `1` 深色 / `2` 跟随系统（缺省/非法值行为按 `loadDefaultDarkMode` 默认 2）。预览上下文显式 `isDark` 优先。
- **方案选择**：`style.color_scheme` 支持字符串（反序列化为 `light = 值`，`dark = null`）或 `{ light, dark }`；明暗切换时按模式选对应 id；选中 id 不存在时回退内置首个主题（`getThemeById` 回退 `themes[0]` = `lavender_purple`）。
- **配置合并**：`color_schemes` 按主题 id 做**字段级深合并**（custom 覆盖同名主题的显式字段，其余保留内置值）；`name` 空串回退内置名；`dynamic_color = custom || base`（不能通过 false 关闭内置动态主题）；新主题 id 直接追加。详见 `config-merge-rules.md`。
- **内置兜底主题**：`lavender_purple` 有硬编码兜底（`defaultThemes`），其余由 xime.yaml 的 `color_schemes` 解析构建。

## 2. 配色方案字段（`color_schemes.<id>`）

源码：`KeysConfigHelper.ColorSchemeEntry`；渲染：`KeyboardThemes.buildSchemeFromConfig` / `applyConfigOverrides`。

| 字段 | 类型 | 缺省/回退 | 说明 |
| --- | --- | --- | --- |
| `name` | string | id | 显示名 |
| `primary_color` | hex | 图片背景提取种子色；再回退 `0xFF8F73E2` | 主题主色/强调色种子 |
| `dynamic_color` | bool | false | 动态配色（Android 12+，忽略静态颜色字段） |
| `keyboard_bg_color` / `keyboard_bg_color_dark` | hex | 代码兜底 `#FFFFFF`（浅）/`#1C1B1F`（深）→ 实际由 keyboard_background 优先 | 旧字段；深色值经 `darkenColor(0.7)` 生成（见 §3） |
| `key_bg_color` / `key_bg_color_dark` | hex | 回退 `keyboard.colors`，再代码兜底 `#FFFFFF` / `#4A4A4A` | 按键底色；支持 alpha（如 `0x60FFFFFF`） |
| `special_key_bg_color` / `special_key_bg_color_dark` | hex | 未配置：浅色 `lighten(primary, 0.8)`、深色 `primary` | 功能键底色 |
| `candidate_bar_bg_color` | hex | 3.7.3-dev.eca73d57 起：scheme → 全局 `keyboard.colors` → 透明三级回退（此前死字段，见 quirks Q-27/Q-33） | scheme 字段已生效；`keyboard.colors` 同名字段全局回退 |
| `key_text_color` / `key_text_color_dark` | hex | 回退 `keyboard.colors`（默认 `#202124` / `#E8EAED`） | 按键文字色 |
| `candidate_text_color` / `candidate_text_color_dark` | hex | 回退 `keyboard.colors`（默认 `#1A73E8` / `#8AB4F8`） | 候选文字色 |
| `candidate_selected_text_color` / `_dark` | hex | 浅色 `primary`；深色 `lighten(primary, 0.45)` | 未配置回退上述（v2.6.0-beta3+；老注释写回退 key_text_color，源码实际回退 primary/lightened） |
| `candidate_selected_bg_color` / `_dark` | hex（可带 alpha） | 未配置 → `accent.copy(alpha = 0.2)` | 支持 `0x33RRGGBB` 自定义透明度 |
| `keyboard_background` | BackgroundConfig | 无 | 键盘底板背景（优先于 `keyboard_bg_color`） |
| `key_background` | BackgroundConfig | 无 | 按键背景结构（解析/存储；当前 Android 渲染主体未使用，仅作为 keyBg 取首色/组色） |
| `candidate_bar_background` | BackgroundConfig | 无 | 候选栏背景结构（解析/存储；当前渲染未单独绘制） |

### 2.1 BackgroundConfig（三种类型共用结构）

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `type` | `solid` / `gradient` / `image`（其它按 fallback） | 缺省 `"solid"` |
| `color` / `color_dark` | hex | solid；color_dark 未写则用 color；背景色解析时忽略 alpha（强制 0xFF）再由 background alpha 管透明度 |
| `colors` / `colors_dark` | list<hex> | gradient，至少 2 个色标才生效；否则回退 fallback 色 |
| `angle` | int（度） | 缺省 0；0=左→右，90=下→上，180=右→左，270=上→下（`angleToFractionalPoints`：cos/sin 归一化到 0..1 起止点） |
| `src` / `src_dark` | string | image 路径（查找规则见 §3.1） |
| `fit` | `cover`（默认）/ `contain` / `fill` / `fit_width` / `fit_height` / `none` | 图片适配方式 |
| `overlay_alpha` / `overlay_alpha_dark` | float 0..1 | 图片上叠半透明黑色遮罩压暗；dark 未写沿用 `overlay_alpha` |

### 2.2 图片背景路径解析（`resolveThemeImagePath` / `openThemeImageStream`）

- `/` 开头：`filesDir/<去前导/>`（如 `/themes/bg.png → files/themes/bg.png`）；
- `rime/` 开头：`filesDir/rime/...`；
- 其它相对路径（含 `/` 或仅文件名）：`filesDir/rime/<src>`（如 `themes/bg.png → rime/themes/bg.png`）；
- 安全检查：canonical 路径必须仍在 `filesDir`（rime）内；用户文件不存在/越界时回退 APK `assets/<src>`；都失败返回 null（背景用 fallback 色）。
- 图片遮罩：绘制完图片后叠 `Color.Black.copy(alpha = overlayAlpha.coerceIn(0,1))`；背景整层 `alpha`（玻璃底板透明度）对纯色/渐变/图片一律生效（图片用 saveLayer 乘 tint）。

### 2.3 按键文字自动对比与特殊键文字色

- **按键级**（`KeyStyle.kt: toKeyStyle`）：
  - 背景：暗色取 `background_dark ?: background`（仅暗色回退亮色）；亮色只取 `background`；
  - 文字：暗色取 `text_color_dark ?: text_color`；亮色只取 `text_color`；
  - 文字色**显式优先**（可只改前景）；未配置（或 token 无法解析）且有背景覆盖时按背景亮度自动：`luminance > 0.5 → #202124`，否则 `#E8EAED`；两者都无则沿用主题默认。
  - 主题色记号解析：`accent/primary` → 当前 accent（light/dark）；`special` → 特殊键底色；`key` → 普通键底色；`keyboard` → 键盘背景色。支持 `theme.` 前缀、大小写不敏感；无效值视为未配置。
- **全局特殊键**（`getSpecialKeyTextColorForBackground`）：特殊键背景亮度 `>0.5` → 当前模式按键文字色（`key_text`），否则固定 `#E8EAED`。
- **特殊键底色回退**（`resolveKeyboardPalette`）：`keyboard.colors.special_key_bg_color(_dark)` 优先（其值可为 null），否则主题 `specialKeyLight/Dark`（`specialKeyLight = cfg.specialKeyBg ?: lighten(primary,0.8)`；`specialKeyDark = cfg.specialKeyBgDark ?: primary`）。

## 3. 派生规则（精确公式）

源码：`KeyboardTheme.kt` 的 `buildSchemeFromConfig` / `applyConfigOverrides` / `lightenColor` / `darkenColor` / `getCandidateSelectedBgColor`。

- `lightenColor(color, factor = 0.45)`：每通道 `c + (1 - c) * factor`（向白混合）。
- `darkenColor(color, factor = 0.7)`：每通道 `c * factor`（用于旧 `keyboard_bg_color` 暗色缺省）。
- 由 `primary_color` 派生：
  - `accentLight = primary`；`accentDark = lighten(primary, 0.45)`；
  - `primaryLight = accentLight`；`primaryDark = accentDark`；
  - `specialKeyLight = special_key_bg_color ?: lighten(primary, 0.8)`；
  - `specialKeyDark = special_key_bg_color_dark ?: primary`；
  - `primaryContainerLight = specialKeyLight`；`primaryContainerDark = specialKeyDark`；
  - `candidateSelectedTextColorLight = candidate_selected_text_color ?: primary`；
  - `candidateSelectedTextColorDark = candidate_selected_text_color_dark ?: lighten(primary, 0.45)`；
  - `candidateSelectedBgColorLight/Dark = candidate_selected_bg_color(_dark) ?: Color.Unspecified`（渲染时 Unspecified → `accent.copy(alpha=0.2)`）。
- 背景/旧颜色字段解析（`resolveBgColor` / `resolveKeyBgColor`）：
  - 优先 `keyboard_background`：`solid` 取 `color`（dark 用 `color_dark ?: color`）；`gradient` 取首个色标（dark 用 `colors_dark ?: colors`）；`image` 不返回纯色（继续 fallback）；
  - 否则 `keyboard_bg_color`（暗色 `darkenColor(...,0.7)`）；
  - 按键：优先 `key_background` 同理（solid/gradient 首色），否则 `key_bg_color(_dark)`（暗色只读 dark，无暗色回退）；再回退 `keyboard.colors` 全局。
  - **注意**：`key_background` 当前主要作为 keyBg 首色提取；`candidate_bar_background` 在 io/repaint 中未实际绘制（见 quirks）。
- 兜底（无配置/解析失败）：
  - 键盘背景：`keyboardBackground == null` 或无效 → `keyboardBackgroundColor`（主题 keyboardBg）+ 背景 fallback `#E3E4E8`（`KeyboardColorsConfig.FALLBACK_BG_LIGHT`）或 `keyboardBgColor` 经 `resolveSolidColor`；服务层外框默认 `#E3E4E8`/`#202020`。
  - 主题构建默认：`keyboardBgLight = Color.White` / `keyboardBgDark = #1C1B1F`；`keyBgLight = #FFFFFF` / `keyBgDark = #4A4A4A`；`keyText #202124/#E8EAED`；`candidateText #1A73E8/#8AB4F8`；`candidateSelectedText #8F73E2/#D0BCFF`（硬编码默认主题）；`divider #DADCE0/#3C4043`。
- 无 `primary_color` 且 `keyboard_background.type == image`：从图片提取种子色（`extractImageSeedColor`）：
  - 按 64px 采样解码；HSL 过滤 `sat < 0.12 || light < 0.08 || light > 0.92` 的像素；
  - 16 个 hue 桶 × 4 个 sat 桶统计，得分 `count * (1 + floor(sat*4))`（代码 `(1 + (sat * 4).toLong())`，sat 为桶下限 `(i%4+1)/4`）；
  - 取最高分桶 RGB 均值；结果按 `src + 文件大小 + 修改时间` 缓存于 SharedPreferences；失败/无图回退 `0xFF8F73E2`。
- Android 12+ 动态配色（`DynamicThemes`，预览以近似标注）：
  - 仅当 `dynamic_color: true` 且 Android 12+；从 system 调色板取色：
  - `accentLight = accent1(600)`、`accentDark = accent1(200)`、`specialKeyLight = accent1(100)`、`specialKeyDark = accent1(700)`、`primaryContainer` 同 100/700；
  - `surface/keyboardBgLight = neutral1(10)`、`Dark = neutral1(900)`；`keyBgLight = neutral1(0)`、`Dark = neutral1(800)`；`keyTextLight = neutral1(900)`、`Dark = neutral1(100)`；`candidateTextLight = accent1(700)`、`Dark = accentDark`；`candidateSelectedTextLight = accentLight`、`Dark = accentDark`；`dividerLight = neutral2(100)`、`Dark = neutral2(700)`；
  - 资源缺失兜底（如 accent `#8F73E2`、neutral `#1C1B1F`/`#3C4043`）；壁纸变化时刷新缓存并触发重组；文字/UI 呈现近似。
  - 低版本（<Android 12）不创建该方案（构建返回 null），主题列表仍保留静态条目？`dynamic` 条目由 keysConfig 构建时跳过（DynamicThemes.create 返回 null → filterNotNull）。

## 4. 键盘背景绘制与玻璃/透明度/rim

- **底板背景**（`KeyboardBackground.kt: Modifier.keyboardBackground`）：
  - `alpha` 参数（0..1，来自 `state.glassAlpha = background.alphaFor(isDark) / 100`）统一作为整层 tint：
    - 无 background：`fallbackColor.copy(alpha = fallback.alpha * tint)`；
    - solid：`color.copy(alpha = tint)`（颜色本身强制不透明）；
    - gradient：各色标 `copy(alpha = tint)`，按角度线性渐变；
    - image：`saveLayer` 整层 alpha=tint，绘制图片+黑色 overlay（overlay 在图层内）；
  - 非浮动模式由服务层容器绘制并 `clip(topStart/topEnd = glass.cornerRadius.dp)`（底部不圆角）；浮动模式在 KeyboardView 内绘制同样背景；
  - `keyboard.background.corner_radius` 仅顶部两角，范围 0..96dp；`blur_radius` 0..150：
    - 系统窗口模糊仅在 Android 12+ 且 `WindowManager.isCrossWindowBlurEnabled` 且配置半径 >0 时申请；输入法窗口类型多数 ROM 实际不提供模糊（只有透明度生效）——预览用「模拟 backdrop + 自实现模糊」近似并标注。
- **底板 alpha**（`keyboard.background.alpha` / `alpha_dark`）：
  - 范围 clamp 10..100（默认 100）；`alpha_dark` 缺省沿用亮色 alpha；`state.glassAlpha` 按主题取 `alphaFor(isDark)/100`；
  - 生效对象：主题纯色/渐变/图片底与 `keyboard.colors` 背景一律生效；`KeyboardView` / 面板 / T9 / 笔画 / 手写读取 `LocalGlassKeyAlpha` / `tintKeyForGlass` 处理键帽。
- **键帽 alpha 上限**（`keyboard.key.alpha` / `alpha_dark`，clamp 10..100，默认 100）：
  - 只压低不抬高（`tintKeyForGlass`）：若键帽颜色原本不透明（alpha≥0.99）→ `alpha = keyAlpha`；若本身就半透明（如暗色 `0x60FFFFFF` 38%）→ `alpha = 原 alpha × boardAlpha`（按底板透明度等比压低，保持观感，不会被顶亮）；
  - 所有键帽（普通/特殊/accent 覆盖）通过 `glassFill` 统一封顶；背景 `background.alpha` 与 `key.alpha` 独立。
- **rim 高光边**（`GlassRim.kt`，`keyboard.key.rim` 0..1 默认 0）：
  - 仅在玻璃态键帽（`LocalGlassKeyAlpha < 0.99`）且 `rim > 0` 时绘制；
  - 线宽 0.85dp，`BorderStroke` 垂直渐变（相对高度）：
    - 0.00：白 `alpha = 0.40 × strength`
    - 0.16：白 `0.06 × strength`
    - 0.50：透明
    - 0.85：白 `0.03 × strength`
    - 1.00：白 `0.17 × strength`
  - 效果：顶边最亮、底边余光弱（约 2.3:1），左右中段归零；跟随圆角 shape；不采样背景。
- **玻璃态下阴影禁用**：`glassKeysEnabled() = key.alpha < 100 || key.alpha_dark < 100`；`keyShadowEnabled = shadow.enabled && !glassKeysEnabled()`；所有键面（含空格/功能键/面板）一致。
- **玻璃态按键按压**：`glassFillPressed`：非玻璃态保留各组件原按压反馈（KeyButton 背景 RGB×0.8；SwipeableKeyButton alpha 绝对 0.7）；玻璃态统一键面 RGB×0.7（`GLASS_PRESS_DARKEN = 0.3`）、alpha 不变。
- **背景 alpha 与键帽 alpha 输入**：`KeyboardLayoutScreen` 读取 `getKeyboardGlass()` 传给调色板；`resolveKeyboardPalette` 返回的 key/special 颜色已 tint；主题色 token 解析用 tint 前的 `keyBg`/`special` 源色（`KeyboardLayoutScreen` 在 `KeyStyleColors` 中使用调色板源色，键级覆盖后再 `glassFill` 封顶）。
- **主键盘调色板解析**（`resolveKeyboardPalette`）：
  - `keyBackgroundColor` = 主题覆盖（`getKeyBgColorOverride`）?: 全局 `keyboard.colors.key_bg_color(_dark)`；
  - `keyTextColor` = 主题覆盖 ?: 全局 `key_text_color(_dark)`；
  - `specialKeyBackgroundColor` = 全局 `special_key_bg_color(_dark)` ?: 主题 special；
  - `specialKeyTextColor` = 特殊键背景亮度判断（§2.3）；
  - `keyboardBackgroundColor` = 主题 keyboardBg（由 `color_schemes` 优先 background 色解析）；
  - `bubbleBgColor` = 主题 specialKeyLight/Dark 原色（未 tint）。
- **阴影颜色**（`crispShadowColor`）：
  - 计算 maxChroma = max(r,g,b)-min(r,g,b)；
  - maxChroma > 0.05：`(r*0.95, g*0.95, b*0.95, alpha)`（彩色键阴影 = 自身暗 5%）；
  - 否则亮度（0.299r+0.587g+0.114b）> 0.5：黑色 alpha 0.10；否则白色 alpha 0.12。
  - 绘制：同尺寸圆角矩形，topLeft `(0, elevation)`，圆角 `shapeRadius`；不模糊（硬边投影）。

## 5. 键盘外观其他颜色/透明度

- `keyboard.key.corner_radius`（默认 8）、`spacing_x/y`（见 layout-geometry）、`alpha/alpha_dark/rim`（见 §4）。
- `keyboard.shadow.enabled`（默认 true）、`elevation`（Int，代码缺省 1；基座写 0.5 但读取为 Int 只解析 "0.5"? `toIntOrNull()` 返回 null → 基座 0.5 被忽略，回退 1？实际 `parseKeyboardShadowYamlText` elevation = value.toIntOrNull()，xime.yaml 写 `0.5` → null；所以基座 0.5 不生效，最终默认 1。Quirk 需记录），`shape_radius`（默认 8）。
- `keyboard.colors` 仅 8 个字段被 Android 解析（key_bg/special/key_text/candidate_text 及 `_dark`）；`keyboard_bg_color(_dark)` 文档列出但 Android 解析器未读取（背景由 color_schemes.keyboard_background 接管）；`candidate_bar_bg_color(_dark)` 在 3.7.3-dev.eca73d57 起新增并生效（三级回退）。见 config-quirks。
- 按键级外观（`KeyStyle.kt`）：
  - `KeyStyleOverride(corner_radius, background, textColor)`；`corner_radius < 0` 忽略；背景/前景按 §2.3 解析；应用后同时覆盖 `keyBackgroundColor`/`specialKeyBackgroundColor`/`keyTextColor`/`specialKeyTextColor` 与 `shadowShapeRadius = corner_radius ?: 原`；
  - 作用范围 v3.7.0+：全键盘（含中/英/合并键/自定义全键盘段）、数字/常用符号面板全部支持圆角+背景+文字色；手写支持完整；T9/笔画仅背景+文字色（圆角仍 `keyboard.key`），`side_symbols` 笔画整块面板支持背景/文字色；图标键同样应用文字/图标色。
  - 显式 `text_color` 优先于自动对比，即使与背景同色系也照用。

## 6. 候选栏/气泡/菜单配色

- 候选栏 `CandidateBarVisuals`（`KeyboardView.kt:516`）：
  - `backgroundColor` 默认 Transparent（3.7.3-dev.eca73d57 起 `candidate_bar_bg_color(_dark)` 真正生效：scheme → 全局 → 透明；`candidate_bar_background` 背景类型对象仍未单独绘制）；
  - `textColor = candidate_text_color(_dark)`（主题覆盖 ?: 全局）；
  - `dividerColor = isDark ? #3C4043 : #DADCE0`（固定）；
  - `accentColor = accent(_dark)`（主题 primary/lightened）；
  - `selectedTextColor = candidate_selected_text_color(_dark)`（未配置回退主题 accent/lightened）；
  - `selectedBackgroundColor = candidate_selected_bg_color(_dark)`（未配置时选中态使用 `accent.copy(alpha=0.2f)`；显式支持 alpha）；
  - `isDarkTheme`；`keyBgColor`（深色图标圆底取键帽色）。
- 候选选中态样式见 `layout-geometry.md §9`；注释颜色 = textColor alpha 0.5（未选中）/ selectedTextColor alpha 0.6（选中）；编码气泡颜色见 §9。
- 气泡背景 `bubbleBgColor` = 主题 `specialKeyLight/Dark` 原色；文字 = keyTextColor；强调 = specialKeyTextColor（`KeyboardLayout` 传给 `rememberSwipeBubbleDrawData`）；面板传 `bubbleBackgroundColor = themeSpecialKeyColor`。
- 长按气泡阴影：`SwipeBubble.kt` 用 `setShadowLayer(4dp×scale, 0, 0, SHADOW_COLOR)`（Android 平台模糊阴影）；文字/选中背景见 layout-geometry §8。

## 7. 渲染实现清单（共享渲染器需复刻）

1. 解析 light/dark + 主题方案（字段级合并、继承/派生/兜底、alpha 保留规则）。
2. 背景层：solid / gradient（角度算法）/ image（路径解析、6 种 fit、overlay、整层 alpha）/ fallback 色 / 顶部圆角裁剪 / backdrop 模糊近似（用于玻璃）。
3. 键帽层：普通/特殊/主题 token/按键级覆盖；文字自动对比；玻璃 alpha 封顶（只压不抬）；rim 渐变边；按压/高亮状态与玻璃按压压暗；阴影（crispShadowColor 规则、elevation 下移、shapeRadius、玻璃禁用）。
4. 层合成：背景 → 键帽（阴影在下）→ 文本/图标/角标 → 候选栏/候选选中 → overlay（按压/气泡/长按列表/滑动提示）。
5. 动态配色（`dynamic_color`）在 Android 12+ 为系统取色；预览以可配置近似/标注处理；图片无 primary 时的种子色提取算法需在预览中复现（或缓存结果）。
6. 所有数值/颜色使用上述精确公式，并与真机参考截图对比验证（字体渲染差异除外）。
