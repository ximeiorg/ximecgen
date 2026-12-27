# Parity 矩阵（parity-matrix）

> 状态：阶段 0.2 首批 P0/P1/P2 已补全源码定位、配置字段与测试用例编号；阶段 2 起随实现更新「状态」。
> 列：**ID / 条目 / Xime 源码定位 / 配置字段 / 测试用例 / 状态**。
> 状态值：`未开始` / `实现中` / `已实现` / `近似（标注）` / `不支持（标注）` / `豁免`。
> 规格依据：`config-spec.md`、`layout-geometry.md`、`theme-color-rules.md`、`gesture-model.md`、`action-registry.md`、`font-policy.md`、`config-quirks.md`。

## P0（首版必须）

| ID | 条目 | 源码定位（Xime） | 配置字段 | 测试用例 | 状态 |
| --- | --- | --- | --- | --- | --- |
| P0-01 | 26 键中文/英文手机竖屏 | `KeyboardLayout.kt: KeyboardLayout`、`xime.yaml qwerty/qwerty_en` | `keyboard.qwerty*`、`qwerty_en*` | T-26-QWERTY-ZH/EN-01 | 未开始 |
| P0-02 | 合并键 qwerty_14/17/18 + 自定义全键盘段（type: full + schemas） | `KeysConfigHelper.kt: parseSchemaBindingsYamlText/parseSectionTypesYamlText/mergedSectionForSchema`；`qwerty_14/17/18` 基座 | `keyboard.<section>.type/schemas/layout/keys` | T-MERGED-01、T-CUSTOM-SECTION-01 | 未开始 |
| P0-03 | 行布局：数组/对象行、≤5 行、缺行补齐、columns、row_align、行宽 width | `KeyboardLayout.kt: normalizeQwertyRows/rowWidthFraction`；`KeysConfigHelper.kt: mergeRowsLayout/parseRowsNode/parseRowMap` | `layout.rows/columns/row_align/align/width` | T-ROWS-01~06（含 quirk Q-22） | 未开始 |
| P0-04 | 键宽权重、功能键默认宽度、合并键组、标量行 | `KeyboardLayout.kt: functionKeyWidth/letterKeyWidth`；`KeysConfigHelper.kt: rowListToKeyIds/scalarRowToKeyIds` | `keys.<id>.width`、`layout.rows` | T-WIDTH-01~03、T-ROWPARSER-01 | 未开始 |
| P0-05 | 键间距 spacing_x/y 及各键盘覆盖 | `KeyboardLayout.kt: LocalKeyVisualPadding`；`KeysConfigHelper.kt: spacingFor/mergeSpacingOverrides` | `keyboard.key.spacing_*`、`key.<kb>.spacing_*`、`_tablet` | T-SPACING-01~04（Q-23） | 未开始 |
| P0-06 | 键圆角与各键盘覆盖、平板圆角规则 | `KeyboardLayout.kt: keyCornerRadiusFor`；`KeysConfigHelper.kt: mergeKeyConfigs/applyTabletKeyOverrides` | `keyboard.key.corner_radius`、`key.<kb>.corner_radius` | T-RADIUS-01~03（Q-23/Q-14） | 未开始 |
| P0-07 | 手势 7 槽位 + 字符串简写 + long_press 结构 + display/bubble 独立 | `KeysConfigHelper.kt: parseKeyBinding/parseKeyAction/parseLongPress`；`KeyBinding.kt` | `keys.<id>.<槽位>`、`display`、`bubble` | T-GESTURE-PARSE-01~12（gesture-model §2/§4/§11） | 未开始 |
| P0-08 | keyboard.actions 预设 + {use} + 动作/命令全集 + 未知降级 | `KeysConfigHelper.kt: parseKeyboardActionsYamlText/parseKeyAction`；`GestureAction.kt`；`KeyActionRegistry.kt` | `keyboard.actions.*`、`{use}`、`action`、`command` | T-ACTIONS-01~05（action-registry §1/§2；Q-25） | 未开始 |
| P0-09 | 按键样式：分类配色、按键级外观覆盖、button_layout、多文案/提示/图标、字号规则 | `KeyStyle.kt: toKeyStyle`；`KeyboardLayout.kt: FunctionKeyCell/withKeyStyle`；`KeyButton.kt`；`KeyBinding.kt: mergeKeyBinding` | `keys.<id>.corner_radius/background(_dark)/text_color(_dark)`、`button_layout`、`label`/`icon` | T-KEYSTYLE-01~08（theme-color-rules §2.3/§5；Q-04/Q-12/Q-30） | 未开始 |
| P0-10 | 配色：color_schemes 全字段 + 三种 Background + 派生 + dynamic 近似 | `KeyboardTheme.kt: buildSchemeFromConfig/applyConfigOverrides/resolveBgColor/getCandidateSelectedTextColor/getCandidateSelectedBgColor`；`DynamicThemes.kt` | `color_schemes.*`、`style.color_scheme/dark_mode` | T-COLOR-01~10（theme-color-rules §2/§3；Q-27/Q-28） | 未开始 |
| P0-11 | keyboard.background 玻璃态（alpha/blur/corner、阴影禁用、暗色补偿） | `KeysConfigHelper.kt: parseKeyboardGlassYamlText/mergeGlassConfigs`；`KeyboardBackground.kt`；`KeyboardGlass.kt`；`KeyButton.kt: tintKeyForGlass/glassFillPressed` | `keyboard.background.*`、`keyboard.key.alpha(_dark)/rim` | T-GLASS-01~06（Q-08/Q-13） | 未开始 |
| P0-12 | 键盘底板 + 候选栏基础样式 | `XimeInputMethodService.kt: keyboardBackground`；`KeyboardBackground.kt`；`CandidateBar.kt`；`IconButtonMetrics.kt` | 背景/候选颜色字段 | T-BG-01、T-CANDIDATE-01~04（Q-33） | 未开始 |
| P0-13 | number 面板（columns 三列、键柱、功能键、back 记忆、动作覆盖） | `PanelKeyboardLayout.kt: ColumnsPanelContent/OperatorPillarKey/PanelKeyCell/back`；`mirrorColumnsForEntryPosition` | `keyboard.number.*`、`key.number`、`key.symbol`（symbol 面板） | T-PANEL-NUMBER-01~06（Q-20） | 未开始 |
| P0-14 | common_symbols 面板（full、中文形态、symbol 键名怪癖） | `PanelKeyboardLayout.kt: PanelRow/PanelTextCell`；`KeyboardLayoutScreen.kt`（section 映射 symbol） | `keyboard.common_symbols.*`、`key.symbol` | T-PANEL-SYMBOL-01~04（Q-01/Q-27） | 未开始 |
| P0-15 | 平板面板变体 number_tablet / common_symbols_tablet | `KeysConfigHelper.kt: resolveQwertySection/parsePanelLayoutSection`；基座 tablet 段 | `keyboard.number_tablet.*`、`common_symbols_tablet.*` | T-PANEL-TABLET-01~03（Q-24/Q-31） | 未开始 |
| P0-16 | T9：三列 layout、keys、side_symbols、内置默认、外观限制、type: t9 多变体 | `T9KeyboardLayout.kt`；`KeysConfigHelper.kt: parseKeyboardT9YamlPartial/mergeT9Configs`；`t9` 基座 | `keyboard.t9.*` | T-T9-01~08（Q-15/Q-17/Q-24） | 未开始 |
| P0-17 | 笔画 stroke（标签 id、locale、side_symbols、默认手势、按键级配色） | `StrokeKeyboardLayout.kt`；`KeysConfigHelper.kt: parseKeyboardStrokeYamlPartial`；`stroke` 基座 | `keyboard.stroke.*` | T-STROKE-01~06（Q-16） | 未开始 |
| P0-18 | 手写 handwriting（标点列/底栏 id、完整按键外观） | `HandwritingKeyboardLayout.kt`；`KeysConfigHelper.kt: getHandwritingKeyGesture`；`handwriting` 基座 | `keyboard.handwriting.*` | T-HW-01~05（Q-32） | 未开始 |
| P0-19 | 平板全键盘 qwerty_tablet / qwerty_en_tablet（整段替换、内衬规则） | `KeysConfigHelper.kt: resolveQwertySection/parseKeyboardGestureTexts`；`KeyboardLayout.kt: KeyboardLayout` 平板分支 | `keyboard.qwerty_tablet.*`、`qwerty_en_tablet.*`、`key.qwerty_tablet.*` | T-TABLET-QWERTY-01~05（Q-23/Q-24） | 未开始 |
| P0-20 | 气泡/长按列表/按压提示呈现规则 + overlay 锚点（夹取/换向） | `SwipeBubble.kt: rememberSwipeBubbleDrawData/buildBubblePath/drawSwipeBubble`；`KeyButton.kt` longPress | `display/bubble/long_press.values` | T-BUBBLE-01~06（layout-geometry §8） | 未开始 |
| P0-21 | 交互状态机：点按/长按/双击/四向滑动/Shift/中英/面板切换/删除命令 | `KeyButton.kt`（阈值/长按/滑动）；`SpaceKey`；`KeyboardLayout.kt` 路由；`KeyboardGestureRouting.kt`；`KeyActionRegistry.kt` | 手势槽/action/command | T-INTERACTION-01~12（gesture-model §2/§4；action-registry §1/§2） | 未开始 |
| P0-22 | 编辑态/模拟态区分 | —（本项目预览组件语义） | — | T-PREVIEW-MODE-01~03 | 未开始 |

