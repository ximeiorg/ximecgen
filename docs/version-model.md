# Xime 版本与特性模型（version-model）

> 状态：阶段 0.3 完成（版本条目 / 特性条目 / 版本规则草案；目录数据落库在阶段 1.2 转入 `crates/xime-versions/catalog/{versions,features}.toml`）。
> 依据：`docs/research/03-version-feature-matrix.md`、`docs/research/version-diffs.{md,json}`、`fixtures/xime/base/MANIFEST.json`、`docs/config-spec.md`、`docs/config-quirks.md`。
> 基线：Xime 本地镜像 `~/StudioProjects/Xime`；最新稳定 tag `v3.7.2`（2026-12-22）；fixtures 基座快照 `eca73d57`（`v3.7.2` 之后未发版提交：`keys.<id>.sound` 音效（b9e7b678）+ 候选栏底色生效（afb2dd43）+ 候选栏图标自定义 `candidate_bar_icons` 与 `keys.<id>.icon`（eca73d57）；工作区另有 `style.inherit_default_color_schemes`、`keyboard.key.background_image(_dark)` 未提交注释）。代码数据模型见 `crates/xime-versions/src/catalog.rs`（本文件字段与之对齐，并列出阶段 1.2 需扩展的字段）。

## 1. 数据模型

### 1.1 `XimeVersion`（版本条目）

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `version` | string | 规范版本号（不带 `v`；支持预发布后缀与快照伪版本，如 `3.7.3-dev.b9e7b678`） |
| `tag` | string? | 上游 git tag（非 tag 发布为空，如 `3.6.1`） |
| `commit` | string? | 上游完整 commit（tag 指向或发布构建提交） |
| `tag_date` / `commit_date` | string? | 发布日期（`creatordate:short`）与提交时间 |
| `config_version` | string? | `metadata.config_version` 当前值（基座中为 1；与 schema 代际字段区分） |
| `base_snapshot` | `{path, sha256, source_commit, lines?}`? | 基座快照在 `fixtures/xime/base/<version>/xime.yaml` 的相对路径 + sha256 + 来源 commit |
| `schema_generation` | `v2` / `v3`（阶段 1.2 扩展） | 键盘 schema 代际：`<3.0.0` 为旧 schema，`>=3.0.0` 为新 schema（破坏性） |
| `channel` | `stable` / `prerelease` / `unreleased-snapshot`（扩展） | 目录默认只收稳定版；`3.6.1` 为非 tag 发布；HEAD 快照为未发版快照 |
| `summary` | string? | 该版本关键变化摘要 |
| `latest` | bool | 目录内「最新」标记（默认指向最新未发版快照；上游有新稳定 tag 时由同步流程更新） |
| `eol` | bool | 停止维护/不推荐 |
| `source_refs` | list<string>（扩展） | 本版本的特性锚点：base-diff 路径或 commit 短 hash |

### 1.2 `Feature`（特性条目）

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `id` | string | 稳定 id（如 `key.appearance-override`、`layout.panels-config`） |
| `name` | string | 展示名 |
| `category` | enum | 与 `catalog.rs` 一致：`theme/background/key_style/layout/gesture/action/panel/t9/stroke/handwriting/tablet/glass/font/sound/package/other` |
| `description` | string | 行为摘要（含范围/怪癖引用） |
| `introduced_in` | string | 首次进入稳定版本（校验必须在版本目录内）；未发版特性使用快照伪版本 |
| `changed_in` | list<{version, note}> | 变更/废弃记录（如 v3.4.1 合并语义变化、v3.7.2 之后 sound） |
| `removed_in` | string?（扩展） | 废弃/移除版本（如旧 `style` PC 字段在 v2.4.0 前存在、v2.4.0 移除） |
| `path_patterns` | list<string> | 配置路径前缀/通配，如 `/keyboard/*/keys/*/corner_radius`、`/color_schemes/*/keyboard_background` |
| `sections` | list<string> | 影响键盘 section（`qwerty`/`qwerty_en`/`qwerty_tablet`/`*_tablet`/`number`/`common_symbols`/`t9`/`stroke`/`handwriting`/`*`） |
| `platforms` | `both`/`android_only`/`pc_only` | 平台范围（动态取色/窗口模糊为 Android-only；PC 字段为 pc_only） |
| `preview_status` | `replicated`/`approximate`/`unsupported` | 本项目预览实现状态（阶段 2 起更新；当前按文档初稿：大多数 unsupported，dynamic/模糊为 approximate） |
| `anchor_type` | `base-diff`/`kotlin-commit`/`doc`/`mixed`（扩展） | 版本锚点类型（基座差分只能抓字段引入；行为/解析器特性用 Kotlin commit 或文档） |
| `source_ref` | string? | 源码定位（`file:function` 或 commit 短 hash） |

### 1.3 能力集与版本规则

