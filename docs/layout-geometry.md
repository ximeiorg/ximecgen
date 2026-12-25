# 键盘布局与几何规则（layout-geometry）

> 状态：阶段 0.2 产出，源码逐行核对（Xime `b9e7b678` ≈ v3.7.2；fixtures 基线 `eca73d57` 工作区）。
> 源码定位：`ui/keyboard/KeyboardLayout.kt`、`KeyboardLayoutScreen.kt`、`KeyboardView.kt`、`PanelKeyboardLayout.kt`、`T9KeyboardLayout.kt`、`StrokeKeyboardLayout.kt`、`HandwritingKeyboardLayout.kt`、`KeyButton.kt`、`SwipeBubble.kt`、`CandidateBar.kt`、`keyboard/KeyboardDimensions.kt`、`ui/Adaptive.kt`、`settings/SettingsPreferences.kt`、`service/XimeInputMethodService.kt`。
> 用途：`xime-keyboard-core` 布局计算的唯一依据；与 `docs/scene-ir.md` 配合。

## 1. 单位、设备档与键盘区域

- 单位统一 **dp**（文字 sp 按系统 fontScale 换算，预览默认 1.0）。
- **平板判定**：`smallestScreenWidthDp >= 600`（`Adaptive.kt: TABLET_SMALLEST_WIDTH_DP` / `isTablet()`；不随方向变化）。`KeysConfigHelper.isTabletDevice` 同阈值。
- **横屏判定**：非浮动模式且 `screenWidthDp > screenHeightDp`（部分模块用 `configuration.orientation == LANDSCAPE`，行为等价）。手机横屏进入紧凑档（`compactLandscape = isLandscape && !isTablet`）。
- **键盘默认高度**（`SettingsPreferences.getDefaultKeyboardHeightDp`）：
  - 竖屏：`screenHeightDp * 35 / 100`（`DEFAULT_KEYBOARD_HEIGHT_PERCENT = 35`）
  - 横屏：`portraitHeightDp * 25 / 100`（`DEFAULT_KEYBOARD_HEIGHT_PERCENT_LANDSCAPE = 25`）

  > 预览实现：`build_scene` 键盘舞台高度 = `min(剩余高度, 默认键盘高)`（横屏以
  > `max(w,h)` 近似 portraitHeightDp）；舞台之外的画布高度归底部留白，不摊给行。
  - 手写：`screenHeightDp / 2`
  - 用户可调；宿主承载区受限时按 `KeyboardHostFit.fitContentHeightDp` 夹取；浮动键盘按卡片几何缩放。
- **底部安全区**：服务层计算 `activeBottomDp`（导航栏/手势条 inset 减去 shrink：竖屏 8dp、横屏 16dp；三键导航 raw≥120 再减 8dp；检测不到时兜底 18dp；`keyboardFlushBottom` 时 0），并在键盘内容下方追加 `keyboardBottomPaddingDp` 用户设置；键盘背景延伸到导航栏区。
- 非浮动模式背景由服务层 `XimeInputMethodService` 外层 Box 统一绘制（覆盖导航栏区），`KeyboardView` 自己不叠第二层背景；浮动模式由 `KeyboardView` 内 `FloatingKeyboardContainer` 绘制。预览以「键盘内容区高度 + 底部留白」为舞台高度。

## 2. QWERTY 全键盘（含合并键/自定义全键盘段）

### 2.1 容器与行

- 尺寸：`KeyboardLayout.kt: KeyboardLayout()`。
- 外层左右留白：手机 `4dp` / 平板 `16dp`；底部留白 `8dp`。
- 行均分键盘内容高度：`Column { Column(weight 1) { rows.forEach { Row(weight 1) } } }` → **每行等高，行高 = (键盘内容高 - 底部留白) / 行数**（无固定行高）。
- 行宽（`rowWidthFraction`，`KeyboardLayout.kt:854`）：
  1. 行级 `width` 显式优先，`coerceIn(0,1)`；
  2. 行内含任一功能键（`FUNCTION_KEY_IDS`）→ 行宽 = 1（铺满）；
  3. 否则按行级 `align` 或键盘级 `row_align`：`stretch` → 1；`uniform` → `keys.size / columns`（`columns` 缺省取首行键数，clamp 0..1）；
  4. 行宽 < 1 时水平居中（`fillMaxWidth(fraction).align(CenterHorizontally)`）。
- 行规范化（`normalizeQwertyRows`，`KeyboardLayout.kt:820`）：
  - 最多 5 行（`MAX_QWERTY_ROWS`），超过截断；
  - 逐行取配置行，缺失的行用 `DEFAULT_QWERTY_ROWS` 同索引补；默认只有 4 行：`q-p` / `a-l` / `z-m`（无功能键）/ `[mode_change, comma, space, earth, enter]`；
  - **注意**：只写 3 行字母时，第 4 行补默认控制行，但第 3 行不会自动补 shift/delete（第三行功能键需自己写，或使用基座/内置段）——与旧文档「rows 唯一来源」一致；空 keys 行中断后续补齐；全部为空回落默认 4 行。
  - 横屏补充（`landscapeQwertyRows`）：若除末尾控制行外的内容行完全不含功能键（纯字母合并键布局），在最后一行字母行两端补 `shift` / `delete`。
- 行内元素解析（`KeysConfigHelper.parseRowsNode` 等）：
  - 数组行：标量键 id，或嵌套子数组 = 合并键（组内元素拼接为 id，如 `[[q,w]] → "qw"`）；
  - 标量行（`"- z, [x, c], v"`）：逗号分隔，`[...]` 内合并（丢弃组内逗号/空格）；
  - 对象行：`{ keys: [...|scalar], align?: uniform|stretch, width?: 0..1 }`；非法值忽略；`width` 超出夹到 0..1；
  - 空行忽略；对象行对齐/宽度为 null 时继承键盘级。
