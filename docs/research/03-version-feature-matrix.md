# Xime 版本锚点与特性矩阵素材（阶段 0.3）

> 范围：**v3.3.0 起**（2026-10-21）的版本锚点、基座差分与特性候选表；更早历史仅在「早期速览」保留结论。
> 素材来源：
> - `scripts/research/version_diff.py`（本仓库）对稳定 tag 的 `app/src/main/assets/xime.yaml` 键路径差分，机器产出见 `docs/research/version-diffs.{md,json}`。
> - `~/StudioProjects/Xime`（remote `https://cnb.cool/ximeiorg/Xime`，本地镜像）git 历史；提交「首次进入稳定 tag」用 `git tag --contains <c> --sort=creatordate` 核验。
> - 模板 `metadata.app_version` 锚点来自 `fixtures/xime-layouts/*/xime.custom.yaml`。
> - 早期（v2.x）基座差分与三份 scout 报告见旧报告（已归档，见文末）。

## 1. 稳定 tag 与发布日期（2026-05 起）

| tag | 日期 | | tag | 日期 |
| --- | --- | --- | --- | --- |
| v2.0.0 | 2026-05-08 | | v2.8.4 | 2026-09-18 |
| v2.1.0 | 2026-05-19 | | v2.8.5 | 2026-09-19 |
| v2.1.1 | 2026-05-24 | | v2.8.6 | 2026-09-22 |
| v2.2.0 | 2026-05-27 | | v3.0.0 | 2026-10-06 |
| v2.3.0 | 2026-06-04 | | v3.1.0 | 2026-10-11 |
| v2.3.1 | 2026-06-05 | | v3.2.0 | 2026-10-15 |
| v2.4.0 | 2026-06-18 | | v3.2.1 | 2026-10-15 |
| v2.4.1 | 2026-06-18 | | v3.2.2 | 2026-10-16 |
| v2.4.2 | 2026-06-19 | | v3.2.3 | 2026-10-18 |
| v2.5.0 | 2026-07-15 | | v3.3.0 | 2026-10-21 |
| v2.5.1 | 2026-07-15 | | v3.4.0 | 2026-10-24 |
| v2.5.2 | 2026-07-17 | | v3.4.1 | 2026-10-27 |
| v2.5.3 | 2026-07-19 | | v3.4.2 | 2026-10-29 |
| v2.5.4 | 2026-07-23 | | v3.4.3 | 2026-10-30 |
| v2.6.0 | 2026-08-16 | | v3.5.0 | 2026-11-14 |
| v2.6.1 | 2026-08-17 | | v3.5.1 | 2026-11-16 |
| v2.6.2 | 2026-08-19 | | v3.6.0 | 2026-12-10 |
| v2.6.3 | 2026-08-20 | | v3.7.0 | 2026-12-19 |
| v2.6.4 | 2026-08-22 | | v3.7.1 | 2026-12-22 |
| v2.7.0 | 2026-08-25 | | v3.7.2 | 2026-12-22 |
| v2.7.1 | 2026-08-26 | | | |
| v2.7.2 | 2026-08-28 | | | |
| v2.8.0 | 2026-09-09 | | | |
| v2.8.1 | 2026-09-13 | | | |
| v2.8.2 | 2026-09-16 | | | |
| v2.8.3 | 2026-09-17 | | | |

注：
- v3.7.1 与 v3.7.2 同日打 tag；fixtures 基线快照 `b9e7b678` 在两者之后（`describe = v3.7.1-1-gb9e7b678`，纯重构提交，基座无变化）。版本目录的「最新」应取 v3.7.2。
- 浮动/调试标签忽略：`nightly`、`2.4.2-debug`、`2.4.2-debug2`、`3.6.0-alpha.2`（注意：**无 `v` 前缀**）、`v2.4.0-beta9-debug1/2`。
- alpha 标签在 v3.5.x/v3.6.x 区间较多（v3.5.0-alpha.1~5、v3.6.0-alpha.1~7），用于定位特性首发；稳定目录只收稳定 tag，非 tag 版本见 §5。

## 2. 基座 `xime.yaml` 差分（v3.3.0 起，机器产出）

