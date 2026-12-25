# 配置合并规则（config-merge-rules）

> 状态：阶段 0.2 完成（源码核对 Xime `b9e7b678` ≈ v3.7.2；2026-12-25 跟进 `eca73d57` 工作区）。
> 源码依据：`settings/KeysConfigHelper.kt`（`merge*` / `parse*`）、`settings/KeyBinding.kt`（`mergeKeyBinding` / `mergeGestureMaps`）。
> 输入：基座（目标版本 `xime.yaml`）+ 用户覆盖层 `xime.custom.yaml` → Resolved。**不是 Rime patch 语义**（直接写 `keyboard:` / `style:`，不要写 `patch:`）。

## 1. 总规则

| 类别 | 规则 | 源码 |
| --- | --- | --- |
| 标量 / 映射 | 逐字段覆盖，未写回退基座 | 各类 `merge*` |
| 列表整段替换 | `layout.rows`、面板 `layout.left/rows/right`、T9 `layout.left/rows/right`、`side_symbols`、`base_urls`（非空） | `mergeRowsLayout`、`mergePanelLayouts`、`mergeT9Layouts`、`mergeXimeIndex` |
| 列表并集追加 | `keyboard.<section>.schemas`、`correction.schemas`、`fuzzy_pinyin.schemas` | `parseSchemaBindingsYamlText`（map 合并）、`topLevelSchemas`（set union） |
| 空列表语义 | `base_urls: []`、`side_symbols: []`、T9 left/rows/right 空 → 视为未配置，回退下层 | `takeIf(isNotEmpty())` |
| 未知字段 | 文档层保留原文不丢；解析层忽略（未知字段一般不告警；手势对象未知字段日志告警） | `parseKeyAction` 等 |
| 非法值 | 多数静默忽略并回退（布尔用 `toBooleanStrictOrNull`，int/float 用 `toIntOrNull`/`toFloatOrNull`）；枚举值非法按未配置 | 见各解析器 |
| 未知段 type | 告警并回退按段名推断 | `parseSectionTypesYamlText` |
| 缓存 | 按 custom 文件 `mtime + size` 缓存；解析失败不缓存；重新 `loadConfig` 清空文本/解析树缓存并递增 `configVersion` | `loadXimeConfig` |

## 2. 顶层合并

| 节点 | 合并行为 | 源码 |
| --- | --- | --- |
| `metadata` | 6 字段逐字段 `custom ?: base` | `mergeMetadata` |
| `xime_index.base_urls` | custom 非空列表整段替换；空/缺省回退基座；基座也无则内置 `https://index.ximei.me/` | `mergeXimeIndex`、`resolvedBaseUrls` |
| `style` | **只合并 `colorScheme`（light/dark 字段级）与 `darkMode`**；`StyleConfig` 里的字体字段（keyFont 等）不参与合并（实际亦未被使用） | `mergeStyle`、`mergeColorSchemeMode` |
| `color_schemes` | 基座主题表 + custom 新主题追加；同名主题**字段级深合并**（custom 非 null 覆盖；`name` 空串回退基座；`dynamic_color = custom \|\| base`；三个 Background 对象整体覆盖不内部合并） | `mergeColorSchemes` (KeysConfigHelper.kt:2479) |
| `correction` / `fuzzy_pinyin` | `schemas` 取基座 ∪ custom（独立解析，不进入 XimeConfig 缓存；按文件戳缓存） | `topLevelSchemas` (:1205)、`parseTopLevelSchemasYamlText` (:1213) |
| 未列入 XimeConfig 的顶层字段 | 解析器不消费（文档层保留） | `XimeConfig` 仅含 xime_index/color_schemes/style/metadata |

`metadata.app_version`：合并后只做版本约束日志校验（不满足仅 `Log.w`，不阻塞加载）。

## 3. `keyboard.actions` 预设