- **`CapabilitySet(TargetVersion)`**：按版本规则（见 §3）计算——支持特性集合、支持配置路径集合、**显式不支持/忽略字段**、降级/近似列表、预览行为。
- **版本基础比较**：语义化 `major.minor.patch`；预发布后缀在校验能力时按主版本比较（`3.7.3-dev...` 视为主体 `3.7.3`，大于 `3.7.2`）；未知中间版本回退到不高于目标的最近目录版本并返回 `approximated_from` 提示。
- **CI 检查**（阶段 1.2）：① 每个带快照版本的 `xime.yaml` 键路径至少映射到一个 Feature 或显式 `always`；② 特性 `introduced_in`/`changed_in` 均在版本目录；③ 没有多个 `latest`；④ template `metadata.app_version` 约束可由目录计算兼容性。
- **模板元数据**：`metadata.app_version` 约束（`>= >=...`）通过简单比较校验（Xime `checkVersionConstraint` 仅支持 `>= <= > < ^ ~`，无操作符恒 true）；模板兼容性 = 目标版本满足约束 + 所需特性均在 `CapabilitySet` 中。

## 2. 版本条目（草案，落库底稿）

### 2.1 已收集基座快照的稳定 tag（`fixtures/xime/base/<version>/xime.yaml`）

| 版本 | tag 日期 | commit | 基座 sha256 前 12 | 行数 | 关键摘要 |
| --- | --- | --- | --- | --- | --- |
| v2.4.0 | 2026-06-18 | `ef773180` | `8840b228f6d6` | 145 | keyboard.colors/keys/shadow、xime_index；移除旧 style PC 字段/wubi_radicals |
| v2.4.2 | 2026-06-19 | `4d25fd13` | `594a74b8fa40` | 146 | metadata 取代 customization |
| v2.5.0 | 2026-07-15 | `bc361a0b` | `51237b70a22f` | 200 | 段化 keyboard（qwerty/qwerty_en）、button_layout（beta10）、key corner_radius、color_schemes 雏形 |
| v2.5.2 | 2026-07-17 | `5a3345fa` | `31cfc7e598a4` | 211 | layout.rows |
| v2.6.0 | 2026-08-16 | `cf4cc48f` | `ce63ae1ca5de` | 481 | 主题大扩容（gradient/背景类型/多色）；`layout.rows` 基座出现 |
| v2.8.0 | 2026-09-09 | `30b3b275` | `18e354683d66` | 521 | keyboard.fonts、key.spacing_x/y 覆盖、t9 配置、字段级 fallback |
| v2.8.2 | 2026-09-16 | `277eebe4` | `c411bd0b131f` | 667 | 合并键布局 qwerty_14/17/18；stroke 基座段 |
| v2.8.6 | 2026-09-22 | `26c0d365` | `b18dfb5485dc` | 688 | schemas 绑定；handwriting 基座段 |
| v3.0.0 | 2026-10-06 | `e2f5572b` | `01e66eaf8110` | 775 | 新版键盘 schema（破坏性）：7 手势槽、long_press 统一、display/bubble 分离、动作系统重构、T9 手势、深色功能键、气泡文本、决定手势 |
| v3.1.0 | 2026-10-11 | `b4ce0733` | `d964e19250ab` | 782 | section `type` 声明与独立按键布局 |
| v3.2.0 | 2026-10-15 | `60f52247` | `476c16e55f83` | 1049 | `number`/`common_symbols` 面板、平板变体（qwerty_tablet 等）、correction.schemas 基座 |
| v3.2.1 | 2026-10-15 | `c5044f20` | `96b7107a1294` | 1051 | `long_press` 直写单动作语法 + 气泡控制 |
| v3.2.2 | 2026-10-16 | `25d46173` | `89cdba53947e` | 1050 | 基座小修（详见 version-diffs/上游） |
| v3.2.3 | 2026-10-18 | `585cf969` | `89cdba53947e` | 1050 | 基座无变化 |
| v3.3.0 | 2026-10-21 | `f4d53794` | `6c2318259714` | 1074 | `row_align`/`columns`；该版基座 627 键路径为后续 diff 基线 |
| v3.4.0 | 2026-10-24 | `045738dc` | `761a817edcfb` | 1078 | 设置项「键盘贴底」（非配置字段） |
| v3.4.1 | 2026-10-27 | `f94f500a` | `9283cf2b79a2` | 1116 | **合并规则定型：整块替换 → 逐字段回退**；内置主题 special_key_bg_color_dark +8；首帧兜底 shift/delete |
| v3.4.2 | 2026-10-29 | `c20dc631` | `9283cf2b79a2` | 1116 | 基座无变化 |
| v3.4.3 | 2026-10-30 | `7372dd75` | `9283cf2b79a2` | 1116 | 基座无变化 |
| v3.5.0 | 2026-11-14 | `e1d10ee7` | `8646d791eda1` | 1146 | 按键级外观（圆角/背景/主题记号）、候选选中背景色、模糊拼音 schemas、显式/默认 commit 区分 |
| v3.5.1 | 2026-11-16 | `11307e0b` | `981c5fccdf31` | 1173 | 合并键段功能键键值（delete/enter/mode_change/shift/space） |
| v3.6.0 | 2026-12-10 | `69d60fdd` | `62b39228bcf9` | 1245 | `key.alpha/rim` 玻璃键帽、`numbers_pad` 自定义段、内置布局预设、`keyboard.background` 解析、上滑数字语义、英文键帽文案 |
| v3.7.0 | 2026-12-19 | `fdc8e1ab` | `5b1d642080c3` | 1249 | 按键级文字色 `text_color(_dark)` + 面板/T9/笔画/手写按键级配色作用范围 |
| v3.7.1 | 2026-12-22 | `f44e9723` | `5b1d642080c3` | 1249 | 基座无变化（revert version bump 保持 3.7.1） |
| v3.7.2 | 2026-12-22 | `81182021` | `5b1d642080c3` | 1249 | 基座无变化（JNI 可复现构建修复） |