脚本：`python3 scripts/research/version_diff.py <xime-repo>`（键路径规则：映射节点展开为 `a/b/c` 且父节点自身记为叶子；列表整体记为叶子，对应整段替换语义）。

基线 v3.3.0（2026-10-21）：**627 个键路径**。v3.3.0 之后仅 4 个区段有基座变化：

| 区段 | 日期 | 变化摘要 |
| --- | --- | --- |
| v3.4.0 → v3.4.1 | 2026-10-27 | 8 个 `color_schemes/*/special_key_bg_color_dark`（内置主题补齐特殊键暗色背景） |
| v3.4.3 → v3.5.0 | 2026-11-14 | + `fuzzy_pinyin.schemas` |
| v3.5.0 → v3.5.1 | 2026-11-16 | + `keyboard/qwerty_14/17/18/keys/*`（合并键段补齐功能键 delete/enter/mode_change/shift/space 的键值） |
| v3.5.1 → v3.6.0 | 2026-12-10 | + `keyboard/key/alpha`、`keyboard/key/rim`；+ `keyboard/numbers_pad`（大写数字方案专用键盘，26 键含 layout/keys/schemas/button_layout） |

v3.3.0 之前各区段见旧报告归档（关键：v2.4.0 keyboard/colors+keys+shadow、v2.4.2 metadata 取代 customization、v2.5.0 段化 keyboard、v2.5.2 layout.rows、v2.6.0 主题大扩容、v2.8.0 fonts/spacing/t9、v2.8.2 qwerty_14/17/18、v3.0.0 新 schema、v3.1.0 section type、v3.2.0 面板、v3.3.0 row_align/columns）。

**v3.6.0 → v3.7.2 基座无变化**：v3.7.0 的「按键级文字色 + 面板/T9/笔画/手写配色」属于解析器/渲染层能力，锚点是 Kotlin 提交（§3）。

## 3. 特性锚点表（版本 → 特性 → 配置路径 → 源码依据）

格式：首次进入稳定 tag｜特性｜配置路径｜源码/提交依据。

### v3.3.0（2026-10-21）

| 锚点 | 特性 | 配置路径 | 依据 |
| --- | --- | --- | --- |
| v3.3.0 | 行宽与对齐策略 `row_align` / `columns` | `keyboard.<s>.layout.row_align` / `columns` | c499ddb4（2026-10-18）feat(keyboard): 添加键盘行宽与对齐策略配置 |

### v3.4.0（2026-10-24）

| 锚点 | 特性 | 配置路径 | 依据 |
| --- | --- | --- | --- |
| v3.4.0 | 键盘贴底显示（设置页，非布局配置字段） | —（设置项） | 7b4c92b5（2026-10-22）feat(keyboard): 新增键盘贴底显示功能 |

### v3.4.1（2026-10-27）

| 锚点 | 特性 | 配置路径 | 依据 |
| --- | --- | --- | --- |
| v3.4.1 | **配置合并从整块替换改为逐字段回退**（合并规则定型） | 全局合并语义 | 578ac4f0（2026-10-27）feat(settings): 配置合并从整块替换改为逐字段回退；bd5167a9（2026-09-04）引入字段级 fallback |
| v3.4.1 | 首帧兜底布局含 shift/delete；配置更新后重组 | 渲染行为 | 5fcd58f3（2026-10-27） |
| v3.4.1 | 内置主题特殊键暗色背景（基座 +8 路径） | `color_schemes/*/special_key_bg_color_dark` | version-diffs：v3.4.0→v3.4.1 |

### v3.5.0（2026-11-14）