- 基座预设 = 基座 `keyboard.actions` 各项，以 `parseKeyAction(node, COMMIT, emptyMap())` 解析 → **预设不能引用其他预设**（`{use}` 在预设内解析为未知预设 → 空动作并告警）；预设内未写 `action` 时默认 `COMMIT`（不是 SEND_RIME）。
- custom 预设与基座同名覆盖（`builtInPresets + customPresets`）。
- 手势解析时：基座 `<section>.keys` 用基座 presets 解析；custom `<section>.keys` 用「基座+custom」合并 presets 解析。
- 未知预设：日志警告，返回 `KeyAction()`（action=null，无动作、不崩溃）。
- 合并后 custom 同名 key 若整体替换，其内部的预设已展开为解析后的 KeyAction。
- 源码：`parseKeyboardActionsYamlText` (:2333)、`parseKeyboardGestureTexts` (:1410)、`parseGesturesSection` (:2005)。

## 4. 按键级合并（`keyboard.<section>.keys.<id>`）

- **style-only 判定**（`KeyBinding.isStyleOnlyOverride`，KeyBinding.kt:87）：
  - 7 手势槽位全 null 且 `width == null`；
  - 且至少一个外观/声音字段非 null：`corner_radius`、`background`、`background_dark`、`text_color`、`text_color_dark`、`sound`。
- style-only → 保留 base 的 7 槽位与 `width`；外观/声音逐字段 `override ?: base`；base 为 null 时直接使用 override。
- 否则（写了任一行为字段：任一手势槽或 `width`，即使同时写了外观）→ **整键替换**：使用 override 本身，未写字段为 null（不会从 base 继承；渲染时回退代码内置默认/空）。→ 文档要求「整键要写全」的原因。
- 作用域：同一 section 内 custom vs 内置（全键盘/tablet/合并键段/面板/T9/笔画/手写 都是同一 `mergeGestureMaps`）；不同 section 之间不合并（平板段不继承基础段键；只有内置平板段缺失时默认层回退基础段，见 §5）。
- 未知字段/告警：解析阶段输出的 warning 见 `docs/gesture-model.md` §11。

## 5. 段类型、schemas 与设备档变体

- `type`：`customTypes + builtInTypes`（custom 覆盖同名段类型）；未知取值不写入表（告警）；`sectionKindOf = 显式 type ?: (段名 in {t9,stroke,handwriting} ? 段名 : full)`。`columns` 是已知 type（数字面板默认由 `layout.left/right` 推断 columns 显示，也接受显式声明）。
- `schemas` 绑定：`builtInBindings + customBindings`（schemaId → section，后者覆盖前者；同文件后出现的 section 覆盖前值）。只有绑定的 full 类 section 进入合并键布局/手势缓存；绑定的代码布局段（t9/stroke）进入对应布局缓存；内置保留名 `t9/stroke/handwriting` 即使未绑定也解析并作为默认单例。
- **平板整段替换**（`resolveQwertySection`）：`isTablet` 且内置或 custom 任一层存在 `<base>_tablet` → 段名改用 `<base>_tablet`。适用于 `qwerty`/`qwerty_en`/`number`/`common_symbols`。
- 全键盘（含合并键段）读取：
  - 行布局/columns/align：`mergeRowsLayout` 三者分别 `custom(解析值) ?: builtIn(解析值) ?: 默认`；rows 列表整段替换。
  - keys：`customMap` 存在则 `mergeGestureMaps(defaultMap, customMap)`；defaultMap 优先解析平板段，内置无该段且段名≠基础名时回退基础段解析（仅平板变体只存在于 custom 时）。
  - button_layout：`parseButtonLayoutSection` custom 段值 ?: builtIn 段值 ?: 全局 `qwerty`/`qwerty_en`；英文态恒用英文全局（忽略合并键段配置）。
- 面板段（`number`/`common_symbols`）：
  - layout：`mergePanelLayouts(customPartial, builtInPartial)` 按 left/rows/right 字段级回退；builtIn 取 resolvedSection 的 partial；若 resolvedSection≠base 且 builtIn 无该变体 → 回退 baseSection partial（保证平板变体缺失时走基础段）；custom 只按 resolvedSection 解析。
  - keys：custom 存在则 default map 取 resolvedSection ?: baseSection，再 `mergeGestureMaps`；custom 不存在则返回 default resolvedSection ?: baseSection。
  - **平板变体 custom 只写部分字段**：因变体段是另一键面模式，只对 custom 写出的字段/键覆盖内置变体；不跨基础段混拼布局（内置变体缺失时才整体回退基础）。