## P1（1.0 前）

| ID | 条目 | 源码定位（Xime） | 配置字段 | 测试用例 | 状态 |
| --- | --- | --- | --- | --- | --- |
| P1-01 | 手机横屏（拆分行、阶梯缩进、紧凑字号、2dp 行距） | `KeyboardLayout.kt: LandscapeKeyboardContent/splitRowForLandscape/landscapeQwertyRows`；`KeyButton.kt: SwipeableKeyButtonLandscape` | `layout.rows`、`key.qwerty.spacing_y` | T-LANDSCAPE-01~05 | 未开始 |
| P1-02 | 平板 *_tablet 全键盘细节 + 覆盖键 + 提示倍率/角标 | `KeyboardLayout.kt: tabletParams/LocalHintExtraScale/TABLET_KEY_CORNER_RADIUS` | `*_tablet`、`key.*_tablet` | T-TABLET-01~06（Q-23） | 未开始 |
| P1-03 | 阴影（elevation/shape_radius、玻璃禁用、crispShadowColor） | `KeyboardLayout.kt: resolveKeyboardShadowParams`；`KeyButton.kt: crispShadowColor` | `keyboard.shadow.*` | T-SHADOW-01~04（Q-14） | 未开始 |
| P1-04 | key.alpha/alpha_dark、rim、玻璃分层合成 | `KeyButton.kt: tintKeyForGlass/glassFillPressed`；`GlassRim.kt`；`KeyboardBackground.kt` | `keyboard.key.alpha(_dark)/rim`、`background.blur_radius` | T-GLASS-01~06 | 未开始 |
| P1-05 | 字体配置四字体路径规则 + ChaiPUA 回退 | `Fonts.kt: AppFonts`；`KeysConfigHelper.kt: mergeFontConfigs/parseKeyboardFontsYamlText` | `keyboard.fonts.*` | T-FONT-01~06（font-policy；Q-29） | 未开始 |
| P1-06 | 轨道切换与状态全集（switch_route/cycle_schema/select_candidate/clear_all/undo_clear/repeat_space 等） | `KeyActionRegistry.kt`；`KeyboardGestureRouting.kt`；`KeyboardLayout.kt` 手势路由 | `action`/`command`/`value` | T-ACTION-RUNTIME-01~08 | 未开始 |
| P1-07 | 图片背景加载（themes/）与 background 遮罩/fit；key_background/candidate_bar_background 语义 | `KeyboardBackground.kt: keyboardBackground/drawImageBackground/angleToFractionalPoints`；`KeyboardTheme.kt: resolveThemeImagePath` | `keyboard_background.src(_dark)/fit/overlay_alpha(_dark)` | T-BG-IMAGE-01~05（Q-21/Q-27） | 未开始 |
| P1-08 | 非视觉配置解析/校验/保留（correction/fuzzy/metadata/style PC） | `KeysConfigHelper.kt: topLevelSchemas/parseTopLevelSchemasYamlText/mergeMetadata/checkVersionConstraint` | `correction.*`、`fuzzy_pinyin.*`、`metadata.*`、`style.*` | T-NONVISUAL-01~04（Q-02/Q-03/Q-26） | 未开始 |
| P1-09 | 自定义 section / type 选择器、多 T9/笔画变体编辑 | `KeysConfigHelper.kt: setActiveKeyboardSchema/codeLayoutForSchema/parseSectionTypesYamlText` | `type`/`schemas`/任意段 | T-SECTION-TYPE-01~04 | 未开始 |
| P1-10 | 候选栏细节（字体/注释/选中态/编码气泡/展开页基础） | `CandidateBar.kt`；`CandidatePage.kt`；`SettingsPreferences.getCandidateTextSize` | 候选颜色字段 | T-CANDIDATE-05~08 | 未开始 |