- 渲染分组（`QwertyRow`，`KeyboardLayout.kt:867`）：
  - 连续字母段作为一个 `Row` 段（`weight = 该段各键权重之和`），内部 `KeyboardRowWithConfig` 按 `keyWidths` 分配；
  - 每个功能键单独 `weight = functionKeyWidth(id)`。
- 键宽权重：
  - 字母/自定义键：`keys.<id>.width > 0` 优先，否则 `1`（`letterKeyWidth`）；
  - 功能键：`keys.<id>.width > 0` 优先，否则内置默认（`functionKeyWidth`）：`shift/delete/shift_left/shift_right/caps = 1.4`、`mode_change/enter = 1.2`、`earth/comma = 0.8`、`space = 3`，其余 `1`；
  - `width <= 0` 视为未配置。
  - 合并键（如 `qw`）作为普通键：无 width 配置时为 1（与单字母同宽；布局行键数变少自然变宽）。

### 2.2 键帽内衬（视觉间距）

- 每个键（含字母、功能键、面板、T9/笔画/手写按钮）外层盒子 = 分配到的完整格子，**触摸区 = 整格**；`Modifier.padding(LocalKeyVisualPadding)` 之后才画圆角/背景/阴影 → **视觉键面四周内缩 padding，相邻键面间隙 = 2 × padding**。
- QWERTY 的 `LocalKeyVisualPadding`（`KeyboardLayout.kt:257-268`）：
  - 水平：平板固定 `4dp`；非平板 `keyboard.key.qwerty.spacing_x`（或全局 `spacing_x`）? 缺省 `2dp`（即 `spacingFor("qwerty").first`）；
  - 垂直：手机横屏（非平板）优先 `keyboard.key.qwerty.spacing_y` ?: `2.5dp`；平板固定 `6dp`；其余 `spacingFor("qwerty").second` ?: `4.25dp`；
  - **怪癖**：平板 QWERTY 忽略 `key.spacing_x/y` 配置（硬编码 4/6）；且 `qwerty_tablet` 覆盖合并到 `qwerty` 后仍不参与该路径。
- 面板/数字/常用符号：默认 `(2dp, 4dp)`，可被 `key.spacingFor("number"/"symbol")` 覆盖（函数签名默认 2/4）；平板调用方回退 4/6（见 §4）。
- T9 / 笔画：默认 `(2dp, 2dp)`，可被 `key.spacingFor("t9"/"stroke")` 覆盖；平板回退 4/6（见 §5/§6）。

### 2.3 圆角与阴影

- 生效圆角（`keyCornerRadiusFor`，`KeyboardLayout.kt:682`）：
  - `keyboard.key.<keyboard>.corner_radius` 显式覆盖优先（`keyboard.keyhandwriting` 也认）；
  - 否则若是平板：`max(keyboard.key.corner_radius, 14dp)`（`TABLET_KEY_CORNER_RADIUS`）；手机：`keyboard.key.corner_radius`（默认 8dp）；
  - 注意：显式覆盖在平板不做 14dp 下限（如写 8 则 8）。
- 阴影（`resolveKeyboardShadowParams`，`KeyboardLayout.kt:751`）：
  - `enabled = keyboard.shadow.enabled`；`elevation = keyboard.shadow.elevation.dp`；`shapeRadius = shadow.shape_radius.dp`（平板 `max(shapeRadius, 14dp)`）；
  - 玻璃态（`key.alpha < 100 || key.alpha_dark < 100`）下一律不画阴影（`keyShadowEnabled`）；
  - 阴影绘制 = 同尺寸圆角矩形、向下偏移 `elevation`、颜色见 `theme-color-rules.md`；按键级 `corner_radius` 同时作为该键阴影圆角（`KeyStyle.withKeyStyle`）；
  - `parseKeyboardKeyYamlPartial`：若 `keyboard.key.corner_radius` 未配置，会回退读取 `keyboard.shadow.shape_radius` 作为 key 圆角（合并层怪癖）。
- 键帽按压反馈：
  - 普通态 `KeyButton`：按压 `darkenColor(bg, 0.2f)`（RGB×0.8）；`SwipeableKeyButton` 按压把 alpha 设为绝对 0.7（暗色键帽按下反而更亮/更实）；
  - 玻璃态：所有键统一 `glassFillPressed` → 颜色 RGB×0.7（`GLASS_PRESS_DARKEN=0.3`）、alpha 保持封顶值；阴影禁用；`glassRim` 高光边只在玻璃态 key alpha < 0.99 时绘制。
- 高亮/激活：`isHighlighted` 时背景 alpha 0.8。

### 2.4 键面文字、提示与字号

源码：`KeyButton.kt`（`KeyboardRowWithConfig` 内的 `KeyButton`、`SwipeableKeyButton`、`SwipeableKeyButtonLandscape`、`SwipeIconKeyButton` 等）。

- **普通键（`KeyButton`，无滑动/非 compact）**：主文案居中，默认字号 `text.length > 2 ? 14sp : 16sp`，粗体规则 `>2` 为 Medium；单行；字体 `keyFontFamily`。
  - 上滑提示（`swipeText`）：最多 4 字符，9sp、alpha 0.5、距中心上移 14dp，字体 `keyLabelFontFamily`；
  - 角标（`badgeText`）：10sp alpha 0.5，右上角 padding 6/6，`keyLabelFontFamily`。