> 完整 commit/sha256/bytes/lines 见 `fixtures/xime/base/MANIFEST.json`；最新基线快照（未发版 HEAD）在 `fixtures/xime/base/xime.yaml`（sha256 `c7ffe0534d6c...`，1282 行，较 v3.7.2 新增 sound / candidate_bar_icons / keys.<id>.icon 注释、keyboard.colors 候选栏底色、candidate_bar_bg_color 注释与 inherit_default_color_schemes/background_image 工作区注释）。

### 2.2 非 tag 与未发版条目

| version | 类型 | 说明/处理 |
| --- | --- | --- |
| `3.6.1` | 非 tag 发布（release） | 模板 `liquidglass`/`liquidglass-round` 声明 `>=3.6.1`，但仓库无 `v3.6.1` tag、`versionName` 未提交 3.6.1；无独立基座快照。目录策略：记录为非 tag 版本条目，`base_snapshot` 近似取 `3.6.0`，并给「3.6.1 按 3.6.0 基座近似」提示；待确认 release 包/发布日期后补全。 |
| `3.7.3-dev.eca73d57` | 未发版快照（`latest=true`） | 当前 fixtures 基线 commit `eca73d57`（v3.7.2 之后，含工作区未提交注释）：`keys.<id>.sound` 按键音效（b9e7b678：内置名 `standard/delete/space/enter`、`none`、相对 `rime/` 路径；单文件 ≤256KB/≤2s/最多 48 个/总计 ≤2MB）+ `candidate_bar_bg_color(_dark)` 三级回退生效（afb2dd43，全局 keyboard.colors 新增两字段）+ `candidate_bar_icons` 候选栏图标自定义与 `keys.<id>.icon` 按键图标覆盖（eca73d57）；工作区未提交注释：`style.inherit_default_color_schemes`、`keyboard.key.background_image(_dark)` 键帽九宫格背景图。作为「跟随最新」默认快照；上游发新稳定 tag 后由同步流程迁移。 |

### 2.3 未纳入稳定目录的标签

- beta/alpha/debug/nightly/无 `v` 前缀标签（如 `v2.5.0-beta1..12`、`v3.5.0-alpha.1..5`、`v3.6.0-alpha.1..7`、无 `v` 的 `3.6.0-alpha.2`、`nightly`）不进入稳定目录；仅用于定位特性首发（如 `button_layout` 首发 `v2.5.0-beta10`，稳定版进入 `v2.5.0`）。

## 3. 特性条目（初稿，落库底稿）

> 说明：当前 `preview_status` 大部分为 `unsupported`（阶段 2 尚未实现）；`approximate` 表示即使实现也只能近似（动态取色、窗口模糊）。具体字段/行为以 `config-spec.md` 为准；测试编号见 `parity-matrix.md`。