| 锚点 | 特性 | 配置路径 | 依据 |
| --- | --- | --- | --- |
| v3.5.0 | **按键级外观**：圆角/背景/暗色背景（仅外观覆盖保留手势） | `keyboard.<s>.keys.<id>.corner_radius/background/background_dark` | abda05ac（2026-11-07）；KeysConfigHelper 解析键 + KeyStyle.kt `KeyStyleOverride` |
| v3.5.0 | 按键背景色支持主题色记号（accent 等） | `keys.<id>.background` 记号值 | f08fcf28（2026-11-07）；同提交统一回车键字号 |
| v3.5.0 | 候选选中背景色配置 | `color_schemes.<id>.candidate_selected_bg_color(_dark)` | 6fa218fe（2026-11-03） |
| v3.5.0 | 显式/默认 commit 手势区分（预览语义） | 手势 action 默认值语义 | 4373aa16（2026-11-05） |
| v3.5.0 | 五档 26 键字母字号（设置项，非配置字段） | —（设置项） | 3174fc2b（2026-11-10） |
| v3.5.0 | 模糊拼音 schemas | `fuzzy_pinyin.schemas` | 166b377e（2026-11-02）；基座 v3.4.3→v3.5.0 |

### v3.5.1（2026-11-16）

| 锚点 | 特性 | 配置路径 | 依据 |
| --- | --- | --- | --- |
| v3.5.1 | 合并键段（qwerty_14/17/18）功能键键值 | `keyboard/qwerty_14/17/18/keys/{delete,enter,mode_change,shift,space}` | 基座 v3.5.0→v3.5.1（+15 路径）；52613060 合并键布局功能键渲染修复 |

### v3.6.0（2026-12-10）

| 锚点 | 特性 | 配置路径 | 依据 |
| --- | --- | --- | --- |
| v3.6.0 | **玻璃键帽**：键帽不透明度 + rim 高光边（`KeyboardGlassConfig` 内部类） | `keyboard.key.alpha/alpha_dark/rim` | 269433dc（2026-11-28）Implement glass keyboard theme with adjustable opacity and rim effects；基座自 v3.6.0-alpha.3 起含字段（`3.6.0-alpha.2` 无 v 前缀且基座未含） |
| v3.6.0 | 玻璃态阴影禁用（阴影逻辑联动） | `keyboard.shadow.*` | 0954f1e3（2026-11-28）更新键盘阴影逻辑以支持玻璃效果 |
| v3.6.0 | 大写数字方案专用键盘 `numbers_pad`（合并键段实例） | `keyboard.numbers_pad.*` | 987884a8（2026-12-04）添加大写数字方案配置专用键盘及相关测试；基座自 v3.6.0-alpha.7 起含字段；schemas 绑定 `numbers` |
| v3.6.0 | 内置布局预设 + SVG 预览（`layout_presets/`） | 内置 assets（非用户配置） | 0900e53a（2026-12-09）LayoutPresets/KeyboardLayoutPreset；gboard/sougou/wetype 模板 |
| v3.6.0 | 上滑数字按布局配置直接上屏 | `keys.<数字行 id>.swipe_up` | ad22aa6d（2026-11-26） |
| v3.6.0 | 英文键帽文案 asciiKeyFaceText | 渲染行为 | 9647c7b1（2026-11-26） |
| v3.6.0 | 键盘配置加载缓存/性能 | 解析行为 | 324c53fb（2026-11-29） |

### v3.7.0（2026-12-19）

| 锚点 | 特性 | 配置路径 | 依据 |
| --- | --- | --- | --- |
| v3.7.0 | **按键级文字色**（含暗色变体），显式文字色优先、否则按背景亮度自动对比 | `keyboard.<s>.keys.<id>.text_color/text_color_dark` | 4283cfb6（2026-12-18）；KeysConfigHelper 解析键 + KeyBinding/KeyStyle textColor(Dark) |
| v3.7.0 | 面板/T9/笔画/手写按键级配色作用范围扩展 | 各 section `keys.<id>` | 4283cfb6 同提交（Stroke/T9/Handwriting/Panel 布局接入 styleFor） |
| v3.7.1/v3.7.2 | 当前最新（基座无变化；b9e7b678 = v3.7.1-1，纯重构） | — | git tag |

### 早期速览（v2.x，基座锚点为主）