- **标准滑动键 `SwipeableKeyButton`（`layoutMode = STANDARD`）**：
  - 主文案居中：默认 `text.length > 2 ? 14sp : 18sp`（`fontSize` 显式传入时用它），粗体：`>2` 或平板（hintExtraScale>1）Medium；单行；`keyFontFamily`；图标 20dp；
  - **自适应缩放**（`adaptiveKeyContentScale`）：按键实测 `maxHeight / 56dp`，clamp `1.0..1.5`；提示缩放 `adaptiveHintScale = 1 + (contentScale-1)*1.5` clamp `1..1.7`；气泡缩放 `min(adaptiveHintScale, 1.5)`；提示偏移 `adaptiveHintOffsetDp = 14 + (contentScale-1)*25` clamp 14..24dp；
  - 上/下滑提示字号 = `swipeFontSize（默认 9sp，部分调用 8sp/hint 配置） × hintScale × LocalHintExtraScale`；
    - 默认位置：上滑提示在中心上方（`offset y = -hintOffset`，9sp 时 14dp），下滑提示在中心下方（`+hintOffset`）；单行/多行：上滑最多 1 行、截断 4 字符（标准模式普通 `KeyButton`）；滑动键上滑提示最多 2 字符、下滑最多 12 字符 / 3 行（compact 模式），标准模式下滑提示多行 `maxLines=3`，中文提示字号 ×0.85；提示 alpha 0.5（上）/0.6（下），平板 hintExtraScale>1 时上滑 alpha 0.72；
    - 角标模式（`swipeHintCorner = landscape || tablet`）：上滑提示移到右上角（top 2/5dp，end 4/10dp，行高 1sp 单行）；下滑仍在底部（end 4dp, bottom 2dp）；平板放大加深；
  - 左/右滑提示：放在键边缘与主字符之间的等权重空档正中（`Row` 左空档 weight 1 / 主内容 / 右空档 weight 1）；无提示时主内容居中；
  - 平板 `LocalHintExtraScale = 1.35f`；所有提示同步放大/加深，主字符单字母也 Medium。
- **横屏紧凑键 `SwipeableKeyButtonLandscape`（手机分体）**：
  - 手机横屏 `compactStyle = !isTablet`：行字号 `12sp`、提示字号 `7sp`；平板横屏不切紧凑组件，沿用标准/完整模式（9sp 默认提示）；
  - `layoutMode == COMPACT`（`button_layout: compact`）：主文案左上（top 2dp/start 4dp，默认字号 `>2 ? 13sp : 16sp`，受 contentScale/labelScale 影响；lineHeight 1sp）；上滑提示右上（最多 2 字符，lineHeight 1sp）；下滑提示占右侧剩余高度底部（最多 3 行，最多 12 字符，中文 ×0.85，alpha 0.7）；图标 16dp 左上；
  - 标准横屏紧凑阈值更敏感：上滑/下滑触发 `±15dp`、左右 `±30dp`、横向接管 `18dp`（见 §8）。
- **空格键**（`SpaceCell`）：主文案 = 英文态 `"English"` 否则方案名（14sp）；左下角提示「空格」10sp alpha 0.3（开启 STT 时改为 18dp 语音图标，alpha 0.3）；长按语音/配置动作/气泡（400ms）；无滑动手势时等待抬手上屏空格。
- **功能键图标/字号**：图标键默认 20dp（`IconKeyButton`/`SwipeableIconKeyButton` 可传 iconSize）；comma/earth 等软功能键用普通键底色；shift/delete/enter/?123 等用特殊键底色；回车文案来自状态（发送/搜索/完成等），`focus` 配置 label 可覆盖。
- **`style.font_size` 等 PC 字段**：Android 渲染不读取（见 config-quirks）。

### 2.5 横屏分体（`LandscapeKeyboardContent`，`KeyboardLayout.kt:2110`）

- 触发：横屏且用户开启「横屏分体键盘」设置（`landscapeSplitKeyboardEnabled`）。开启后 QWERTY（以及 `common_symbols` rows 面板）走分体布局；数字 columns 面板不分体。
- 行拆分（`splitRowForLandscape`，`KeyboardLayout.kt:2097`）：`half = (n + 1) / 2`；左 = `row.take(half)`，右 = `row.takeLast(half)`；奇数行中间键**左右各出现一次**（如 `asdfghjkl` → `asdfg` / `ghjkl`；`zxcvbnm` → `zxcv` / `vbnm`）。
- 容器：`Row(fillMaxSize, padding(vertical=2dp, horizontal= tablet?16dp:4dp))`：
  - 左列 `weight 0.42`，`padding(start=4dp)`；
  - 中间 `Spacer weight 0.16`；
  - 右列 `weight 0.42`，`padding(end=4dp)`；
  - 左右列每行 `weight 1`（等高）。
- 手机紧凑（`compactStyle=!isTablet`）：
  - 阶梯缩进 `staggerStep = 10dp`：第 i 行（i < lastIndex）左列 `padding(start = 10dp*i)`，右列 `padding(end = 10dp*i)`；最后一行不缩进；
  - 字号 12sp / 提示 7sp；切换 `SwipeableKeyButtonLandscape`；
  - 分体路径 shift 视觉延迟 250ms（主路径 0ms）。
- 平板：无阶梯缩进、完整字号/键组件；两侧留边 16dp；行距 4.25dp 档（见 §2.2）。
- 行距 provider 在根层：手机横屏（非平板）`keyboard.key.qwerty.spacing_y`（专属覆盖）?: 2.5dp；平板 6dp；其余 `spacingFor("qwerty").second` ?: 4.25dp。分体代码不再覆盖行距。