| id | 分类 | 名称 | introduced_in | 变更/备注 | 配置路径模式 | section | 平台 | preview | 源码定位/锚点 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `config.base-schema` | other | 基础配置结构（metadata/xime_index/style/correction/fuzzy） | 2.4.0 | v2.4.2 metadata 取代 customization；style PC 字段移除 | `/metadata/*`、`/xime_index/*`、`/style/*`、`/correction/*`、`/fuzzy_pinyin/*` | * | both | unsupported | base snapshots/02 anchors |
| `config.field-fallback` | other | 字段级 fallback 合并规则（custom→base→默认） | 2.8.0 | **3.4.1 起定型**（整块替换→逐字段回退）；schemas 并集、style-only 保留手势 | 全局合并语义 | * | both | unsupported | 578ac4f0、`merge*` |
| `meta.version-constraint` | other | `metadata.app_version` 约束校验（仅警告） | 2.4.2 | 支持 `>= <= > < ^ ~` 简单比较 | `/metadata/app_version` | * | both | unsupported | `checkVersionConstraint` |
| `theme.color-schemes` | theme | 配色方案体系（primary 派生、亮暗 `_dark`、选中态） | 2.4.0 | v2.6.0 大扩容；v3.4.1 内置 special 暗色；v3.5.0 candidate_selected_bg；v3.7.0 文字色优先级 | `/color_schemes/*`、`/style/color_scheme`、`/style/dark_mode` | * | both | unsupported | `KeyboardTheme.kt`、`mergeColorSchemes` |
| `theme.background-types` | background | 键盘背景 solid/gradient/image + fit/overlay/angle | 2.6.0 | gradient 角度/overlay_alpha(_dark)/src_dark；`key_background`/`candidate_bar_background` 解析但未绘制 | `/color_schemes/*/keyboard_background` 等 | * | both | unsupported | `KeyboardBackground.kt`、`BackgroundConfig` |
| `theme.dynamic-color` | theme | Material You 动态取色（系统调色板） | 2.5.0 | Android 12+；静态字段忽略；壁纸变更刷新 | `/color_schemes/*/dynamic_color` | * | android_only | approximate | `DynamicThemes.kt` |
| `theme.special-key-dark-colors` | theme | 内置主题 special_key_bg_color_dark 补齐 | 3.4.1 | 基座 +8 路径 | `/color_schemes/*/special_key_bg_color_dark` | * | both | unsupported | version-diffs |
| `keyboard.colors` | key_style | 全局键盘颜色后备（key/special/text/candidate 8 字段） | 2.4.0 | `keyboard_bg_color`/`candidate_bar_bg_color` 解析器不读（quirk Q-27） | `/keyboard/colors/*` | * | both | unsupported | `KeyboardColorsConfig` |
| `keyboard.shadow` | key_style | 按键阴影 enabled/elevation/shape_radius | 2.4.0 | v3.6.0 玻璃态禁用；elevation 0.5 解析失败回退 1（Q-14） | `/keyboard/shadow/*` | * | both | unsupported | `KeyboardShadowConfig`、`crispShadowColor` |
| `keyboard.button-layout` | key_style | 按键布局模式 standard/compact | 2.5.0 | 首发 v2.5.0-beta10；仅全键盘段；合并键段继承回退规则 | `/keyboard/*/button_layout` | qwerty/full | both | unsupported | `ButtonLayout`、`ButtonLayout.fromValueOrNull` |
| `keyboard.spacing-overrides` | layout | 键间距 spacing_x/y 与按键盘覆盖 | 2.8.0 | `<键盘名>_tablet` 整体替换（Q-23）；平板 QWERTY 固定 4/6 | `/keyboard/key/spacing_*`、`/keyboard/key/*/spacing_*` | * | both | unsupported | `KeyboardKeyConfig`、`mergeSpacingOverrides` |
| `keyboard.fonts` | font | 自定义字体四字段 + 路径规则 + ChaiPUA 回退 | 2.8.0 | key_label_font 默认回退 ChaiPUA；style 旧别名无效（Q-29） | `/keyboard/fonts/*` | * | both | unsupported | `AppFonts`、`mergeFontConfigs` |
| `keyboard.tablet-variants` | tablet | 平板段 `*_tablet` 整段替换与设备档 | 3.2.0 | 适用 qwerty/qwerty_en/number/common_symbols；T9/笔画/手写无整段变体 | `/keyboard/*_tablet`、`/keyboard/key/*_tablet` | tablet | both | unsupported | `resolveQwertySection`、layout-geometry §2.6/§10 |
| `layout.sections` | layout | keyboard section 段化（qwerty/qwerty_en） | 2.5.0 | 早期 3 行 rows/功能键硬编码在 3.0 被新 schema 替换 | `/keyboard/qwerty*` | qwerty | both | unsupported | 基座差分 |
| `layout.rows` | layout | `layout.rows` 行布局（数组/对象/标量/合并键组） | 2.5.2 | 最多 5 行、缺行补齐（Q-22）；3.3.0 增 row_align/columns | `/keyboard/*/layout/rows` 等 | qwerty/full | both | unsupported | `mergeRowsLayout`、layout-geometry §2.1 |
| `layout.merged-groups` | layout | 合并键布局 qwerty_14/17/18 | 2.8.2 | 3.5.1 补功能键键值；合组 id 拼接与默认手势（Q-19） | `/keyboard/qwerty_1{4,7,8}/*`、`/layout/rows` 嵌套组 | full | both | unsupported | 基座、`rowListToKeyIds` |
| `layout.schemas-binding` | layout | `keyboard.<section>.schemas` 方案绑定（并集追加） | 2.8.6 | 3.0 起不再按方案名猜布局；任意段名/多 T9 笔画变体 | `/keyboard/*/schemas` | * | both | unsupported | `parseSchemaBindingsYamlText`、Q-09 |
| `layout.new-schema-v3` | layout | 新版键盘 schema（破坏性）：功能键全面可配、宽高/手势重构 | 3.0.0 | 旧 `'` 逗号/长按数组/3 行 rows 迁移（Q-18） | `/keyboard/*` | qwerty/full | both | unsupported | v1/v2 文档、03 §3 |
| `layout.section-type` | layout | `<section>.type` 声明 full/t9/stroke/handwriting/columns | 3.1.0 | 显式优先于段名推断；未知告警回退 | `/keyboard/*/type` | * | both | unsupported | `parseSectionTypesYamlText`、`sectionKindOf` |
| `layout.panels-config` | panel | number/common_symbols 面板布局配置（columns/full） | 3.2.0 | columns left 键柱/固定 0.8/3.4/0.8；common_symbols 中文形态/`symbol` 间距怪癖 | `/keyboard/number/*`、`/keyboard/common_symbols/*` | number/common_symbols | both | unsupported | `PanelKeyboardLayout.kt`、Q-01/Q-20 |
| `layout.row-align-columns` | layout | 行宽/对齐策略 row_align / columns / 行级 align+width | 3.3.0 | `uniform`/`stretch`，含功能键行铺满 | `/keyboard/*/layout/{row_align,columns,rows}` | full | both | unsupported | `rowWidthFraction`、c499ddb4 |
| `layout.merged-section-functions` | layout | 合并键段功能键键值补全 | 3.5.1 | delete/enter/mode_change/shift/space（+15 路径） | `/keyboard/qwerty_1{4,7,8}/keys/{delete,enter,mode_change,shift,space}` | full | both | unsupported | 52613060、version-diffs |
| `layout.numbers-pad` | layout | 大写数字方案专用 full 段 numbers_pad | 3.6.0 | schemas:[numbers]、row_align:stretch、4 行单位行 | `/keyboard/numbers_pad/*` | full | both | unsupported | 987884a8、基座 989 行 |
| `gesture.schema-v3` | gesture | 7 手势槽 + 字符串简写 + long_press 统一 + display/bubble 独立 | 3.0.0 | 动作系统重构/决定手势；`double_tap` 仅 shift（Q-11）；values≤10；unknown 降级 | `/keyboard/*/keys/*/{tap,double_tap,long_press,swipe_*}` | * | both | unsupported | `KeyBinding.kt`、`gesture-model.md` |
| `gesture.long-press-direct` | gesture | long_press 直写单动作 + bubble:false 直接执行 | 3.2.1 | 单项 bubble:false 不弹气泡；多项忽略 bubble:false | `/keyboard/*/keys/*/long_press` | * | both | unsupported | `parseLongPress`、9a8b196b |
| `gesture.actions-presets` | action | `keyboard.actions` 预设与 `{use}` 引用 | 3.0.0 | 预设不可嵌套、缺省 commit、未知 use 降级（Q-25） | `/keyboard/actions/*`、`{use}` | * | both | unsupported | `parseKeyboardActionsYamlText` |
| `action.registry` | action | 动作/命令闭集（27 动作 + 9 命令） | 3.0.0 | 含内部 commit_literal_digit；未知日志告警 | 手势 `action`/`command`/`value` | * | both | unsupported | `GestureAction.kt`、`KeyActionRegistry.kt`、`action-registry.md` |
| `key.appearance-override` | key_style | 按键级外观覆盖（圆角/背景/暗色）+ style-only 保留手势 | 3.5.0 | 仅外观字段覆盖保留原行为；写行为字段整键替换（Q-12） | `/keyboard/*/keys/*/{corner_radius,background,background_dark}` | * | both | unsupported | `KeyStyle.kt`、`mergeKeyBinding`、abda05ac |
| `key.theme-color-tokens` | key_style | 按键背景/文字支持主题色记号（theme. 前缀） | 3.5.0 | accent/primary/special/key/keyboard；大小写不敏感 | `/keyboard/*/keys/*/{background,background_dark}` | * | both | unsupported | `parseKeyColor`、f08fcf28 |
| `key.text-color-override` | key_style | 按键级文字色 `text_color(_dark)` + 自动对比回退 | 3.7.0 | 显式优先；无显式按背景亮度对比（>0.5→#202124 否则 #E8EAED） | `/keyboard/*/keys/*/{text_color,text_color_dark}` | * | both | unsupported | `KeyStyle.kt`、4283cfb6 |
| `key.scope-panels-t9-stroke-handwriting` | key_style | 按键级配色作用范围扩展至面板/T9/笔画/手写 | 3.7.0 | T9/笔画仅背景+文字色（圆角不支持）；手写完整 | `/keyboard/{number,common_symbols,t9,stroke,handwriting}/keys/*` | panels/t9/stroke/handwriting | both | unsupported | 4283cfb6、config-spec §6 |
| `key.sound` | sound | 按键音效 `keys.<id>.sound` | 3.7.3-dev.b9e7b678 | 未发版 HEAD 新增；内置名/none/相对 rime 路径；单文件≤256KB/≤2s/≤48 个/总≤2MB；失败回退 | `/keyboard/*/keys/*/sound` | * | both | unsupported | `KeySoundConfig.kt`、b9e7b678 |
| `key.icon-override` | key-style | 按键级图标覆盖 `keys.<id>.icon` | 3.7.3-dev.eca73d57 | 相对 rime/ 的单色 SVG/PNG/WebP；仅写 icon 属外观覆盖保留手势；图标键（shift/delete/earth、面板 back/emoji/delete、九键 earth/delete/clear） | `/keyboard/*/keys/*/icon` | * | both | unsupported | `KeyBinding.kt`、`KeyboardLayout.kt`、eca73d57 |
| `candidate-bar.background-color` | theme | 候选栏底色三级回退（scheme → 全局 keyboard.colors → 透明） | 3.7.3-dev.eca73d57 | 旧版死字段（Q-27/Q-33）起真正生效；`keyboard.colors.candidate_bar_bg_color(_dark)` 新增 | `/color_schemes/*/candidate_bar_bg_color(_dark)`、`/keyboard/colors/candidate_bar_bg_color(_dark)` | * | both | replicated | `KeyboardTheme.getCandidateBarBackgroundColor`、afb2dd43 |
| `candidate-bar.icons` | other | 候选栏图标自定义 `candidate_bar_icons`（顶层） | 3.7.3-dev.eca73d57 | logo/logo_dark/logo_background/toolbar_icon_tint/toolbar_icons(_dark)；失败回退内置图标；图标映射按 id 合并 | `/candidate_bar_icons/*` | * | both | unsupported | `CandidateBarIconsConfig`、`CandidateBarIcons.kt`、eca73d57 |
| `glass.key-background-image` | key-style | 键帽九宫格背景图 `keyboard.key.background_image(_dark)` | 3.7.3-dev.eca73d57 | .9.png 相对 rime/ 路径；纯色底先铺再叠图，透明区露底色；按压/高亮叠遮罩；_dark 未配置回退亮色（工作区未提交） | `/keyboard/key/background_image(_dark)` | * | both | unsupported | `KeyBackground.keyFaceBackground` |
| `style.inherit-default-color-schemes` | other | `style.inherit_default_color_schemes` | 3.7.3-dev.eca73d57 | custom 声明 color_schemes 时主题设置是否保留内置默认配色（工作区未提交；仅影响主题设置列表） | `/style/inherit_default_color_schemes` | * | android-only | unsupported | `KeysConfigHelper.StyleConfig`、`KeyboardTheme.kt` |
| `panel.number-common-symbols` | panel | 数字/常用符号面板（columns/full、功能键、back 记忆、动作覆盖） | 3.2.0 | number 三列固定比例；common_symbols full/中文形态/半角例外；back 换位 | `/keyboard/{number,common_symbols}/layout/keys` | number/common_symbols | both | unsupported | `PanelKeyboardLayout.kt`、8bcfd014、Q-20 |
| `t9.config` | t9 | 九键配置：三列 layout/keys/side_symbols/默认键面与长按 | 2.8.0 | 3.0 起支持 T9 keys 手势；多 type:t9 变体；不支持 button_layout/按键圆角 | `/keyboard/t9/*` 及 `type: t9` 自定义段 | t9 | both | unsupported | `T9KeyboardLayout.kt`、`parseKeyboardT9YamlPartial` |
| `t9.appearance` | t9 | 九键按键级背景/文字色（含 candidates/功能键） | 3.7.0 | 圆角仍沿用 keyboard.key | `/keyboard/t9/keys/*/{background,background_dark,text_color,text_color_dark}` | t9 | both | unsupported | 4283cfb6、`styleFor` |
| `stroke.config` | stroke | 笔画键盘：标签 id/side_symbols/默认上滑数字/功能键 | 2.8.2 | id 随语言（分词/英）；side_symbols 默认 `。？！~`；不支持 button_layout | `/keyboard/stroke/*` 及 `type: stroke` 自定义段 | stroke | both | unsupported | `StrokeKeyboardLayout.kt`、Q-16 |
| `stroke.appearance` | stroke | 笔画按键级背景/文字色 + side_symbols 整块面板配色 | 3.7.0 | 圆角不支持 | `/keyboard/stroke/keys/*` | stroke | both | unsupported | 4283cfb6、`styleFor` |
| `handwriting.config` | handwriting | 手写键盘 schemas + 按键级外观（右列标点/底栏） | 2.8.6 | 按键级外观 v3.7.0 完整支持（圆角/背景/文字色）；底部顺序/权重见 Q-32 | `/keyboard/handwriting/*` | handwriting | both | unsupported | `HandwritingKeyboardLayout.kt`、4283cfb6 |
| `glass.key-alpha-rim` | glass | 键帽玻璃：alpha/alpha_dark（只压低不抬高）、rim 高光边、玻璃态阴影禁用/按压压暗 | 3.6.0 | 暗色键帽按底板 alpha 等比压低；rim 渐变见 theme-color-rules §4 | `/keyboard/key/{alpha,alpha_dark,rim}` | * | both | approximate | `KeyButton.kt`、`GlassRim.kt`、269433dc |
| `glass.background` | background | 键盘底板 `keyboard.background`：alpha/alpha_dark/blur_radius/corner_radius | 3.6.0 | 内部类名 KeyboardGlassConfig（注释写 keyboard.glass，Q-08）；blur 依赖系统窗口模糊 | `/keyboard/background/*` | * | both | approximate | `parseKeyboardGlassYamlText`、`KeyboardBackground.kt` |
| `nonvisual.correction-schemas` | other | 邻键纠错方案白名单 schemas | 3.2.0 | 基座 ∪ custom 并集；非视觉 | `/correction/schemas` | * | both | unsupported | `correctionSchemas` |
| `nonvisual.fuzzy-pinyin` | other | 模糊拼音方案白名单 schemas | 3.5.0 | 基座 ∪ custom 并集；非视觉 | `/fuzzy_pinyin/schemas` | * | both | unsupported | `fuzzyPinyinSchemas`、166b377e |