| 首次进入 | 特性 | 依据 |
| --- | --- | --- |
| v2.4.0 | `keyboard.colors/keys/shadow`、`xime_index.base_urls`；移除 `style` PC 字段与 `wubi_radicals` | 基座差分 |
| v2.4.2 | `metadata` 取代 `customization` | 基座差分 |
| v2.5.0 | 段化键盘（`keyboard/qwerty`、`qwerty_en`、`key.corner_radius`、`button_layout`） | 基座差分 |
| v2.5.2 | `layout.rows` | 基座差分 |
| v2.6.0 | 主题大扩容（gradient/lilac 等 + 每主题多色） | 基座差分（+235） |
| v2.8.0 | `keyboard.fonts` 四字体、`key.spacing_x/y` 与按键盘覆盖、t9 配置、字段级 fallback | fbd3d9a6、76a3e275、c2f230d7、bd5167a9 |
| v2.8.2 | 合并键布局 qwerty_14/17/18 | 31f875cb（2026-09-13） |
| v2.8.6 | schemas 绑定（内置） | 基座差分 |
| v3.0.0 | 新版键盘 schema（破坏性）：7 手势槽、`long_press` 统一、`display/bubble` 分离、动作系统重构、T9 手势配置、深色功能键背景、气泡文本控制 | 1c37d462、786dba31、95f33205、6e992998、0db14795 |
| v3.1.0 | section `type` 声明与独立按键布局 | 1d32a825（2026-10-07） |
| v3.2.0 | `number`/`common_symbols` 面板布局（columns/full） | 8bcfd014（2026-10-11） |
| v3.2.1 | `long_press` 直写单动作语法 + 气泡控制 | 9a8b196b（2026-10-15） |

## 4. 模板 `metadata.app_version` 锚点

来自 `fixtures/xime-layouts/*/xime.custom.yaml`（15 个模板）：

| 模板 | app_version | 模板 | app_version |
| --- | --- | --- | --- |
| adcd | >=3.4.0 | number_rows | >=3.0.0 |
| colorful | （无） | piano | （无） |
| comma_period | >=3.0.0 | sougou | >=3.5.0 |
| fcitx5 | >=3.0.0 | wetype | >=3.5.0 |
| flypy | >=2.4.2 | wubi_compact | >=2.4.2 |
| gboard | >=3.5.0 | msdouble | >=2.5.0 |
| liquidglass | >=3.6.1 | liquidglass-round | >=3.6.1 |

- gboard/sougou/wetype 与 v3.6.0 的 `layout_presets` assets 同源（0900e53a 提交引入 gboard/sougou/wetype 预设），可作为「Xime 内置预设 ↔ 模板」对应关系。
- liquidglass 两个模板要求 `>=3.6.1`，但 **v3.6.1 无 git tag**（见 §5）。

## 5. 版本解析规则与首批受支持版本

- **首批受支持版本（目录收编）**：v3.3.0（当前默认基线起点）~ v3.7.2 全部稳定 tag（16 个）+ 最新基座快照；历史快照至少收 v3.0.0（新 schema 分界）、v3.2.0（面板）、v3.5.0（按键外观）、v3.6.0（玻璃）、v3.7.2（最新）。
- **未知/中间版本回退**：取不高于目标的最近稳定 tag 快照 + 「近似」提示（如目标 3.6.1 → 归并 v3.6.0 快照，提示「3.6.1 无 tag，按 3.6.0 处理」）。
- **非 tag 版本**：v3.6.1（liquidglass 模板声明）以非 tag 形式发布；版本目录需支持非 tag 条目（记录 release 日期/包）或归并到 v3.6.0。`3.6.0-alpha.2`（无 v 前缀）说明 tag 命名不统一，目录解析要容错。
- **特性锚点口径**：基座 diff 只覆盖字段引入；解析器/渲染层特性（v3.4.1 合并规则、v3.7.0 文字色等）用 Kotlin 提交锚点，版本目录 Feature 条目需支持两种锚点类型。

## 6. 遗留与后续

- [ ] 版本目录 `catalog/versions.toml` 落库（16 个 v3.3.0+ 条目：版本号/tag/日期/基座哈希/摘要）。
- [ ] `catalog/features.toml` 按 §3 落库（含锚点类型：base-diff / kotlin-commit）。
- [ ] 历史基座快照补齐（阶段 0.4：`fixtures/xime/base/<version>/`）。
- [ ] v3.6.1 非 tag 版本的发布记录来源（release notes / 包版本号）确认。
- [ ] 上游差异检查 SOP 脚本化（复用 `version_diff.py --json` + 报告 diff）。