### 2.6 平板档（`<section>_tablet`）

- 变体选择（`resolveQwertySection`，`KeysConfigHelper.kt:870`）：平板时若内置或 custom 任一层定义了 `qwerty_tablet` / `qwerty_en_tablet` / `number_tablet` / `common_symbols_tablet`，整段改用平板段；否则维持基础段。
- 整段替换：行布局、keys、button_layout 都取平板段；平板段 **不继承基础段 keys**（内置平板段 keys 已在 xime.yaml 写全；custom 写同名平板段会覆盖/按键级合并内置平板段；若只有 custom 平板段，内置无该段时 default 回退基础段 keys——见 merge-rules）。
- 26 键平板：两侧留边 16dp（键面距屏幕边 20dp，配合 4dp 内衬）、底部 8dp、内衬固定 4/6、圆角默认下限 14dp、提示倍率 1.35、键面提示角标模式。
- 面板平板：`number_tablet` / `common_symbols_tablet` 整段替换；布局为行模式（xime.yaml 默认 9 列/12 列 4 行），keys 逐列同宽对齐 26 键；外层 16dp/底部 8dp，内衬默认 4/6（通过 `key.number_tablet` / `symbol_tablet` 覆盖合并到基础名）。
- T9 / 笔画：无整段平板变体；平板固定圆角 14dp 下限、两侧 16dp、左栏保留（手机横屏隐藏）、间距回退 4/6（`key.t9_tablet/stroke_tablet` 合并）。
- 手写：见 §7 的 `handwritingChromeFor`（尺寸 ×1.35、侧边留白 4/16）。
- `keyboard.key.<名>_tablet` 处理（`applyTabletKeyOverrides`）：加载时把 `<名>_tablet` 的 `KeyboardSpacingConfig` **整体替换**到 `<名>`（注释称「并到」，实际不是字段级合并：tablet 条目缺的字段会回退全局而非基础覆盖值）；仅平板生效。

## 3. 函数键 id 与布局兜底

- 见 `docs/gesture-model.md` §6：`FUNCTION_KEY_IDS`（26 键/全键盘）、`T9_FUNCTION_KEY_IDS`、面板内置功能键。
- 26 键默认基座行（`xime.yaml`）：4 行 `q-p` / `a-s...l` / `shift z-m delete` / `mode_change comma space earth enter`；`compact` 布局按钮排列格式见 §2.4。
- 合并键段默认（`qwerty_14/17/18`）：`schemas` 绑定 `pinyin_14jian/17jian/18jian`；`numbers_pad` 绑定 `numbers`（大写数字方案，4 行含单位行，自定义段示例）。
- 合并键内置默认手势规则（v2.8.4+ / 全键盘通用）：`tap` label=组内字母、`value`=首字母；`swipe_up` 前 10 键按行序输出 `1..0`，其余沿用 26 键同字母符号习惯；`long_press` 保留组内字母精确输入（具体见 xime.yaml 中 qwerty_14/17/18 的 keys）。
- 首帧兜底 `DEFAULT_ZH_ROWS/DEFAULT_EN_ROWS`：3 行（第三行含 `shift/delete`），控制行由 `normalizeQwertyRows` 补；用于配置装载前首帧与无配置兜底，不作为配置语义基线。

## 4. 数字 / 常用符号面板（`PanelKeyboardLayout.kt`）

- 段定义：`number`（`type: columns`，默认 columns 布局）、`common_symbols`（`type: full`，rows 布局）；面板段清单 `PANEL_SECTIONS = [number, common_symbols]`；中英共用一套。
- 外围留白 `panelOuterPadding`（与 T9/笔画共用）：
  - 手机竖屏：两侧 4dp，底部 8dp；
  - 手机横屏：左右 50dp，上下 2dp；
  - 平板：两侧 16dp，底部 8dp。