### 3.1 废弃/移除与旧 schema 记录（`removed_in` / 迁移）

| 项 | 状态 | 说明 |
| --- | --- | --- |
| 旧键盘 schema（`'` 逗号键、`long_press` 数组简写、3 行 rows 自动功能键、`display` 兼职气泡） | v3.0.0 废弃/破坏性变更 | 新 schema 不再兼容；编辑器默认服务新 schema，旧版本目标时给迁移提示 |
| 旧 `style` PC 字段（`font_size`/`candidate_count`/`show_code_hint`/`horizontal`） | v2.4.0 已从基座移除；Android 不解析 | 文档仍标注 PC-only；编辑保留 + 平台提示（Q-02） |
| `style.key_font` 等旧字体别名（数据类仍存在但未合并/未读） | 遗留无效 | 用 `keyboard.fonts` 替代（Q-03） |
| `keyboard.colors.keyboard_bg_color(_dark)` | 文档列出、Android 解析器忽略 | 背景改用 `color_schemes.keyboard_background`（Q-27）；`candidate_bar_bg_color(_dark)` 在 3.7.3-dev.eca73d57 起生效（Q-27 半修复） |
| `wubi_radicals` | v2.4.0 移除 | 历史版本快照可见（02-version-anchors） |

## 4. 版本解析与选择规则（细化）