## P2（后续增强）

| ID | 条目 | 源码定位/说明 | 配置字段 | 测试用例 | 状态 |
| --- | --- | --- | --- | --- | --- |
| P2-01 | 音效预览（piano ogg） | `KeyBinding.sound`、`KeysConfigHelper.collectSoundRefs`、`FeedbackManager`（未在 0.2 深入） | `keys.<id>.sound`、`sounds/` | T-SOUND-01 | 未开始 |
| P2-02 | dynamic_color 预览近似标注增强 | `DynamicThemes.kt` | `color_schemes.*.dynamic_color` | T-DYNAMIC-01 | 未开始 |
| P2-03 | 动画打磨、模板缩略图批量生成、导出预览图 | —（本项目） | — | T-ANIM-01、T-THUMB-01 | 未开始 |
| P2-04 | 真机截图大矩阵自动回归 | `docs/parity-testing.md` | — | T-GOLDEN-MATRIX-01 | 未开始 |
| P2-05 | 旧版 schema（v2.x）迁移辅助 | v1 文档与 `keyboard-config.html` 差异 | 旧 `'`/长按数组/3 行 rows | T-MIGRATE-01~03（Q-18） | 未开始 |
| P2-06 | 候选展开页完整复刻（左栏/分栏/分页） | `KeyboardView.kt: candidatePageExpanded`；`CandidatePage.kt` | — | T-CANDIDATE-PAGE-01 | 未开始 |