- 键内衬：`keySpacingX ?: 2dp` / `keySpacingY ?: 4dp`（调用方传入 `kbKey.spacingFor(section)`；平板调用方回退 4/6）；数字面板段名 `number`，符号面板渲染查找名 `symbol`（`keyboard.key.symbol.*` 生效，`common_symbols` 不生效）。
- 圆角：`keyCornerRadiusFor(kbKey, "number"/"symbol", tablet)`；阴影圆角 `max(shadow.shape_radius, 该面板圆角)`。
- 值键：`PanelKeyCell` → `KeyButton`（无按压气泡、无滑动）：文案 = `tap.value` 或键 id；`fontSize`：`number` 面板 `TextUnit.Unspecified`（走 KeyButton 默认 14/16sp 按长度）；`common_symbols` 面板 `20sp`；材质：KeyButton（按压 darken 20%）。
- 功能键：`FunctionKeyCell`；面板文本功能键（`number`/`symbol`/空格/返回）字号：`common_symbols` ctrlFontSize = 14sp，`number` 面板 null（走 KeyButton 默认）；特殊/普通底色按组件（`number` 文本键 `special=true`；space 类等普通底色；`back` 特殊键；`open_symbols` 特殊键等）；`back` 默认图标（返回箭头），配 `keys.back.tap.label` 则显示文本；点击统一发 `"abc"` 返回主键盘。
- **columns 模式（数字面板）**（`ColumnsPanelContent`）：
  - `Row(horizontalArrangement = spacedBy(2dp))`；
  - 左列 `weight 0.8`：`Column(spacedBy(4dp))`，上方键柱区 `weight 3`（`padding(LocalKeyVisualPadding)`），底部键 `weight 1`（单键 `PanelKeyCell`）；
    - 键柱区 `layout.left.dropLast(1)`：每项是纵向键柱；柱间等权 `weight 1`；柱内 `Column` 无空隙（`Arrangement` 默认 0）各键 `weight 1`；每柱内 `padding(LocalKeyVisualPadding)`？实际 `OperatorPillarKey` 内部未先 padding（注释：柱内无间隙、首键上圆角、末键下圆角；`OperatorPillarKey` 外层由 `Column` 内 `Modifier.weight(1f)`，但内边距...：代码 pillar column `padding(LocalKeyVisualPadding)` 包整块键柱区，因此整块柱区四周内缩，柱内键仅 clip 圆角首尾）；首键 topStart/topEnd 圆角，末键 bottomStart/bottomEnd 圆角，其余 0；字号 18sp；无间隙应未再 `padding`；阴影与键背景同 KeyButton crafting；
    - 底部单键支持返回键位置记忆交换（`mirrorColumnsForEntryPosition`：当 `backKeyOnLeft=false` 且左列末项为单键时，交换左列末键与 rows 末行首键；`KeyboardLayoutScreen` 从完整 26 键进入时 `backKeyOnLeft=true`，从 T9/笔画/手写进入为 false → 返回键落位对齐）。
  - 中列 `weight 3.4`：`layout.rows` 每行 `weight 1`，行内键均分（`panelKeyWeight`：`keys.<id>.width > 0` 否则 1）；
  - 右列 `weight 0.8`：`layout.right` 每项 `weight 1`（单键，取首元素）；
  - 固定列宽比 0.8 / 3.4 / 0.8；不受 `keys.<id>.width` 对列宽的影响（只影响行内/列内同列键宽度）。
- **rows 模式（常用符号面板）**：外层按 `layout.rows` 逐行 `weight 1`，每行 `panelKeyWeight` 均分；横屏分体开启时走 `RowsPanelSplitContent`（左右 0.42 + 中 0.16，行拆半同 QWERTY，外层 `padding vertical 2dp, horizontal tablet?16:4`，左右列 padding 4dp）；非分体不额外竖屏左右 padding（用 `panelOuterPadding`）。
- 平板变体：`number_tablet` / `common_symbols_tablet` 整段替换（Xime yaml 为 4 行行模式，数字面板变 9 列 4 行而非 columns 三列）。

## 5. 九键 T9（`T9KeyboardLayout.kt`）

- 平面/区域：
  - 三列结构：`Row(horizontalArrangement = spacedBy(2dp))`；左列 `weight 0.8`、主区 `weight 3.4`、右列 `weight 0.8`；总权重 5（`t9LeftRailWidthDp` 公式：`base = pageWidth - 2*sidePadding - 2*2dp; left = max(base*0.8/5, 32dp)`）。
  - 竖屏/平板：`Column(fillMaxSize.padding(outerPadding))`，左列 `Column(verticalArrangement = spacedBy(compact?2dp:4dp))`；手机横屏 `compactLandscape = !tablet && isLandscape`：**隐藏左列候选/符号面板**（候选改顶部候选栏），三列变为主区+右列（仍按三列内容调用？实际 `T9KeyboardContent` 在 compact 下仍渲染三列？检查 `T9KeyboardLayout` 竖屏与横屏分支：`if(compactLandscape) Box { T9KeyboardContent(compactMode=true) }` 仍包含左列? 代码 `T9KeyboardContent` 始终渲染三列 Row；但 `t9HasLeftRail` 用于候选展开页；注释「去除原左侧候选大面板」可能通过左列内 `CandidatesPanel`? Need not overstate: compactLandscape 传 compactMode=true，左列 width 逻辑仍渲染；候选页展开时用 `t9HasLeftRail` 判断。Mark compact behavior: compactMode controls font/icon sizes, gaps 2dp, hints off, side symbols slot height 26 vs 32. `t9HasLeftRail` for candidate page; I'll describe code accurately: compactLandscape 进入 compactMode，字号 13/11/11、间距 2dp、隐藏提示（`hintsActive=!compactMode`），键盘内容仍为三列（候选展开页左栏仅在横屏手机隐藏；`T9KeyboardLayout.kt:190` helper）。 Wait `T9KeyboardLayout` earlier lines 290? It had if compactLandscape Box with T9KeyboardContent; no remove left rail; so correct: three columns remain, compact styles. Check T9 lines 280-360 earlier: compact branch passes compactMode=true; noncompact branch Column padding outer. Yes.
  - 左列 `layout.left`（默认 `[candidates, symbol]`）：每项 `weight` 按 `keyWeight`（candidates=3/space=1.8/enter=2/其他 1）；`candidates` 占位面板为单个圆角面板（阴影/玻璃/rim 同键），候选态显示音节选项，空闲态显示 `side_symbols`：≤4 时 4 等分高度（`maxHeight/4` 每项），>4 时 `LazyColumn` 每项固定高度 32dp（compact 26dp）可滚；候选行字体 13sp（compact 11）。
  - 主区 `layout.rows`：每行 `weight 1`，行内键 `keyWeight` 分配（默认 `candidates=3`、`space=1.8`、`enter=2`、`number/earth/delete/clear/symbol/其他=1`；`keys.<id>.width > 0` 优先）。
  - 右列 `layout.right`（默认 `[delete, clear, enter]`）：每个 `weight 1`（但 enter 权重 2 时纵向占 2 份? `keyWeight` 用于 `Modifier.weight`，所以 enter 在右列纵向占 2 份高度）。