- T9/Stroke 配置：
  - `mergeT9Configs`：`side_symbols` = custom 非空 ?: builtIn 非空 ?: 默认；`layout.left/rows/right` 分别同优先级回退（列表各自整段替换，非空才生效）。
  - `mergeStrokeConfigs`：`side_symbols` = custom 非空 ?: builtIn 非空 ?: 默认。
  - 多段变体：`type: t9/stroke` 的任意段名都会按段分别解析布局与 keys，按方案切换整段换入（`setActiveKeyboardSchema`）。
- Handwriting：只有 `schemas` + `keys`（按键级），按普通 keys 合并。

## 6. 行解析规则

- 行节点类型：`YamlList`（数组行）、`YamlScalar`（标量行兜底，逗号分隔 + `[...]` 合并组）、`YamlMap`（对象行 `keys/align/width`）；空键行丢弃。
- 合并键：数组元素为嵌套数组时，组内标量拼接为 id（`[[q,w]] → "qw"`；组内空串过滤；整个空组忽略）。
- 对象行：`align` 用 `RowAlign.fromValue`（未知返回 null）；`width` `toFloatOrNull` 后 clamp 0..1（非法忽略）；keys 数组/标量均可。
- 最多 5 行在渲染 `normalizeQwertyRows` 截断；缺失行补齐见 config-quirks #21；完整几何见 layout-geometry §2。

## 7. 颜色合并/解析

- `ColorSchemeEntry` 字段级深合并（例外：`dynamicColor` 用 OR；BackgroundConfig 整体替换；`name` 空回退）。
- `keyboard.colors`：8 字段 tiered(custom, builtIn, 代码默认)；`keyboard_bg_color` / `candidate_bar_bg_color` 未解析（见 quirks）。
- 主题构建与派生：`docs/theme-color-rules.md`。

## 8. 全局外观/字体解析合并

| 配置 | 合并 | 默认/特例 |
| --- | --- | --- |
| `keyboard.shadow` | tiered(custom, builtIn, code) | enabled=true, elevation=1, shapeRadius=8；`toIntOrNull` 使 `0.5` 解析失败回退 1 |
| `keyboard.background`（内部 glass） | 字段级 custom→builtIn→默认；clamp：alpha/alpha_dark 10..100（alpha_dark 缺省取最终 alpha 值）、blur 0..150、corner 0..96、rim 0..1 | `alpha_dark` 回退顺序 custom.alphaDark ?: builtIn.alphaDark ?: (custom.alpha ?: builtIn.alpha) |
| `keyboard.key` | cornerRadius/spacingX/Y tiered；按键盘 override **按名逐字段** custom ?: builtIn（`mergeSpacingOverrides`）；平板加载后再应用 `_tablet` 覆盖（按名**整体替换**） | cornerRadius 若 `key.corner_radius` 缺失会从同层 `shadow.shape_radius` 回退取值（`parseKeyboardKeyYamlPartial`） |
| `keyboard.fonts` | 每字段：custom 值（含空串，显式清空有效）?: builtIn 非空白 ?: `""` | `tier` 特例（空串有意义） |

## 9. 版本门控

- v3.0+ 新 schema 破坏性变更：旧 `'` 逗号键、旧 `long_press` 数组、3 行 rows/功能键硬编码等不在新 schema 兼容范围；配置检查/迁移提示由 `xime-versions` 能力集与阶段 1 校验处理。
- 目标版本不支持字段在 Resolved 中保留原值并进入 `unsupported_fields`（计划 §3.7）；预览按该版本行为忽略/降级。

## 10. 回归测试基线

- `fixtures/xime/config_examples/`（14 份）+ `fixtures/xime/base/xime.yaml` + `fixtures/xime-layouts/`（18 模板）。
- 合并单测需覆盖：schemas 追加、actions 预设覆盖/不可嵌套/未知预设、style-only vs 整体替换、rows/columns/align 独立回退、平板变体替换与回退、面板 partial 字段合并、T9/stroke side_symbols/layout 回退、颜色方案字段级合并 + dynamic OR、fonts 空串语义、shadow/glass/key 覆盖与 clamp、顶层 correction/fuzzy 并集。