## 验收场景定义（首批）

- **T-26-QWERTY-ZH/EN-01**：加载基座 + 每个内置模板，在 360×800dp 手机竖屏、浅/深色下渲染 `qwerty`/`qwerty_en`；断言键位矩形、键帽色、文字/提示/角标、圆角/阴影/内边距；与 `fixtures` 参考截图比对。
- **T-ROWS-01~06**：覆盖数组/对象/标量/合并键行、width/align/columns、3/4/5/6 行场景（6 行截断、缺行补齐），与 `normalizeQwertyRows`/`rowWidthFraction` 语义一致。
- **T-GESTURE-PARSE-01~12**：字符串/对象/预设/长按两种写法/告警全集/display&bubble 独立/double_tap 仅 shift。
- **T-ACTIONS-01~05**：preset 覆盖/不可嵌套/未知预设；27 动作 + 9 命令闭集；未知动作/命令降级。
- **T-GLASS-01~06**：alpha/alpha_dark/rim/blur/corner 范围与 clamp；暗色补偿公式；玻璃态阴影禁用；按压反馈。
- **T-PANEL-NUMBER/SYMBOL**：columns 0.8/3.4/0.8、键柱首尾圆角、back 换位、keys.width、symbol 间距查找名。
- **T-T9/STROKE/HW**：默认布局/默认手势/长按/外观作用范围/locale 键 id/侧符号栏滚动规则。
- **T-BUBBLE-01~06 / T-INTERACTION-01~12**：阈值（50dp/15dp/30dp/400ms/5dp）、气泡几何（40dp/8dp/minWidth 1.8×/screen 4dp/pointer）、长按列表选择、面板切换、输出区命令。
- **T-BG/COLOR/FONT**：背景三种类型与 fit/overlay/angle；颜色派生与兜底；字体路径查找/回退/失败不阻塞。

> 阶段 2 起每个测试用例在 `crates/xime-config-core` / `xime-keyboard-core` / `xime-keyboard-render` 落地为可执行测试并回填此表状态；黄金快照变更需在提交说明中记录原因。