- 键面：
  - 数字键：主字母组 `keys.<id>.tap.label` 或内置默认（1=分词、2=ABC、3=DEF、4=GHI、5=JKL、6=MNO、7=PQRS、8=TUV、9=WXYZ；0 未在默认布局出现，无默认字母）；右上角数字角标（`badgeText`/小字号 9sp 偏移 -14dp 等见 KeyButton 组件）；数字键点按默认走 T9 输入（仅显式配置 `tap.action` 且非「label-only 的 SEND_RIME」时改绑，`t9DigitTapRebinds`）；长按默认候选 2..9 对应字母、`"1"` 无长按（可配）；数字键上滑默认提交对应数字（`display: "key", bubble: false`），空格上滑默认 `0`。
  - 功能键 `candidates/symbol/number/space/earth/delete/clear/enter` 组件内置、位置可排、不可改绑动作；`clear` 重输键文案「重输」；delete 图标+长按重复删+上滑清空/下滑撤回（compact 隐藏提示）；enter 图标/换行；space 空格等。
  - 自定义键：非数字 id 且不在功能键集：`tap.label` 键面（无则 id，含小写字母转大写），无 `tap` 时点按提交键名；支持四向滑/长按气泡（与 26 键同规则，长按项按 `buttonBounds.width / items.size` 横向铺开选择）。
- 字体：数字 16sp（compact 13）；控制/功能键未指定（走默认）或 compact 11sp；候选/符号 13sp（compact 11）；角标 9sp 等组件默认。
- 按键级外观：`keys.<id>` 背景/文字色（含 `_dark`）生效于数字/自定义/功能键（`candidates` 面板也支持 `styleFor("candidates")`）；**不支持按键级 `corner_radius`**（沿用键盘级 `keyCornerRadiusFor(kbKey,"t9",tablet)`）；只写外观字段保持内置键面/手势。
- 不支持 `button_layout`（固定 standard）。
- side_symbols 默认 `，。？！`；列表长度不限（空串过滤？`parseKeyboardT9YamlPartial` 不过滤空? sideSymbols items non-null; merged takeIf not empty）。

## 6. 笔画键盘（`StrokeKeyboardLayout.kt`）

- 外层结构与 T9 相同的 `panelOuterPadding` / `LocalKeyVisualPadding(2dp,2dp)`（配置 `key.stroke` 可覆盖平移/间距）；`compactLandscape = isLandscape && !tablet`：手机横屏隐藏左侧符号列、去掉提示（`compactMode`），外框 `padding(outerPadding)`；平板保持完整三列与 4/6 内衬回退。
- 三列（normal）：`Row(spacedBy(compact?2dp:4dp))`：
  - 左列 `weight 0.8`：`Column(spacedBy(compact?2dp:4dp))`；符号面板 `weight 3`（`padding(LocalKeyVisualPadding)`，圆角面板统一背景/阴影/rim；`side_symbols` 默认 `。？！~`；≤4 等分高度；>4 滚动，项固定高度 32dp/compact 26dp；整块面板支持 `keys.side_symbols` 背景/文字色）；下方「符号」按钮 `weight 1`（special 底色）；左列总权重 0.8，内部符号区与按钮 3:1；
  - 主区 `weight 3.2`：`Column` 4 行等权（每行 `weight 1`）：
    1. `一 丨 丿`（3 等分）
    2. `丶 乛 *`（各等分；`*` 为数字键样式带滑动）
    3. `分词 ， 英`（各 1；「分词」文案随语言 `R.string.s_fenci`，另一语言「分詞」；「英」随语言，繁中可能不同）
    4. `123`（`weight 1`）/ 空格（`weight 1.8`，上滑 0，长按语音）/ `.`（`weight 1`）
  - 右列 `weight 0.9`：`Column`：`delete`（`weight 1`，图标退格；普通态支持滑动手势：上滑 clear_all、下滑 undo_clear、左滑 clear_composition，`compact` 隐藏提示但仍可触发？`compactMode` 传 swipeText/upLabel/downLabel null 但 onSwipe still set；左滑仍设置）；`clear` 重输（`weight 1`）；`enter` 确定（`weight 2`，文案「确定」）。
  - 笔画主键默认点击提交 `h/s/p/n/z`（一= h, 丨= s, 丿= p, 丶= n, 乛= z）；`*` 点击 `*`；分词 `word_separator`；逗号 `，`；英 `ime_switch`。
  - 笔画键 id 为键面标签 `一/丨/丿/丶/乛/*/分词（locale）/，/英（locale）`；功能键 id `symbol/number/space/./delete/clear/enter`；`keys` 可覆盖手势与背景/文字色（`corner_radius` 不生效，沿用 `stroke` 圆角）。
  - 上滑默认各键提交对应数字 1-9（`一=1...英=9`），空格上滑 0；`display:key, bubble:false`；无 `swipe_up` 配置时回退内置上滑（`swipesFor`），若配置只有 `swipe_down` 则 `swipe_up` 回退 null? 代码判断 gesture == null || (swipeUp == null && swipeDown == null) 才回退；若仅配 swipeDown 则 swipeUp 为 null 无上滑。记录。
  - 字号：笔画 16sp（compact 13）；ctrl 未指定/compact 11；左侧符号 13sp（compact 11）。
  - button_layout 不支持。

## 7. 手写键盘（`HandwritingKeyboardLayout.kt`）