1. **默认模式**：`跟随最新` → 目录内 `latest=true` 条目（当前 `3.7.3-dev.eca73d57` 快照；若用户选固定稳定 tag 则按该版本）。更新检查发现上游新 tag 时，同步流程新增条目并移动 latest。
2. **固定版本**：精确匹配（`v` 前缀可省略）；选择 `3.7.2` 时 `sound` 不在 `CapabilitySet`（`introduced_in` 为 `3.7.3-dev...`）。
3. **未知/中间版本**：取不高于目标的最近目录版本作为基座近似（如 `3.6.1` → 无精确快照时使用 `3.6.1` 非 tag 条目或近似 `3.6.0` 基座，提示「按 3.6.0 近似」；`3.6.5` → `3.6.0`）；低于最旧目录版本时不近似（无基座，提示升级/仅按语法解析）。
4. **能力判定**：`introduced_in` 与目标版本比较（忽略 `-`/`+` 后缀取主体三段；快照伪版本主体 `3.7.3` 视为高于 `3.7.2`）；`changed_in` 记录语义变化；`removed_in` 字段到期后不再支持。
5. **基座门控**：解析合并使用目标版本的基座快照（若目标版本为非 tag `3.6.1` 按近似基座）；`CapabilitySet` 不支持的字段保留原文、列入 `unsupported_fields`，预览按目标版本行为忽略/降级。（实现落点，阶段 2.5：`ResolvedConfig.supported_features` 能力快照 + `ResolvedConfig::supports` 查询（空快照=目录无条目不门控）；布局层 `layout::gated_section` —— t9/stroke/handwriting 段类型特性不支持时整段回退 qwerty 行布局段，测试 `xime-keyboard-core/tests/gating_test.rs`）
6. **Schema 代际**：目标版本 `<3.0.0` 时旧 schema 解析/迁移提示；`>=3.0.0` 使用新 schema 规则（`comma`、7 槽、long_press 统一等）。
7. **Platform 维度**：`android_only` 特性（动态取色、窗口模糊）在预览中以近似呈现并标注平台；`pc_only` 字段在 Android 配置中保留并提示不生效；`platform` 元数据字段（`android/windows/linux`）仅作兼容性提示，不改变解析分支。
8. **模板兼容**：模板 `metadata.app_version` 约束 → 目录满足性（简单比较语义与 Xime 一致）+ 特性需求（根据模板使用的配置路径推导的 Feature 集）；不兼容时提示「需升级目标版本」或「降级预览」。
9. **导出**：兼容报告列出目标版本不支持字段/资源；支持按目标版本清理；`metadata.app_version` 建议取所选目标版本约束（如 `>=3.7.0`）。