- 画布占满剩余区域；底栏与右侧标点列为定尺键面（`HandwritingChrome`）：
  - 手机基准：右侧标点列宽 56dp、底栏高 48dp、键面内衬 padding 1dp、键间距 gap 4dp、字号 16sp、侧边留白 `keyboardSidePaddingDp`（手机 4dp / 平板 16dp）；平板所有 chrome 尺寸 ×1.35（`TABLET_HINT_EXTRA_SCALE`）→ 75.6dp / 64.8dp / 1.35dp / 5.4dp / 21.6sp；
  - 圆角：`keyCornerRadiusFor(kbKey,"handwriting",tablet)`（平板默认 max(global,14) 等规则）。
- 右侧标点列（竖直 `SpaceEvenly`，`padding(end=gap, top=gap, bottom=barHeight+gap)`，宽 `sheetWidth`）5 项：`"，" / "。" / "？" / "！" / delete(显示「删除」文案，id `delete`)`；默认背景 `0x12000000`（透明黑 7%），文字 keyTextColor；支持 `keys.<id>` 完整外观（圆角/背景/文字色）；按钮按下叠加 `0x80000000`（删除）或 `0x40000000`（底栏）。
- 底栏（底部 `height = barHeight`，`padding(start/end=sidePadding, bottom=gap)`，`spacedBy(gap)`）：5 项按顺序：`symbol`（文案「符号」）、`number`（"123"）、`space`（文案「空格」）、`ime_switch`（"ABC"）、`enter`（文案「换行」）；权重：`symbol/enter/ime_switch`默认 1（实际代码：`w = 空格 1.8；123/ABC 0.7；其余 1`）→ 空格 1.8、number 0.7、ime_switch 0.7、symbol 1、enter 1；默认底色：`symbol` 与 `enter` 用 specialKeyBackgroundColor，其余 keyBackgroundColor；默认文字 specialKeyTextColor / keyTextColor；支持完整按键级外观（圆角/背景/文字色）；`keyCornerRadius` 可覆盖。
- 笔迹/识别：画笔颜色 = keyTextColor（未配置按键级文字色时）；变淡前缀 alpha 0.3；闲置 3000ms 清空窗口；不实现完整手写识别（预览仅布局/按键/示意笔迹）。

## 8. 手势阈值、计时与气泡几何

源码：`KeyButton.kt`（`KeyButton`、`SwipeableKeyButton`、`SwipeableKeyButtonLandscape`、`SwipeableIconKeyButton`）、`SpaceKeyButton.kt`/`KeyboardLayout.kt` 的 `SpaceKey`、`SwipeBubble.kt`、`KeyboardDimensions.kt`。

| 参数 | 标准滑动键 / 图标键（手机标准） | 横屏紧凑键（手机分体） | 说明 |
| --- | --- | --- | --- |
| 上滑阈值 | -50dp | -15dp | 垂直位移超过即触发 |
| 下滑阈值 | +50dp | +15dp | 同上 |
| 左滑阈值 | -50dp | -30dp | 配置了 left 手势才绑定 |
| 右滑阈值 | +50dp | +30dp | 同上 |
| 横向接管阈值 | 30dp（水平主导） | 18dp | 低于父层光标 60dp，配置左右滑优先接管 |
| 点击取消/父层光标阈值 | 60dp | 60dp | 与父层光标激活对齐避免死区 |
| 气泡显示阈值 | 当前方向的 0.3×阈值 | 同 | 需要 `bubble: true` 且有提示文本 |
| 长按触发 | 400ms（按键/空格/T9 等） | 同 | 误差 5dp 移动取消长按；长按后进入气泡列表选择 |
| 方向判定 | 上下：`|dy| > |dx|*1.1`；左右：`|dx| > |dy|` 判定接管 | 同 | 不满足不显示对应气泡/手势 |
| 长按多项选择 | 横向 `dx` / (buttonWidth / items.size) 取整 | 同 | 空格长按同样按按钮宽度等分；松开选中；单项 `bubble:false` 直接执行不弹气泡 |

- **滑动气泡（`SwipeBubble.kt`，`KeyboardDimensions.kt`）**：
  - 主体高度 `BubbleHeightDown = 40dp`、圆角 `BubbleCornerRadius = 8dp`；
  - 最小主体宽 = 键宽 × 1.8；文字宽 + 20dp padding 取 max；主体水平夹在屏幕边 4dp 内；
  - 气泡主体在键上方，pointer（宽 = 键宽，高 = 键高）从主体底部向下延伸至键上半部，指向所属键；pointer 左右与气泡贴合时（左右 space < corner+10dp/flush）不画该侧圆角过渡；
  - 阴影 `shadowRadius = 4dp × bubbleScale`；文字 padding 10dp×bubbleScale；长按多选：选中项 20sp×scale、普通项 16sp×scale、选中背景圆角 6dp；气泡文字 16sp×scale；
  - 气泡缩放 `bubbleScale = min(adaptiveHintScale(contentScale), 1.5)`，contentScale 由按键高度/56dp clamp 1..1.5；
  - 气泡背景色 = `bubbleBgColor`（主题 specialKeyLight/Dark，见 theme-color-rules），文字颜色 = keyTextColor，强调色 = specialKeyTextColor；长按候选带图标（drawable）时显示图标。
- **空格长按/滑动**：长按 400ms（`SpaceKey`），配置了多项长按后四向滑动不再生效（被长按气泡接管）；无长按项时支持 `awaitSwipeDirection` 40dp 阈值（`awaitSwipeDirection` threshold = 40dp，`KeyboardLayout.kt:1659`）；长按无配置且 STT 开关开启则尝试语音（权限校验）。
- **输入/长按/双击事件**：双击仅 `shift`（`ShiftCapsKeyButton`），其它键 `double_tap` 配置不生效（解析/校验提示）；`swipe_left/right` 未配置时父层横向拖动移动光标（`KeyboardView.kt` 光标手势阈值 25/60dp？代码 step 25dp/activation 60dp）。
- **Shift 视觉延迟**：主键盘 0ms，分体 250ms（快速连按不闪烁，松开立即熄灭）。