## 5. 特性矩阵视图（数据组织）

- **时间线**：按版本列出新增/变更/废弃特性（§2 版本摘要 + §3 特性 introduced/changed）。
- **矩阵**：行=特性（按 category 分组），列=版本；单元格状态：`✓` 支持 / `—` 不支持 / `△` 近似 / `!` 废弃；由 Feature 的 `introduced_in`/`changed_in`/`removed_in` 计算。初稿见 `docs/research/05-feature-matrix-draft.md`。
- **字段级联动**：每个 Feature `path_patterns` 映射编辑器字段与预览高亮；`source_ref` 可跳转规格文档。
- **模板兼容**：全部模板 × 版本矩阵由 `metadata.app_version` + 使用路径推导（模板 `app_version` 锚点见 `03-version-feature-matrix.md` §4）。

## 6. 维护流程（SOP）

1. **监测**：定时/手动检查 Xime 上游新 stable tag 与 `xime.yaml`/关键 Kotlin 变更；运行 `scripts/research/version_diff.py` 生成字段级 diff。
2. **分类**：新增/变化字段建立 Feature 条目（选 category、introduced_in 归入稳定 tag 或快照伪版本、anchor_type、path_patterns、source_ref、platform、preview_status）。
3. **入库**：`scripts/research/sync_xime_bases.py` 提取新 tag 基座快照到 `fixtures/xime/base/<version>/xime.yaml` 并更新 `MANIFEST.json`；更新 `SOURCE.json`、`docs/research/03-version-feature-matrix.md`、本文件与特性矩阵。
4. **转 catalog**：阶段 1.2 将本文件 §2/§3 转为 `crates/xime-versions/catalog/versions.toml`、`features.toml`，CI 校验字段全覆盖与引用完整性。
5. **实现与发布**：按 parity 流程补齐引擎；更新 `preview_status`/`parity-matrix.md` 状态；应用升级日志与版本数据包同步。

## 7. 验收

- 任意目标版本（含 `3.7.2`、`3.6.1` 近似、`3.7.3-dev.eca73d57`、未知 `3.6.5`、未来 `4.0.0`）能解析出确定基座/能力集/近似提示。
- 25 个基座快照 sha256 与 `MANIFEST.json` 一致；`eca73d57` 基座与 `fixtures/xime/base/xime.yaml` 一致（sha256 `c7ffe053...`）。
- 所有基座字段在阶段 1.2 映射到 Feature 或 `always`；特性引用版本均在目录。
- 全部模板 × 目标版本兼容性可计算（含 `liquidglass` 的 `>=3.6.1` 与 `3.6.1` 非 tag 处理）。
- 特性矩阵初稿（`05-feature-matrix-draft.md`）可用于阶段 1.2 直接转 TOML。

## 8. 版本数据包格式（远程更新预留，阶段 1.2 设计）

> 目录随包离线发布（`crates/xime-versions/catalog/` 内嵌）；后续支持远程「版本数据包」
> 更新而无需重发应用。本节为格式与校验预留设计，阶段 1 只落格式与校验规则，不做下载器。

### 8.1 包结构

```
xime-version-pack/
  pack.toml            # 包清单（下述字段）
  versions.toml        # 与内嵌目录同格式（§2 落库文件）
  features.toml        # 与内嵌目录同格式（§3 落库文件）
  bases/               # 可选：新增/更新的基座快照
    <version>/xime.yaml
    xime.yaml          # 最新快照基线
```

`pack.toml`：

```toml
[pack]
format = "ximecgen.versions/1"     # 包格式 id（破坏性变更时递增）
generated_at = "2026-12-24"
generated_by = "ximecgen-cli version pack"
min_app_version = "0.1.0"          # 宿主应用最低版本（格式兼容门控）

[[files]]
path = "versions.toml"
sha256 = "..."
bytes = 12345

[[files]]
path = "features.toml"
sha256 = "..."
bytes = 23456

# 签名预留（阶段 1 不实现，字段先占位）
[signature]
# algorithm = "ed25519"            # 预留
# public_key = "..."               # 预留
# value = "..."                    # 预留
```

### 8.2 校验规则（加载时全部执行）

1. `pack.format` 以 `ximecgen.versions/` 开头且主版本 ≤ 宿主支持版本；
2. 每个 `files[]` 的 sha256/bytes 与实际文件一致（sha256 复用 `Catalog::resolve_base` 同款实现）；
3. `versions.toml` + `features.toml` 解析为 `Catalog` 后跑 `check_integrity()`（引用完整性、latest 唯一、版本不重复）；
4. `min_app_version` ≤ 宿主版本；
5. 合并策略：包内版本条目**追加/覆盖**内嵌目录同 version 条目（包优先），特性同 id 覆盖；`latest` 以包为准。

### 8.3 更新流程（预留）

1. 拉取 `pack.toml` → 校验 8.2 → 原子交换到本地缓存目录；
2. 校验失败保留旧包（内嵌目录恒为兜底）；
3. 应用升级日志列出新增版本/特性（diff 内嵌目录与包目录）。

### 8.4 上游监测

`scripts/research/upstream_check.py <xime-repo>`：对比目录收录版本与上游 stable tag，
输出新 tag 候选 + 基座差分报告（Markdown/JSON），供 §6 SOP 第 1–4 步使用。