## 9. 候选栏（`CandidateBar.kt`）

- 高度：`IconButtonRowHeight = 44dp`（`IconButtonMetrics.kt`，候选行/菜单栏共用）；水平 padding 8dp；`backgroundColor` 实际在键盘视图中传 `Color.Transparent`，背景由键盘整体 `keyboardBackground` 绘制（候选栏与键盘共用键盘背景）；候选/选中/强调/分隔色来自主题（见 theme-color-rules）。
- 候选字体：默认 19sp（`SettingsPreferences.DEFAULT_CANDIDATE_TEXT_SIZE = 19`，可由用户设置项调整）；字体 `candidateFontFamily`；注释字体 `commentFontFamily`，注释字号 = `candidateFontSize * 11 / 19`（约 11sp 默认），非选中 alpha 0.5、选中 alpha 0.6；注释显示由设置项控制。
- 候选条目 `CandidateItem`：圆角 5dp；选中背景 = `selectedBackgroundColor`（未配置时 accent 20% alpha）；内边距 horizontal 4dp、vertical 2dp；选中字重 Medium、未选中 Normal；单行（maxLines=1）；图标按钮（logo/返回/收起）圆形，底色深色取 keyBgColor、浅色取 surface/primary 混色 15%，alpha 上限 0.5；分隔线宽 1dp、高 20dp、alpha 0.5；最多取前 20 候选（`take(20)`）。
- 编码气泡（`PreeditBubblePopup`，独立小窗）：圆角 4dp，底色浅色 `#FAFAFA` / 深色 `#2D2F31`，alpha 0.62；padding 8dp/2dp；与候选栏间距 2dp；文字/光标颜色 textColor alpha 0.9，光标宽 1.5dp 高 14dp；水平夹在屏幕 4dp 内。
- 候选展开页（`CandidatePage.kt`）不在首版预览范围（P2/后续）；候选栏只做基础样式与静态示例内容。

## 10. 平板/横屏/紧凑规则速查

| 规则 | 手机竖屏 | 手机横屏 | 平板（sw≥600dp） |
| --- | --- | --- | --- |
| 分区段选择 | 基础段 | 基础段（分体可选） | 优先 `*_tablet` 整段替换（qwerty/qwerty_en/number/common_symbols） |
| 外围留白 | 4dp 两侧 + 8dp 底 | 分体 4/2；面板 50/2 | 16dp 两侧 + 8dp 底 |
| 26 键内衬 | spacing_x/y 或 2/4.25 | 横屏 2.5 纵向（仅 qwerty 专属覆盖） | 固定 4/6（忽略配置） |
| 面板/T9/笔画内衬 | spacingFor(名) 或 2/4（T9/笔画 2/2） | 同左 | 默认 4/6（`_tablet` 覆盖可改） |
| 键圆角 | key.corner_radius（默认 8） | 同左 | max(global, 14dp)，显式覆盖优先 |
| 提示缩放 | 1 | 角标模式 | 1.35（`LocalHintExtraScale`）+ 角标模式 |
| 字体（标准/紧凑） | KeyButton 14/16；滑动 14/18 | 紧凑键 12sp/提示 7sp | 完整模式（9sp 提示） |
| 横屏分体 | — | 行拆半、左右 0.42/中 0.16、阶梯 10dp | 支持分体但无阶梯/紧凑 |
| 长按/滑动阈值 | 50dp（长按 400ms） | 分体紧凑 15/30dp；长按 400ms | 同标准 50dp |

## 11. 源码定位索引

- 行布局/权重/横屏/平板/圆角/阴影/调色板：`ui/keyboard/KeyboardLayout.kt`（`KeyboardLayout`、`QwertyRow`、`functionKeyWidth`、`letterKeyWidth`、`keyCornerRadiusFor`、`normalizeQwertyRows`、`landscapeQwertyRows`、`rowWidthFraction`、`LandscapeKeyboardContent`、`resolveKeyboardPalette`、`resolveKeyboardShadowParams`）。
- 面板：`ui/keyboard/PanelKeyboardLayout.kt`（`panelOuterPadding`、`ColumnsPanelContent`、`OperatorPillarKey`、`PanelKeyCell`、`RowsPanelSplitContent`）。
- T9：`ui/keyboard/T9KeyboardLayout.kt`（`t9LeftRailWidthDp`、`T9KeyboardContent`、`CandidatesPanel`、`DigitKey`、`CustomKey`、`keyWeight`、`defaultT9DigitLetters`、`DEFAULT_T9_DIGIT_LONG_PRESS`）。
- 笔画：`ui/keyboard/StrokeKeyboardLayout.kt`（`StrokeKeyboardContent`、`swipesFor`、`strokeKeys`）。
- 手写：`ui/keyboard/HandwritingKeyboardLayout.kt`（`handwritingChromeFor`、侧列/底栏列表）。
- 键帽/交互/气泡：`ui/keyboard/KeyButton.kt`、`SwipeBubble.kt`、`keyboard/KeyboardDimensions.kt`。
- 候选栏：`ui/keyboard/CandidateBar.kt`、`IconButtonMetrics.kt`。
- 设备档/高度：`ui/Adaptive.kt`、`settings/SettingsPreferences.kt`、`service/XimeInputMethodService.kt`、`ui/keyboard/KeyboardHostFit.kt`。
