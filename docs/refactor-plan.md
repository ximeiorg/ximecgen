# Xime Config Generator 重构开发计划（Rust + GPUI Kit）

> 状态：规划稿（2026-12-24），不含代码实现。
> 可勾选任务清单见 `docs/TODO.md`（与本计划配套，开发时逐项勾选）。
> 目标：以 Rust 为核心重做桌面三端（macOS / Windows / Linux）与 Web，把「复刻 Xime 键盘 UI」沉淀成与 UI 框架无关的共享核心，统一预览表现；以 `Xime-layouts` 作为内置模板库；支持 Xime 目标版本与特性能力管理；为后续「电脑推送布局包到手机」预留扩展点。Android 编辑/预览端暂不投入，但**条件性验证 GPUI Android 宿主**：若阶段 0.5 spike 证明可行则一并统一，否则现有 `app/` 冻结。

---

## 1. 现状与问题

### 1.1 当前项目（ximecgen）

- **Android**：Kotlin + Jetpack Compose，自带一套 `KeyboardPreview.kt` 渲染。
- **Web**：React + TypeScript，自带一套 `PreviewPanel.tsx` 渲染。
- **共享核心**：`crates/xime-config-core`（Rust），只做 YAML 解析、JSON Pointer ops、校验、导出，状态载体是 `serde_json::Value` 动态树；通过 JNI / WASM 给两端使用。
- 模板来源：`index.ximei.me/layouts/index.yaml` 远端索引 + 在线拉取（离线回退内置副本）。

**核心问题**

1. **预览逻辑两套实现**（Compose / React），布局几何、配色派生、手势表现各自维护，必然漂移。
2. **预览不是 Xime 的完整复刻**：目前约等于「简化的 26 键示意」，大量细节未覆盖（见 §4.2）。
3. **配置核心只有动态树**，没有「与 Xime 合并规则一致的已解析（resolved）模型」；渲染端各自从 JSON 里猜字段和默认值。
4. **多端没有统一的场景描述**：新增桌面端若再写一套预览，会变成三套。
5. **模板库没有成为产品能力**：缺少离线模板、资源化布局（`.xly`）的完整导入/导出/编辑工作流。
6. **没有设备推送通路**（Xime 已有可用基础，见 §4.9）。

### 1.2 目标平台与框架事实

- `gpui-kit = "1.1.0"`：一个依赖包含 GPUI + 无样式原语 + 75+ 组件，桌面 macOS / Windows / Linux **稳定**。
- GPUI Kit 的 **WebAssembly 官方定位为「仅用于演示」**：单 canvas、单顶层窗口、字体库为空、CJK 需自带字体/回退，不作为成熟应用分发路径。
- GPUI Kit 的 **移动端为实验性、依赖平台**：基于 `gpui-mobile` fork，官方仅验证过 iOS 模拟器示例与有限范围的聊天区域（含 Android 有限验证），明确说明「其他组件与完整应用布局尚未在移动端验证」，Android 宿主路径需单独评估，且示例依赖的 `gpui-pre` 版本与 Kit 当前版本需要对齐。**不能视为可直接用于 Android 的成熟方案**，只能做限时 spike 验证（见 §3.5）。
- Xime 配置来源（目标基线）：
  - 基座：`Xime/app/src/main/assets/xime.yaml`（当前 1282 行，含 `keyboard` 各键盘段）。
  - 合并规则：`xime.custom.yaml` 只写差异，未写字段回退基座；**列表整段替换**（`layout.rows` / `schemas` / `base_urls`）；不是 Rime patch 层；按键级「仅外观覆盖」保留原点按/滑动配置。
  - 解析器行为：Kaml / YAML 1.2 core schema（`y`/`n` 保持字符串）、字段顺序与未知字段保留。
  - 模板：`Xime-layouts` 共 15 个目录（adcd、colorful、comma_period、fcitx5、flypy、gboard、liquidglass、liquidglass-round、msdouble、no_bubble、number_rows、piano、sougou、wetype、wubi_compact），GPL-3.0。
  - 布局包两种格式：单 `.yaml`（纯 `xime.custom.yaml`）；`.xly`（zip，根级 `xime.custom.yaml` + 可选 `sounds/ themes/ fonts/`，导入解压到 `rime/`；`images/` 等预览素材不打包）。

### 1.3 目标与非目标

**目标**

- 桌面三端 + Web 可用的布局编辑器 + 实时预览 + 模板库 + 导入/导出。
- 一个**平台无关的键盘布局与交互核心**，让桌面与 Web 使用同一份结果，保证表现一致；Web 优先评估与桌面共用 GPUI 视图，不通过则以 React 壳作为 fallback。
- 尽可能**逐字段、逐像素复刻** Xime 的键盘配置与渲染细节（按优先级分阶段）。
- 以 `Xime-layouts` 为模板来源（全量内置，跟随 Xime 最新基线）：用户选择模板或直接导入 `.yaml`/`.xly` → 派生出自己的工作副本（含资源，可继续导入图片/字体/音效等资源）→ 编辑 → 导出 `.yaml` 或 `.xly`。
- 记录并预留「连接电脑推送布局包」能力：支持 `.yaml` 单文件与 `.xly` 布局包。

**非目标（明确不做，避免范围失控）**

- 不做完整输入法 / Rime 引擎 / 真实拼音候选与组词逻辑；候选栏只做样式与静态示例内容。
- **Android 编辑/预览端暂不投入**：现有 `app/` 冻结，不做 JNI/Compose 预览改造；**唯一例外**是阶段 0.5 的 GPUI Android 宿主 spike——若验证通过（完整编辑器布局/输入法/字体/文件/性能均达标），则 Android 纳入统一 GPUI 三端方案；否则保持冻结。
- 不执行布局包里的任何脚本；`.xly` 只允许白名单资源。
- Web / Android 是否用 GPUI 统一视图以阶段 0.5 的 spike 结果为决策门，不盲目押注（见 §3.5）。

---

## 2. 目标架构

### 2.1 分层与数据流

```
Xime-layouts / 远端索引 / 本地 .yaml .xly / 用户工程
                    │ 导入
                    ▼
            WorkingDocument（无损 YAML 文档树，保留字段顺序/未知字段）
                    │ 编辑（JSON Pointer ops / 表单 / 手势 / 原始 YAML）
                    │
     Xime 版本目录（xime-versions）──► 目标版本 TargetVersion（最新 / 固定版本）
        │ 版本目录 + 特性矩阵 + 分版本基座快照
        ├─► 基座 xime.yaml（按目标版本选择）
        └─► CapabilitySet（该版本支持的特性/字段集合）
                    │ 合并 + 能力门控
                    ▼
            ResolvedConfig（强类型、已补默认值、已校验、含 unsupported_fields）
                    │ + PreviewContext（设备档、方向、明暗、面板、交互状态）
                    ▼
        xime-keyboard-core：布局计算 + 交互状态机（纯 Rust，无 UI 依赖）
                    │
                    ▼
            KeyboardScene（渲染无关场景 IR：图元 + 命中图 + 语义 ID）
                    │
                    ▼
    xime-keyboard-render（纯 Rust 共享渲染器：tiny-skia + cosmic-text/swash）
                    │ 输出 RGBA 位图 / PNG（同一渲染器，所有端共用；不依赖 SVG）
        ├── xime-keyboard-gpui：`KeyboardPreview` GPUI 组件（纹理贴图 + 交互状态机 + 输入事件 + 缓存）
        │     ├── 桌面三端应用（主路径）
        │     ├── Web 同源 GPUI（阶段 0.5 spike 通过后复用同一组件）
        │     └── Android GPUI 宿主（条件项，spike 通过后复用同一组件）
        ├── [fallback] React 壳 + Canvas 位图显示（仅 Web，复用 core 状态机）
        └── PNG（黄金测试、模板缩略图、文档）
```

> Android：若 GPUI Android spike 通过则复用 GPUI 视图 + 共享渲染器位图；否则现有 `app/` 冻结、不做 JNI/Compose 预览。后续设备推送的对象仍是手机上的 Xime 输入法（见 §3.6），不受影响。

关键原则：

1. **唯一编辑状态源**是 `WorkingDocument`（无损动态树）；`ResolvedConfig` 是派生结果，不反向编辑。
2. **唯一预览语义源**是 `xime-keyboard-core`：几何、配色、字号规则、命中分区、手势状态迁移全在这里；渲染器只负责把图元画出来。
3. **可确定性测试**：同一输入（文档 + 基座 + 上下文）必须产出字节级一致的 `KeyboardScene`。
4. **像素也由共享核心产出**：`xime-keyboard-render` 是唯一的键盘视觉实现（纯 Rust 2D 光栅化 + 共享文本栈），各端只负责显示位图/纹理与转发输入，不再各自重绘键帽；如需平台原生渲染加速，只能作为可选 fast path，并通过与共享渲染器的像素门禁。
5. 渲染器保持「薄」：平台 UI 框架只负责窗口、编辑器控件、显示纹理和事件坐标转换；不承载键盘布局/配色/文本规则。

### 2.2 Workspace / Crate 规划

| 位置 | 职责 | 备注 |
| --- | --- | --- |
| `crates/xime-versions` | Xime 版本目录、特性能力矩阵、分版本基座快照索引与更新校验 | 纯数据 + 能力解析，不依赖 UI；见 §3.7 |
| `crates/xime-config-core` | 文档层（解析/导出/ops/校验）+ 新增合并层与 Resolved 模型、基座默认值、版本门控 | 保持现有 JNI/WASM 文档 API 稳定，增量演进 |
| `crates/xime-keyboard-core` | 布局引擎、主题/配色解析、场景 IR、交互状态机、文本布局约束 | **核心中的核心**，不依赖 GPUI / Compose / JS |
| `crates/xime-keyboard-render` | 纯 Rust 共享渲染器：把 `KeyboardScene` 光栅化为 RGBA 位图 / PNG；`tiny-skia` + `cosmic-text`/`swash` + `image` | 所有端共用同一套像素输出；黄金测试、模板缩略图也用它；不用 SVG 作为预览/基准 |
| `crates/xime-keyboard-gpui` | 可复用 GPUI 组件 `KeyboardPreview`：把 core/render 封装成组件（props/事件/交互模式/静态缩略图/纹理缓存/无障碍） | 唯一依赖 `gpui-kit`/GPUI 的键盘预览层；桌面直接复用；Web/Android 统一 GPUI 时同源复用；core 仍无 GPUI 依赖 |
| `crates/xime-layouts` | 模板库索引、内置快照、`.yaml`/`.xly` 导入导出、资源与安全校验 | 远端同步逻辑可选 |
| `crates/xime-device-link` | 设备推送抽象与协议客户端（先接口 + 手动 URI/上传实现，后续补 P2P） | 见 §4.9 |
| `apps/desktop` | GPUI Kit 应用（macOS / Windows / Linux；若 spike 通过则同源 Web/Android 入口） | 取代现有 Web/Android 编辑器成为主产品 |
| `apps/cli` | AI 友好命令行：工程/配置查询与批量修改、版本特性查询、校验、预览渲染 PNG/场景、模板/资源、导入导出、后续设备推送 | 与桌面端共享 core/versions/layouts/render，不依赖 GPUI；供 AI/CI/脚本使用（§3.11） |
| `web/`（现有） | 候选 fallback：保留 React 壳 + 接入 core/render WASM 位图；若阶段 0.5 spike 通过，可由统一 GPUI Web 入口替代/退役 | 仅在 GPUI Web 方案未通过时投入 |
| `app/`（现有 Android） | 冻结，不再投入 JNI/Compose 预览；仅当 GPUI Android spike 通过时改为 GPUI 宿主接入 | 条件性统一 GPUI |

依赖方向严格单向：`versions` ← `config-core` ← `keyboard-core` ← `keyboard-render` ← `keyboard-gpui` ← `apps/desktop`；`layouts` 与 `keyboard-svg`（已合并入 render）不依赖 UI。

---

## 3. 核心模块设计

### 3.1 配置核心（xime-config-core）

在保留现有文档 API（parse / to_yaml / applyOps / validate / FieldDescriptor）基础上新增：

1. **基座快照与目标版本（配合 §3.7 版本管理）**
   - 默认跟随 Xime 最新版，同时支持用户在工程中固定选择任意受支持的 Xime 版本；每个受支持版本都有一个 `xime.yaml` 基座快照（记录 Xime 提交/版本、文件哈希与许可证），最新版始终内置，历史快照用于固定版本预览与回归对比。
   - 同步机制：提供基座同步脚本/检查任务，从 Xime 上游拉取最新 `xime.yaml`、`docs/config_examples`、`layout_presets`；CI 定期检测上游变化并生成差异报告（新增/删除/改名/默认值变化字段），提示更新版本目录与特性矩阵，更新后跑全量回归。
   - 解析输入为「文档 + 目标版本」：选取该版本基座合并 + 应用该版本 `CapabilitySet` 门控；模板/工程声明 `metadata.app_version` 的目标范围，做兼容性提示与降级说明。
   - 渲染引擎按键盘 section 模块化，Xime 新增字段/键盘段时先保证不崩、不丢数据，再按 parity 流程补齐视觉与交互；对目标版本不支持的字段在预览中按该版本行为忽略，并在校验/导出中显式列出。
2. **合并层（对齐 Xime / KeysConfigHelper 语义；完整盘点见 `docs/config-coverage.md`）**
   - 标量/映射：逐字段覆盖，未写回退基座。
   - 列表：`layout.rows`、面板 `layout`、t9 `layout`、`side_symbols`、`base_urls` 等**整段替换**；**`schemas` 是并集追加**（`correction.schemas` / `fuzzy_pinyin.schemas` 同样追加），不是替换；空 `base_urls` 回退内置。
   - `keyboard.actions` 动作预设（`label/action/value/icon/display` 等）+ `{ use: 名称 }` 引用展开；未知预设告警但不崩。
   - `keyboard.*.keys.<id>`：普通覆盖 vs **仅外观覆盖**（`corner_radius` / `background` / `background_dark` / `text_color` / `text_color_dark`）保留原点按/长按/滑动配置；T9/笔画按键级配色同理保留内置行为。
   - 段类型与自定义段：`keyboard.<section>.type`（`full/t9/stroke/handwriting/columns`，缺省按保留段名推断）；任意自定义 section 通过 `layout + keys + schemas` 生效；多个 T9/笔画变体并存。
   - 行解析：数组行、对象行（`keys` + `align` + `width`）、标量行、合并键组 `[q, w] → qw`（含合并键默认手势规则）、`columns`、`row_align`；行数上限 5、缺行补齐规则按阶段 0 核对。
   - 手势解析：7 槽位（`tap/double_tap/long_press/swipe_up/down/left/right`）、字符串简写按槽位默认动作、`long_press {display?, values≤10}` + 直写单动作兼容、`display`/`bubble` 独立、`label` 字符串或数组、`@` 图标、`icon`、`width <= 0` 忽略、`double_tap` 仅 shift；完整 `action` / `command` 表以 Xime 源码 `GestureAction.kt`/`KeyActionRegistry.kt` 为准。
   - 颜色：`0xAARRGGBB` / `0xRRGGBB` 解析、`_dark` 变体、记号 `accent/primary/special/key/keyboard`（支持 `theme.` 前缀、大小写不敏感）、派生规则（选中文字/背景、暗色提亮、对比文字色规则、`alpha`/`alpha_dark` 只压低不抬高、玻璃暗色补偿）；`color_schemes` 还支持 `keyboard_background`、`key_background`、`candidate_bar_background`（solid/gradient/image + overlay_alpha 等）与 `dynamic_color`；`keyboard.background`（v3.6+）与源码 `KeyboardGlassConfig` 对应需记录怪癖。
   - 非视觉顶层：`metadata` 全字段（`app_version` 不满足仅警告）、`style` 含 PC-only 字段（`font_size`/`candidate_count`/`show_code_hint`/`horizontal`，需平台能力标注）、`style` 旧字体别名与 `keyboard.fonts` 优先级核对、`correction` / `fuzzy_pinyin`。
   - 字体查找：`keyboard.fonts` 四字体 + 路径规则（绝对路径/`rime/` 前缀/相对路径/仅文件名）+ 默认 `key_label_font` 回退内置 ChaiPUA + `.ttf/.otf/.woff/.woff2` + 失败回退。
   - 版本/平台：v3.0 新版键盘 schema 是破坏性变更（旧 `'` 逗号、旧长按数组、3 行 rows 等），由版本能力集做门控与迁移提示；记录 Android-only / PC-only 差异。
3. **Resolved 强类型模型**
   - 覆盖 `metadata`、`style`、`color_schemes`、`keyboard.colors / background / key / shadow / glass / fonts`、各键盘段（`qwerty`、`qwerty_en`、`qwerty_tablet`、`qwerty_en_tablet`、`number`、`common_symbols`、`number_tablet`、`common_symbols_tablet`、`t9`、`stroke`、`handwriting`、`voice` 等）。
   - 输出可序列化（给 WASM/JNI/测试用），但 Rust 端直接用强类型。
4. **怪癖与废弃字段清单**（写入 `docs/config-quirks.md`，实现时逐条确认）
   - 例：`common_symbols` 段名 vs 渲染层间距/圆角查找键名是 `symbol`；`style.font_size` 为死字段；`display: bubble` 不上键帽；字号按文案长度兜底（`>2` 字符与 2 字符不同档、面板功能键 14sp 写死）；`mode_change` 与 `mode_change_number/common_symbol` 的目标记忆差异；`earth` 文案 `@language`；`y`/`n` 引号规则等。
5. **测试基线**
   - 解析/合并/往返回归：Xime `docs/config_examples` 全部样例 + 基座 + `Xime-layouts` 15 份模板。
   - Resolved 模型快照测试（JSON golden），字段未知保留、顺序保留。
   - 与 Xime 行为对照：从 Kotlin 侧抽取关键合并/解析用例表（以测试数据形式，不引入 Kotlin 依赖）。

### 3.2 键盘核心（xime-keyboard-core）

#### 输入

- `ResolvedConfig`（含当前选中方案、明暗模式、当前键盘 section、目标 Xime 版本与其能力集 `CapabilitySet`）
- `PreviewContext`：
  - 设备档：手机竖屏 / 手机横屏 / 平板（`smallestWidth ≥ 600dp`）/ 浮窗（可选）、可用宽高（dp）、安全区、密度。
  - 状态：`dark`（显式浅/深/跟随）、`isAsciiMode`、Shift 状态（single/caps/off）、当前面板、候选栏状态、字体资源可解析表（工程内 `fonts/`）。
  - 语言/方案名（空格键文案、候选栏示例）等上下文。

#### 输出：KeyboardScene（场景 IR）

- 单位统一为逻辑 dp（渲染器按设备缩放）；输出层序（z-order）。
- 图元类型（最小集合，避免成为通用 UI 框架）：
  - `Group` / `Clip`
  - `RoundedRect`（纯色、线性/径向渐变、图片填充、每角圆角、透明度、rim/高光边、阴影参数）
  - `Text`（文本、字体族/字号/字重、颜色、对齐、最大宽/行数/省略策略、基线锚点）
  - `Icon`（语义图标 id：shift/delete/enter/space/earth/symbol/emoji/voice/cursor 等）
  - `Image`（背景图、模板资源）
  - `Bubble` / `Overlay`（按压气泡、长按列表、上/下滑提示层）
- 语义元数据：每个键的 `key_id`、section、命中矩形、手势区域（tap / double_tap / long_press / swipe 四向）、可编辑区域指针（对应配置 JSON Pointer），供：
  - 渲染器命中测试与交互
  - 编辑器点击按键定位到对应配置项
  - 测试与无障碍标号
- 候选栏：独立区域，包含配色、高度、候选样式；内容可由上下文提供静态示例。

#### 交互状态机（同属 core，不放在 UI 里）

- 输入事件：`PointerDown / Move / Up / Cancel`、时间推进（长按计时）。
- 输出：状态变化 + 轻量命令（`SetPanel`、`ToggleAscii`、`ShiftSingle/Caps`、`PressKey`、`ShowBubble`、`CommitText` 等仅用于预览反馈）。
- 覆盖：
  - 点按选中/高亮、长按气泡与长按列表（`long_press.values`，`display: key/bubble/both`）、双击（`double_tap`）。
  - 四向滑动阈值（对齐 Xime 约 40dp）与上/下滑提示显示规则（`display: bubble/key/both`、`bubble: false`、多行/首行截断）。
  - 功能键行为预览：Shift 单击/双击、中英切换、面板切换（`mode_change` 记忆 vs 显式数字/常用符号）、删除长按重复/上滑清空/下滑撤回、返回字母键盘等。
  - 预览编辑模式区分：编辑态点击按键 = 选中并编辑手势；模拟态点击 = 触发上屏/切面板（例如用工具栏开关或 `Alt` 临时切换），避免现有「点按键即编辑」与交互演示冲突。
- 动画：按压缩放、气泡淡入、键帽按压态等的**参数由 core 给出**（时长/曲线/缩放比），渲染器执行。

#### 布局与视觉覆盖范围（parity checklist）

按 Xime 源码逐项提取，分优先级实施：

> 完整配置项盘点与已发现缺口见 `docs/config-coverage.md`；以下为覆盖范围（阶段 0 逐字段转入 `docs/parity-matrix.md`）。

- **P0（首版必须）**
  - 26 键中文 / 英文（`qwerty` / `qwerty_en`）手机竖屏；`qwerty_14/17/18` 合并键布局与自定义全键盘段（`type: full` + 任意段名）。
  - 行布局：`layout.rows`（数组/对象行、最多 5 行、缺行补齐规则）、`columns`、`row_align`（uniform / stretch）、行宽 `width`、合并键组、标量行、键宽权重（`keys.<id>.width` 与功能键默认宽度）、行内/行间 spacing（`spacing_x/spacing_y` 及各键盘覆盖）。
  - 手势与动作：7 槽位、字符串简写默认动作、对象字段（`label` 字符串/数组、`action/value/display/bubble/icon`）、`long_press {display?, values≤10}` + 单动作兼容、`display`/`bubble` 独立、`keyboard.actions` 预设与 `{use}`、完整 `action` / `command` 集（未知动作告警降级）、`width<=0` 忽略、双击仅 shift、左右滑切换约束。
  - 按键样式：圆角、键帽/功能键/软功能键（comma/earth/space 等）分类、按键级外观覆盖（仅外观合并/主题色记号/自动对比文字色/显式文字色优先/作用范围）、`button_layout: standard/compact`（全键盘段继承规则）、主文案/上滑/下滑/左/右提示/图标、字号选择规则、按压/激活态。
  - 配色：`color_schemes` 全部颜色字段（含 selected 变体、`keyboard_background`/`key_background`/`candidate_bar_background`、solid/gradient/image + fit + overlay、`dynamic_color` 近似）、`style.color_scheme` 字符串/对象形式、`keyboard.colors` 回退、背景遮罩、对比文字色、`keyboard.background`（alpha/alpha_dark/blur_radius/corner_radius，玻璃态阴影禁用与暗色补偿）。
  - 键盘底板：背景、圆角、内边距、安全区；候选栏基础样式（高度、配色、候选/选中状态）。
  - 面板完整配置：`number`（columns：left 键柱/rows/right、固定列宽、功能键 id、`back` 图标与位置记忆、enter/delete 动作覆盖）、`common_symbols`（full 行布局、功能键 id、中文形态符号/半角例外、`symbol` 键名怪癖）、平板变体 `number_tablet` / `common_symbols_tablet`。
  - 九键 `t9`：三列 `layout`、`keys` 数字/功能/自定义键、`side_symbols`、内置默认键面/长按/上滑、按键级背景/文字色（不支持按键圆角）、`type: t9` 多段变体。
  - 笔画 `stroke`（键 id 按标签、locale 差异、side_symbols、默认手势、按键级配色）与手写 `handwriting`（右侧标点列/底栏键 id、完整按键外观）；`type: stroke/handwriting`。
  - 平板基础档：`qwerty_tablet` / `qwerty_en_tablet`（整段替换、keys 不继承基础段）、平板内衬/圆角/间距规则。
  - 手势气泡、长按列表、按压提示与 `bubble` 独立语义的呈现规则。
- **P1（1.0 前完成）**
  - 手机横屏（拆分行/每行前后各取一半、奇数中间键重复、阶梯缩进、紧凑字号、2dp 行距、分体/两侧布局）。
  - 平板 `*_tablet` 全键盘与面板细节、`t9/stroke/number/symbol` 覆盖键与 `_tablet` 覆盖、平板圆角下限规则。
  - 阴影（`shadow.enabled/elevation/shape_radius`，默认值差异核对、玻璃态禁用）、`key.alpha/alpha_dark`（只压低不抬高）、`rim`（上下高光边）、玻璃/背景模糊分层合成（预览标注近似）。
  - 字体配置：`key_font/key_label_font/candidate_font/comment_font` 精确路径规则、默认 `key_label_font` 回退 ChaiPUA、`.ttf/.otf/.woff/.woff2` 导入、加载失败回退。
  - 轨道切换与状态：中英、Shift/Caps、`double_tap` 锁定、`mode_change` 长按菜单、emoji/symbol/clipboard 路由、`switch_route`、`cycle_schema`、`select_candidate`、`clear_all/undo_clear`、`repeat_space` 等预览命令。
  - `color_schemes` 的图片背景加载（工程/`.xly` 内 `themes/`）与 `key_background` / `candidate_bar_background` 渲染。
  - 非视觉配置解析/校验/保留：`correction.schemas`、`fuzzy_pinyin.schemas`、`metadata` 全字段（`app_version` 仅警告语义）、`style` PC-only 字段与旧字体别名优先级核对、平台能力标注。
  - 自定义 section / `type` 选择器：编辑器支持新增任意全键盘/T9/笔画/手写段并绑定 `schemas`；多 T9/笔画变体并存。
- **P2（可迭代增强）**
  - 音效预览（如 piano 的 `sounds/`，桌面播放 ogg）。
  - 动态配色 `dynamic`（Android Material You）以明确标注的预览近似替代。
  - 更多动画打磨、模板缩略图批量生成、导出预览图。
  - 自动回归：与真机截图更大矩阵比对。
  - 旧版 schema（v2.x）配置迁移辅助与兼容提示（新版默认；旧版只读解析/迁移建议）。

> 原则：每一项都要在 `docs/parity-matrix.md` 有「Xime 源码位置 / 配置字段 / 优先级 / 测试用例 / 当前状态」，避免“以为复刻了”。

#### 文本与字体策略（跨端一致的关键）

- 首版捆定一套开源字体（界面 + 键盘默认 CJK/拉丁），模板/工程可通过 `fonts/` 或系统字体覆盖。
- **文本测量与排版规则集中**：字号选择、多行/截断/省略、label 取首行/多行、面板写死字号等由 core 决定。
- **实际文本整形/光栅化由共享渲染器统一**：`cosmic-text`（`fontdb` + `rustybuzz` + `swash`）负责 shaping、断行、字形光栅化；使用同一份捆绑字体文件与同一套硅栅化参数，各端看到的字形位图一致（与平台原生文本系统无关）。
- 黄金测试以共享渲染器输出为基准；与 Xime 真机对比时允许字体实现差异，但几何、字号、文本框按约定对齐。
- GPUI WASM 字体为空 + CJK 覆盖问题在 Web 方案中单独处理（WASM 内加载同一份字体资源，不走浏览器系统字体测量）。

#### 共享渲染器（xime-keyboard-render）——「不依赖 UI 框架」的落地方案

核心不依赖 GPUI / Compose / JS，指**布局计算与像素生成都在纯 Rust crate 中完成**，平台只做宿主：

- **2D 图元**：`tiny-skia`（纯 Rust、可编译到 wasm）负责路径、圆角矩形、线性/径向渐变、图片填充、裁剪、透明度、混合；阴影用同尺寸模糊遮罩（自实现 box/Gaussian blur，或预生成模糊图层），rim/高光边用描边/渐变层。
- **图片与图标**：`image` 解码 PNG/JPG/WebP（背景图、资源图）；语义图标优先用内置 SVG 路径（`resvg`/`usvg` 解析后转路径，或预编译为图元），不依赖平台图标库。
- **文本**：`cosmic-text` + `fontdb` + `rustybuzz` + `swash`。共享字体查找、字体度量、断行/省略、字形缓存（glyph atlas）；CJK/多行 label 与 Xime 的规则由 core 提供参数；字形最终栅格进同一像素画布。
- **复杂效果实现**（不用 SVG，全部在共享渲染器内完成）：
  - **渐变**：`tiny-skia` 线性/径向渐变 + 多色标（支持 `keyboard_background` 的 `type: gradient`、`colors`/`colors_dark`、`angle`；支持角度换算与渐变兜底色）。
  - **模糊/阴影**：不依赖 SVG filter；对离屏图层实现可分离高斯/多次 box blur（纯 Rust 自实现或成熟小 crate）。键帽阴影 = 模糊遮罩 + 偏移绘制；气泡投影同理；结果确定且可缓存。
  - **玻璃/背景模糊**：`keyboard.glass` / 背景 `blur_radius` / `alpha` 通过分层合成实现——先绘制「键盘背后的模拟内容」（内置渐变/壁纸/用户背景图），按半径模糊成 backdrop 图层，再叠加半透明键盘底板、半透明键帽、`rim` 高光边，支持亮度/对比/混合模式；明确标注这是预览近似（Android 窗口模糊随系统能力变化）。
  - **图片背景**：`image` 解码后按 `fit`（cover / contain / fill / fit_width / fit_height / none）与 `angle`/裁剪变换绘制，叠加遮罩/半透明图层。
  - **层合成**：支持 alpha 合成、裁剪、遮罩、混合模式；按压/气泡动画在 overlay 层绘制并重新合成。
- **输出**：逻辑 dp 坐标 + 设备 scale 参数 → RGBA 位图（设备像素比下的整数像素）；需要落盘或对比时编码为 PNG。**SVG 不再作为预览输出、跨端口径或黄金基线**：SVG 滤镜/模糊在不同渲染器表现不一致，文本也依赖外部字体，无法保证复杂效果一致；仅可在无滤镜场景下作为可选调试/矢量检查（通过 feature 开关，默认不启用），不参与验收。
- **缓存性能**：静态底层（背景 + 键帽 + 文案 + 阴影）缓存为纹理；交互层（按压高亮、气泡、长按列表）按脏矩形重绘/合成，避免每帧整帧 CPU 光栅化。
- **各端如何显示**：
  - **GPUI（桌面）**：编辑器 UI 用 `gpui-kit`；预览区是自定义 GPUI Element，只负责把共享渲染器产出的 RGBA 纹理上传/贴图、按 scale 显示、转发指针事件；不重复实现键帽绘制。静态场景变化时才重新光栅化，按键/气泡动画走 overlay 图层。
  - **Web**：编译 `xime-keyboard-core` + `xime-keyboard-render` 到 WASM；React 只是宿主页面，Canvas `putImageData` 显示位图，编辑器 UI 沿用现有 React；不依赖浏览器字体测量。
  - **Android（条件项）**：若 GPUI Android 宿主 spike 通过，则与桌面共用 GPUI 视图 + 共享渲染器位图（Android 宿主仅提供渲染表面/输入/文件等平台服务）；否则不复刻 Android 预览，现有 `app/` 冻结，不做 JNI/Compose 方案。
  - **测试/缩略图**：直接用同一渲染器在桌面测试环境输出 PNG。
- **为什么不用「每端按 Scene IR 原生重画」**：三套绘制实现仍会在圆角、渐变色带、阴影、文字度量、抗锯齿上漂移；共享渲染器从根上消除这类不一致。代价是 CPU 光栅化与文本质量的工程投入，通过层缓存、脏矩形、字形缓存、按设备 scale 渲染与可选 GPU fast path 控制。
- **可选 fast path**：若未来 120Hz 交互动画在低端设备性能不足，可为 GPUI/Web 实现基于同一 Scene IR 的 GPU 绘制后端，但必须通过与共享渲染器的像素门禁，不是默认主路径。
- **备选方案的取舍**：`skia-safe`（能力强但二进制重、WASM/跨平台构建复杂）、`vello/wgpu`（GPU 依赖、调试成本高）暂不作为首选；`tiny-skia + cosmic-text` 纯 Rust、依赖轻、wasm 友好，足够覆盖键盘控件。

### 3.3 模板库、直接导入与布局包（xime-layouts）

1. **模板模型**
   - `Template { id, title/描述、风格标签、主色、覆盖键盘范围、来源（内置快照/远端/本地导入）、预览图、配置 yaml、资源目录、兼容版本范围（来自 metadata.app_version 与能力推导）、所需特性列表 }`。
   - 模板详情/选择器展示兼容的 Xime 版本（如「需 Xime ≥ 3.5.0」），可根据当前选中的目标版本过滤/标记兼容性；不兼容时提示「切换目标版本」或「按当前版本降级预览」。
   - 内置快照：随应用打包 `Xime-layouts` 当前版本（记录 commit + GPL-3.0 许可与版权声明），离线可用；`images/` 预览图只进资源索引不进行布局包。
   - 远端源：兼容现有 `index.ximei.me/layouts/index.yaml`，并支持 `Xime-layouts` GitHub Release 的 `.yaml` / `.xly` 附件（两种触发产物命名规则一致）。
2. **直接导入 `.yaml` / `.xly` 编辑（与选模板同一套文档模型）**
   - 用户可直接打开/拖入任意 `.yaml` / `.xly`，不必先经过模板库：解析为 `WorkingDocument` + 资源包，进入与模板派生完全相同的编辑/预览/导出流程。
   - `.yaml`：按 `xime.custom.yaml` 覆盖层处理，与内置最新基座合并；若用户导入的是完整配置，同样按覆盖语义解析。
   - `.xly`：安全解包为工程目录（`xime.custom.yaml` + 白名单资源目录），资源随工程保存，可在预览中直接生效，导出时重新打包。
   - 原始 YAML 编辑与表单/手势编辑共用同一文档状态；导出时会做规范化（不保留注释，已确认）。
3. **资源导入与管理（后续开放）**
   - 工程内提供「资源」管理：用户可导入/替换/删除 `themes/`（背景图）、`fonts/`、`sounds/` 等资源文件；导入后立即参与预览解析（图片背景、自定义字体、音效）。
   - 支持导入资源包目录/压缩包（同样走白名单与边界校验），并允许把当前工程另存为可分享的 `.xly` 布局包或模板。
   - 资源引用统一做存在性、路径范围、类型与体积校验；缺失资源在预览和校验面板给出明确提示。
4. **导入 / 导出格式**
   - `.yaml`：单文件 `xime.custom.yaml`；可另存为布局模板。
   - `.xly`：zip 根级 `xime.custom.yaml` + 白名单资源目录 `sounds/ themes/ fonts/`；导出规则与 `Xime-layouts` 一致（不包含预览图）。含自定义资源的工程必须导出 `.xly`。
   - 安全：拒绝绝对路径、`..`、符号链接、超限大小、压缩炸弹；只允许白名单扩展名/目录；资源引用做边界校验。
   - 校验：复用 config-core 校验 + 资源引用校验 + Xime 版本兼容提示。
5. **用户工作流**
   - 选模板 / 直接导入 `.yaml` `.xly` → 派生「我的布局」工程（配置 + 资源副本）→ 编辑 → 预览 → 导出 `.yaml`/`.xly` → 后续推送到设备。
   - 工程可本地保存最近列表；支持「重置为模板」「另存为新模板」「管理资源」。
6. **许可证与归属**
   - 模板库 GPL-3.0，与项目 GPL-3.0-or-later 兼容；导出/打包保留来源与许可说明；第三方音效资源单独核对许可后再随安装包分发，用户自行导入的资源由用户自行负责许可。

### 3.4 桌面应用（apps/desktop，GPUI Kit 1.1.0）

**信息架构（沿用现有编辑器四分区，降低迁移成本）**

- 左侧：模板库 / 最近工程 / 当前工程结构。
- 中间：预览舞台
  - 设备切换（手机竖/横、平板）、明暗/跟随系统、主题方案切换、键盘页面切换（中文 26 / 英文 26 / 九键 / 数字 / 常用符号 / 平板变体 / 笔画等）。
  - 缩放/平移、预览/编辑模式切换（编辑态单击选中键并定位配置；模拟态单击触发按键反馈）。
  - 手势模拟：按压高亮/缩放、长按气泡与列表选择、双击、四向滑动与提示、Shift/中英/面板切换、删除预览命令。
  - 预览输出区：模拟上屏文本缓冲/候选栏示例与清空（不接真实 IME），让手势与功能键效果可见。
  - 交互 overlay 脏区/精灵增量渲染与 60fps 动画合成。
  - 可选：参考真机画质对比开关（开发模式）。
- 右侧：编辑器分区
  - 常规（metadata / 显示模式 / 主题引用 / 索引端点）
  - 主题配色（`color_schemes` 增删复制、13+ 组颜色、solid/gradient/image 背景、亮暗双套）
  - 键盘外观（colors、key 圆角/间距/各键盘覆盖、shadow、glass、fonts、背景）
  - 布局与手势（行布局、按键 tap/上滑/下滑/左右滑/长按/双击编辑、功能键宽度/外观）
  - 原始 YAML（带校验诊断）+ 校验面板
  - 导出：`.yaml` / `.xly`
- 顶部/菜单：新建模板、打开、保存、另存、最近文件、导入包、导出、**目标 Xime 版本选择器（跟随最新 / 固定版本）**、特性矩阵查看器、设置（语言、字体、模板源）。
- 版本相关界面：
  - 顶栏/工程栏显示当前目标版本及「最新」标记，悬停/展开可看该版本新增/变化的特性摘要。
  - 编辑器字段对当前版本不支持的项显示徽标（如「需 Xime ≥ 3.5.0」），不禁用编辑但明确标示，可一键查看替代/降级行为。
  - 校验面板增加「版本兼容」分组；导出对话框展示目标版本兼容报告（将被忽略的字段、资源/包格式要求、`metadata.app_version` 更新建议）。
  - 帮助/项目面板提供可搜索的「版本 × 特性矩阵」，支持选择两个版本对比差异。

**实现要点**

- UI 壳、表单、编辑器、Dock/面板用 `gpui-kit` 组件；**键盘预览本身也是一个可复用 GPUI 组件 `KeyboardPreview`**（`crates/xime-keyboard-gpui`），页面只需传入配置/预览上下文/回调并订阅事件；组件内部封装共享渲染器纹理、命中测试、交互状态机、长按计时/动画、缓存与脏区更新，不在 GPUI 内重复实现键帽绘制逻辑（详见 §3.9）。
- **面向 Web 同构的约束（为统一 GPUI 预留）**：视图代码不直接依赖桌面专属 API，文件对话框/存储/剪贴板/通知/下载/字体加载统一走 `PlatformServices` 能力接口；桌面与 Web 使用同一套 GPUI 视图，Web 只提供 WASM 入口、加载器与浏览器能力实现（若 spike 通过）。
- 预览响应式：窗口缩放只改变布局约束，几何由 core 推导。
- 编辑器修改 → 更新文档 → 重新 resolve + layout；注意增量缓存（同一配置只重算受影响 section）。
- 平台能力：文件对话框、最近文件、拖放导入 `.yaml/.xly`、剪贴板、通知、应用标识；打包见 §6。
- 设置与国际化：至少中文，预留英文；沿用现有文案体系。
- 性能目标：预览交互 60fps，场景重建在按键编辑时低于一帧预算（稳态无大分配，必要时缓存键帽纹理/文本布局）。

### 3.5 多端预览策略（保持表现一致）

| 端 | 方案 | 时机 |
| --- | --- | --- |
| 桌面三端 | GPUI 宿主显示 `xime-keyboard-render` 的 RGBA 纹理 + 输入转发 | 首版 |
| Web（首选，待 spike 验证） | **与桌面共用 GPUI 视图**：同一 Rust 视图/组件源码编译 WASM（`gpui-kit::web`/`gpui_web`），共享 `xime-keyboard-core` + `xime-keyboard-render` 位图；Web 只提供入口、加载器、字体/资源与 `PlatformServices` 浏览器实现 | 阶段 0.5 spike 通过后采用 |
| Web（fallback） | 保留现有 React 编辑器壳；core + render 编成 WASM，React Canvas 显示位图，编辑 UI 用 React 实现 | spike 未通过时采用 |
| Android（条件项，待 spike） | **仅当 GPUI 可直接嵌入 Android 宿主**：三端共用 GPUI 视图 + 共享渲染器位图；否则现有 Android 版冻结，不做 JNI/Compose 预览 | 阶段 0.5 spike 后决定 |
| 黄金参考 | `xime-keyboard-render` 输出 PNG，与真机截图比对；各端仅验证显示管线（纹理贴图/缩放）| 贯穿全流程 |

#### Android 使用 GPUI 的可行性门（阶段 0.5 spike，与 Web 并行）

按 GPUI Kit v1.1.0 文档，移动端为实验性、平台依赖：核心 UI 库只验证过有限场景（聊天区），Android 宿主示例路径不同且未覆盖完整应用，`gpui-mobile`/`gpui-pre` 还存在版本对齐问题。因此先验证再决定，不预设结论：

- **宿主接入**：在 Android Activity/View 中嵌入 GPUI root view（基于 `gpui-mobile`/`gpui-pre-mobile` 兼容 fork），确认与 `gpui-kit 1.1.0` 所需 `gpui-pre` 版本可共存或有明确升级路径；Activity 生命周期/前后台/配置变化/进程恢复。
- **完整编辑器原型**：三栏/窄屏自适应壳、模板选择、表单与配色编辑、YAML 文本编辑（软键盘弹出/收起、中文 IME 组合输入、选区/复制粘贴/撤销）、弹窗/菜单/滚动、键盘位图预览。
- **字体与渲染**：CJK 与界面字体随包加载；共享渲染器输出纹理在 Android 表面正确显示、DPI/缩放、60fps、内存与 APK 体积可接受。
- **平台能力**：SAF 文件打开/保存、分享/导出、拖放/剪贴板、本地工程存储、通知等通过 `PlatformServices` 实现。
- **兼容与稳定**：目标 Android 版本范围真机/模拟器测试、触摸手势与长按、无障碍底线、崩溃/ANR 风险。
- **决策**：全部门槛通过 → Android 与桌面/Web 共用 GPUI 视图与共享核心（无需 Java/Compose 界面重复实现）；任何关键门槛失败 → Android 冻结，不投入 JNI/Compose 预览改造。

#### Web 统一 GPUI 的可行性门（阶段 0.5 spike）

GPUI Kit 官方对 WebAssembly 的定位仍是「仅用于演示」：单 canvas/单顶层窗口、字体库为空、CJK 需自带字体/回退，浏览器兼容/输入法/无障碍/启动成本/分发路径都未验证为成熟应用路径。因此**把统一 GPUI 作为目标，但先做限时 spike，用证据决定**：

- 代表页面原型：三栏布局、模板选择、表单/配色编辑、YAML 文本编辑、键盘预览位图、弹窗/菜单。
- 浏览器矩阵：Chrome / Edge / Safari / Firefox 最近两个大版本各跑一轮。
- 输入：中文/英文输入法在表单与 YAML 编辑器里正常输入、组合输入、复制粘贴、撤销重做。
- 字体：WASM 内加载捆绑字体（界面 + CJK 子集/按需加载），无方框/错位；首次加载与回退策略。
- 平台能力：打开/保存/下载 `.yaml`/`.xly`、拖放导入、剪贴板、本地工程存储、URL 路由/刷新恢复。
- 显示管线：键盘纹理在 Canvas 中按 devicePixelRatio 缩放正确、60fps、无输入延迟。
- 指标门槛：首屏加载时间、WASM/JS 传输体积（gzip 后）、内存占用、关键交互帧耗时；在合理阈值内且无阻断问题。
- 无障碍与可访问性底线：关键控件至少可通过键盘操作，YAML 编辑器可输入；无法满足则记录并作为 fallback 依据。
- 结论：通过 → 桌面 + Web 维护一套 GPUI 视图；未通过 → 桌面 GPUI + Web React 壳 + 共享 core/render WASM（键盘视觉仍然完全一致，仅编辑壳两份实现）。

- 多端一致性的定义：
  1. 同一 `ResolvedConfig + PreviewContext` 的 `KeyboardScene` JSON **完全相同**（哈希校验）。
  2. 布局矩形/文本锚点/配色值 **精确相等**。
  3. 键盘像素由同一共享渲染器生成，各端显示结果几何与内容一致；仅允许各平台纹理合成/缩放带来的显示差异（通过截图门禁验证）。

### 3.6 设备推送（后续能力，现在记录与预留）

**需求**：电脑端把当前编辑的布局以 `.yaml` 单文件或 `.xly` 布局包推送到手机 Xime。

**现状可复用能力（来自 Xime 源码调研）**

1. **局域网网页导入（最简单、与当前 Xime 兼容）**
   - Xime `WirelessImportHelper` 在手机起 HTTP 服务，端口 5000–5099，页面/二维码给出 `http://<ip>:<port>`。
   - 已知端点：`GET /`、`/config`（`any` 或 `lexicon` 模式）、`/tree`、`/read?path=`、`/download?path=`；`POST /delete`、`/write`（路径白名单受 `WirelessTextFilePolicy` 约束）、`/upload`（multipart，校验后交给 `ImportManager` 导入并自动刷新）。
   - 桌面端可作为客户端：发现/手动输入地址或扫二维码 → 预检 `/config` 模式与 `/tree` → 上传文件 → 展示导入结果。**不需要改 Xime**即可推送（仍然是用户手动打开的临时服务）。
2. **设备互联 P2P（方向更完整，需协议扩展）**
   - Xime 已有 `libximep2p`（`third_party/libximep2p`，Rust，SPAKE2 + X25519 + Ed25519 + ChaCha20 加密，配对码 60 秒有效），目前用于剪贴板同步与消息主题。
   - 若要「常驻在线、直接推送布局并回执」，需在 Xime 与桌面端共同扩展消息类型/文件传输能力；桌面端可复用同一协议 crate（注意 GPL 与版本基线）。
3. **USB / adb（开发兜底）**：`adb push` 到 `rime/` 或触发导入，可不作为正式功能。

**预留设计**

- `crates/xime-device-link` 定义统一抽象：`discover()` / `pair()` / `push(LayoutPayload)` / `status()`；`LayoutPayload` 明确区分 `YamlFile` 与 `XlyPackage`（含资源清单）以及目标导入语义（覆盖 `xime.custom.yaml` / 导入布局包）。
- 首版桌面只在 UI 留「推送到设备」入口（可先实现：打开网页导入地址说明 / 粘贴 URL 上传 / 导出文件）；协议细节放 `docs/device-push.md`。
- 推送前后校验：本地校验通过、目标 Xime 版本兼容检查（含设备端版本探测，能获取则比对；否则按用户选择的目标版本检查）、设备端导入结果回执（成功/失败原因）、覆盖前确认/备份策略。
- 安全：局域网明文仅限用户主动开启的服务；P2P 走现有配对与加密；不引入云服务。

### 3.7 Xime 版本与特性能力管理（xime-versions）

> 需求：支持版本管理，用户可以选择目标 Xime 版本，并清楚看到「哪些版本有哪些特性」，编辑/预览/导出/模板/推送都按选定版本工作；默认仍跟随最新版。

#### 3.7.1 数据模型

- **版本条目 `XimeVersion`**：版本号/tag、对应 Xime commit、发布日期、配置版本（`config_version`）、基座快照引用与哈希、变更摘要、是否为最新/已停止维护标记。
- **特性条目 `Feature`**：稳定 id、展示名与分类（主题/背景/按键外观/布局/手势/动作/面板/T9/笔画/手写/平板/玻璃/字体/音效/包格式等）、说明、**引入版本**、**变更/废弃版本记录**、关联配置路径模式（JSON Pointer 前缀/通配，如 `keyboard.key.*`、`keyboard.background.*`、`keyboard.actions.*`、`keyboard.qwerty.keys.*.corner_radius`）、影响的键盘 section、**平台适用范围（android / pc 标记，如 PC-only 的 style 字段）**、导出/包格式要求、预览实现状态（已复刻/近似/未支持）与源码定位。
- **Schema 代际**：记录 v3.0+ 新版键盘 schema 的破坏性变更（`'`→`comma`、7 手势槽、`long_press` 统一结构、`display`/`bubble` 分离、功能键全面可配等），版本门控/迁移提示需要区分旧 schema 与新 schema；初始版本锚点见 `docs/config-coverage.md` §0.14（阶段 0 用 git tag 核验）。
- **版本规则/兼容约束**：例如「按键级外观覆盖需 ≥ 某版本」「平板 `*_tablet` 段」「玻璃效果配置」「渐变/图片背景」「`button_layout: compact`」「`metadata.app_version` 最低要求」等；每条规则引用 Feature 与对应 Xime 源码/提交依据。
- **能力集 `CapabilitySet`**：由 `TargetVersion` 在版本目录上计算得到：支持的特性集合、支持的配置路径集合、忽略/降级的字段列表、可用的预览行为（如某些效果在旧版本按不透明/默认布局渲染）。
- **单一数据源**：版本目录与特性规则由 `crates/xime-versions` 内的受版本控制数据文件承载（例如 `catalog/versions.toml` + `catalog/features.toml` + `bases/` 快照）；脚本从 Xime git 标签/提交历史、`xime.yaml` 差异、Kotlin 源码变更中生成候选差异，人工审校后写入目录；CI 校验「每个快照中的配置字段至少映射到一个 Feature 或显式标记 always」，避免缺口。

> 版本号与特性的精确对应关系在阶段 0 通过 Xime git 历史/源码逐项核对后落表，不在本规划中臆造；`Xime-layouts` 模板的 `metadata.app_version`（如 gboard 的 `>=3.5.0`）是首批锚点。

#### 3.7.2 版本解析与选择

- **两种选择模式**：
  - `跟随最新`（默认）：始终解析到内置/更新后的最新版本；应用启动或更新时检查上游版本目录，有新版本则提示「新 Xime 版本可用」。
  - `固定版本`：用户明确选择某个版本（如 3.5.0、3.3.0）用于编辑、预览、兼容性检查和导出；工程保存所选目标版本。
- **未知/中间版本回退**：所选版本没有精确基座快照时，取不高于该版本的最近快照基座 + 以版本规则计算能力，并显示「基于最近快照近似」提示；同时支持在目录维护常用发布版本快照。
- **更新通道**：版本目录 + 基座随应用包发布，保证离线可用；预留「版本数据包」远程更新（目录 + 新基座快照，签名/哈希校验，下载后追加到本地目录），用于在不发桌面应用版本时快速跟进最新 Xime。

#### 3.7.3 各环节如何使用目标版本

| 环节 | 行为 |
| --- | --- |
| 模板选择 | 显示模板要求的 `app_version`/所需特性；按当前目标版本标出「兼容 / 需更高版本」；可一键切换目标版本或按当前版本降级预览 |
| 解析/合并 | 使用目标版本对应的基座快照；按 `CapabilitySet` 判断字段是否被该版本理解；未知/不支持字段保留原文，不丢失 |
| 编辑器 | 表单与 YAML 编辑始终允许；对当前版本不支持的字段显示版本徽标与说明（需 Xime ≥ x），可选择「仅显示当前版本支持的项」过滤 |
| 预览渲染 | 预览旧版本行为：不支持的特性按该版本真实表现渲染（忽略字段/使用旧默认），不把新特性错误显示；顶部显示「当前预览：Xime x.y.z」及降级提示 |
| 校验 | 除结构/取值校验外增加「版本兼容」级别：错误（必填/结构）、警告（当前目标版本不支持、模板要求更高版本）、提示（可升级） |
| 导出 | 生成兼容报告：列出将被目标版本忽略的字段/资源、是否需 `.xly`、建议的 `metadata.app_version`；默认保留字段并警告，提供「按目标版本清理不支持字段」一键操作；导出文件记录目标版本元信息（不破坏 Xime 可读性） |
| 模板/资源包 | 模板和 `.xly` 声明兼容范围；导入时按所选目标版本给出兼容提示；资源（字体/背景图/音效）也标注所需特性 |
| 设备推送（后续） | 推送前校验目标版本兼容；若可获取手机 Xime 版本则比对并阻止/提示 |

#### 3.7.4 特性矩阵 UI

- **版本时间线**：列出所有受支持版本，选择某版本显示该版本新增 / 变更 / 废弃的特性，按类别分组。
- **矩阵视图**：行 = 特性（可按分类/搜索过滤），列 = 版本；单元格标注支持状态与引入点；支持勾选两个版本对比差异。
- **字段级联动**：从矩阵/字段徽标可跳转到对应编辑器字段与预览高亮（如展示「按键级圆角」在该版本的效果）。
- **收藏/关注**：可查看「当前模板所需特性」与本机目标版本差异（低成本，可选）。

#### 3.7.5 验收标准

- 选择任意受支持版本（含最新）时，基座合并、能力门控、预览行为与导出兼容报告一致，且同一输入结果确定。
- 15 个内置模板在各目标版本下能给出正确的兼容/不支持提示；支持固定旧版本预览同一模板的降级差异。
- 版本目录覆盖所有基座字段，CI 可检测新增字段未映射/未跟进；更新 Xime 最新基座后全量回归通过。
- 特性矩阵数据可被桌面端、Web（WASM 或共享数据）、CLI 一致使用。

### 3.8 实时预览方案

目标：编辑后快速看到结果（表单/色值/布局修改 ≤ 1 帧到几十毫秒的体感），交互模拟（按压、气泡、滑动）保持 60fps；计算与光栅化不阻塞 UI 线程。

#### 3.8.0 预览不是静态图片：位图视觉 + 交互状态机

共享渲染器输出 RGBA 位图只是**每一帧/每一层的视觉结果**，预览本身是交互式的：

```
平台输入（鼠标/触摸/指针）→ 坐标转 dp → core 命中测试（KeyHitMap：键 + 手势分区 + 气泡项）
  → core 交互状态机（按下/长按计时/双击/四向滑动/选择气泡项）
  → 输出「交互帧」：key 状态（pressed/active/shift/caps）+ overlay（按压高亮、气泡、长按列表、滑动提示）
     + 预览输出（将上屏的文本/候选示例、面板切换命令）+ 动画参数（缩放/透明度时间曲线）
  → 渲染器按「基线场景 + 交互帧」只重绘受影响节点/overlay（脏区）→ 纹理补丁
  → 平台只做贴图/overlay 变换合成/输入转发
```

- **交互必须覆盖的基础能力**（预览态）：
  - 点按：按压态（缩放/高亮）、松开恢复；编辑态点击 = 选中按键并定位配置，模拟态点击 = 触发按键反馈。
  - 长按：长按计时、气泡/长按列表展示；拖动在气泡列表项间选择；松开执行预览动作。
  - 双击：`double_tap`（如 Shift 锁定大写）预览。
  - 四向滑动：上/下/左/右滑动阈值判定、手势提示（`display: key/bubble/both`）、滑动中实时高亮/提示切换、松开执行或取消。
  - 面板与状态切换：`mode_change`（记忆目标）→ 数字/常用符号面板切换及返回、Shift 单击/双击、中英切换（`toggle_ascii`）、删除长按重复/上滑清空等预览命令。
  - 预览输出区：显示模拟上屏文本/候选栏示例（简单文本缓冲 + 清空），让用户能感知手势与功能键的实际效果；不接真实 IME。
  - 候选栏/气泡/菜单项：至少支持点击/选择与高亮反馈；复杂输入法逻辑不实现。
- **不是视频/整图刷新**：基线视觉（背景+键帽+文案）缓存；交互只更新 overlay 层与受影响按键（如按压缩放/高亮）；长按气泡、滑动提示、面板切换都走同一套状态机与共享渲染器，因此桌面/Web（以及 Android 若纳入）观感一致。
- **无障碍与可测试性**：位图不代替语义信息；`KeyboardScene` 的 key 命中矩形/标签/手势分区/状态同时提供语义树，供自动化测试（driver/Playwright）与平台无障碍层使用。
- **交互模拟状态与文档解耦**：交互状态独立保存，编辑配置不重置当前设备/明暗/面板/输入缓冲；交互也不会写入 YAML。

**例：按下 / 长按气泡怎么动态显示出来**

静态基线纹理里**不包含气泡**；气泡属于 overlay 层，由交互状态实时生成：

1. 指针按下 `q` → core 进入 `Pressed(q)`，同时启动长按计时；输出交互帧：`q` 按压高亮/缩放参数 + 计时状态。
2. 长按时间到（或 swipe_down 触发）→ 状态机读取该键的 `long_press.values` / `swipe_down` 配置，计算气泡内容、每项高度与锚点（通常键上方，超出键盘/屏幕边界时自动夹取/换向），输出 overlay 场景：圆角气泡背板 + 阴影 + 列表项 + 选中项高亮（`display: key/bubble/both`、`bubble: false` 等规则由 core 处理）。
3. 共享渲染器只光栅化变化部分：基线纹理直接复用；overlay 透明精灵（气泡 + 按压高亮/缩放）按需重绘并通过脏区合成，或用平台 GPU 变换/透明度播放 core 给的曲线（出现延迟由长按阈值决定，无整屏重绘）。
4. 手指在气泡列表项间移动 → core 根据命中图切换选中项（悬浮变暗/高亮、气泡可能跟随偏移），只重绘 overlay 的选中态区域。
5. 松开 → 状态机确定最终项，发 `commit_text`/`action_previewed`，气泡关闭并清空 overlay 帧；上屏结果进入预览输出区。取消/滑出→恢复基线帧。
6. 如果交互改变布局（如切到 ?123/数字面板）→ 触发 keys 层重排重绘，但背景层和缓存字形仍复用。

因此「位图」只是每次合成后的最终帧；气泡、长按列表、按压高亮、滑动提示都是**按交互状态实时生成并合成**的，与 Xime 的交互表现一致。**只有模板卡片缩略图/导出预览图**才使用 `Static` 模式的单张纯图。

#### 3.8.1 更新管线（带版本号与单飞）

```
编辑事件（表单/取色/手势/原始 YAML/资源）
  → 文档变更集（JSON Pointer 路径列表）
  → [后台任务] merge + resolve + validate（仅受影响部分优先）
  → [后台任务] keyboard-core 布局 → KeyboardScene（分层 + 稳定 ID + 内容哈希）
  → [后台任务] keyboard-render 光栅化（按层/节点哈希增量）→ RGBA 纹理
  → [UI 线程] 只贴最新纹理 + 应用 overlay 动画
```

- 每次变更带单调递增 `revision`；后台只保留最新任务，过期结果丢弃（single-flight / cancellation），避免输入取色器拖动时堆积。
- 解析失败（YAML 语法错误/非法颜色）时保留上一次有效预览并显示诊断，不闪白/不打断编辑。
- 原始 YAML 输入做防抖（如 120–250ms，可配置）；表单/拖拽用帧合并（coalesce），以最新值渲染。
- 资源（图片/字体/音效）异步加载、解码缓存；字体加载完成后触发现有场景重光栅化；图片解码期间用占位/旧图。

#### 3.8.2 增量与缓存（核心手段）

- **Scene 分层**：`background`（键盘底板/背景图/渐变）→ `keys`（键帽+文案+手势提示+阴影）→ `overlays`（按压高亮/缩放、气泡、长按列表、滑动提示）→ `candidateBar`。每层/每个键节点带稳定 ID 与内容哈希。
- **按哈希复用**：渲染器缓存 keyed by `(node hash, width/height, scale, font set)`；只重绘变化层/键，未变层直接合成缓存纹理。
- **依赖失效表**：把配置路径映射到失效范围：
  - 某个 `keys.<id>` 文案/手势 → 仅该键节点 + overlay；不重排整键盘。
  - 主题颜色/按键样式 → 配色层与受影响键，不重算几何。
  - `layout.rows` / spacing / 设备尺寸 / 字体 → 几何重排 + 全键重绘。
  - 背景图/渐变 → 仅背景层重绘。
  - 交互状态（按下、气泡）→ 仅 overlay 层；静态底层完全复用。
- **字形与文本缓存**：`cosmic-text` shaping 结果与 `swash` 字形位图缓存（字形 atlas）；同一文案/字号/宽度不重复整形。
- **动画不重光栅化整帧**：核心给出按压缩放/气泡透明度等时间曲线参数；overlay 精灵由共享渲染器按状态预生成或按需生成，平台（GPUI/Canvas）只做 GPU 变换/透明度合成，保证动画 60fps 且各端一致。
- **缩放/拖动窗口**：拖动期间可降低预览栅格化倍率或延迟到停止后重绘，结束后按当前 `scale` 输出全分辨率纹理并缓存；DPI 变化同理。

#### 3.8.3 线程与平台执行

- **桌面（GPUI）**：解析/resolve/布局/光栅化放在后台执行器（GPUI `background_spawn` 或独立线程 + channel）；UI 线程只接收最新 `RenderTexture` 与交互帧补丁并通知重绘；磁盘/网络 I/O 同样后台化；同一时间最多一个渲染任务在跑。指针/触摸事件在 UI 线程采样后送入 core 状态机，长按计时/动画时钟可由 UI 帧循环驱动同时保证低延迟。
- **Web（若统一 GPUI WASM）**：注意 WASM 单线程/浏览器主线程约束，重活尽量放 Web Worker（OffscreenCanvas 或转回位图）；主线程只渲染视图与接收输入。
- **Web（React fallback）**：WASM core+render 运行在 Web Worker，主线程 React/Canvas 只显示 `ImageBitmap`/位图；`SharedArrayBuffer` 可选，不可用时用 transferable 拷贝。
- **交互模拟状态与文档解耦**：预览交互状态机独立保存，编辑配置不重置当前设备/明暗/面板；反之交互也不写入文档。

#### 3.8.4 性能目标与验收

- 单键文案/手势/颜色编辑：预览更新 ≤ 50ms（开发机，不含输入防抖；目标 16–33ms）。
- 主题方案切换/明暗切换：整场景重绘 ≤ 100ms（含纹理上传，1080×700 量级）。
- 布局行修改/设备切换：≤ 200ms。
- 交互模拟（长按、滑动、按压动画）稳态 60fps（目标支持 120Hz 设备预算）。
- 键盘预览纹理在切换面板/按键编辑时无整屏闪烁，连续拖动取色器不阻塞、不排队卡顿。
- 内存：纹理/字形缓存有上限与 LRU 淘汰，避免长时间编辑泄漏。

### 3.9 GPUI 预览组件（xime-keyboard-gpui）

结论：**预览应当封装成一个独立的 GPUI 组件 `KeyboardPreview`**，与 `gpui-kit` 其他组件同级使用；它不是应用页面里的临时自定义 Element，也不是把逻辑塞进 GPUI。分层仍是：

- `xime-keyboard-core`：布局、配色、交互状态机、Scene IR —— **零 GPUI 依赖**，可在测试/CLI/React fallback 复用。
- `xime-keyboard-render`：共享光栅器 → RGBA 位图/PNG —— **零 GPUI 依赖**。
- `xime-keyboard-gpui`：薄适配组件，持有 GPUI 生命周期与状态，向上暴露组件式 props/events，向下驱动 core + render。

组件职责与形态：

- **组件入参（props/context）**：解析后的配置/文档状态与 revision、目标 Xime 版本/能力集、设备档与尺寸、明暗/主题方案、当前键盘 section/面板、交互模式（`Interactive` / `Select` / `Static`）、选中键 id、是否显示预览输出区、缩放/适配策略（fit container / fixed width）、资源解析器（字体/背景图）。
- **组件事件（向父页面）**：
  - `key_selected(key_id, config_pointer)` —— 编辑态点选取键，驱动右侧编辑器定位；
  - `action_previewed(command)` / `commit_text(text)` / `panel_changed(section)` —— 模拟态交互结果（用于输出区/测试）；
  - `gesture_started/changed/ended(gesture, key_id, direction)` —— 可选，给外部做提示/日志。
- **内部状态与能力**：
  - 持有/复用 preview 的交互状态机实例、动画时钟、长按计时器；GPUI 帧循环驱动计时/动画。
  - 管理后台渲染任务（revision 单飞/取消）、纹理缓存、脏区/overlay 合成、LRU；避免阻塞 UI。
  - 焦点/指针捕获：按下后捕获指针直到松开（以便滑动/拖出气泡列表后正确判定）；滚轮/键盘快捷键可选（如空格模拟按下、方向键切换选中）。
  - 语义/无障碍：从 `KeyboardScene` 语义树设置组件可访问性标签（键名/图标/当前状态），并暴露给 GPUI driver 测试。
- **模式复用**：
  - `Static`：模板卡片/缩略图/文档只展示共享渲染器输出的纹理（复用缓存与渲染器，不启用交互）。
  - `Select`：编辑态点击键 → 选中高亮 + 抛出 `key_selected`。
  - `Interactive`：模拟态完整手势交互（按压/长按/双击/四向滑动/面板切换/输出区），见 §3.8.0。
  - Web（若统一 GPUI）与 Android（若 spike 通过）**直接复用同一个组件源码**，只替换 `PlatformServices` 与窗口/输入宿主；React fallback 则用 WASM 中的 core 状态机 + Canvas 位图，交互用例与 GPUI 组件共用同一套测试场景。
- **组件 API 原则**：不暴露纹理/命中细节；只暴露声明式状态 + 事件；内部自动处理尺寸/DPI 变化与重绘；支持 `update` 增量 diff（revision/配置变更只触发受影响的渲染任务）。
- **测试**：GPUI 无头/driver 在组件上模拟点击/长按/滑动/双击，断言事件、输出区与纹理帧哈希；组件与共享渲染器 PNG 基线对比；`Static` 模式在模板卡片复用测试。

### 3.10 桌面应用布局与功能设计（apps/desktop）

#### 3.10.1 整体形态：三栏工作台 + 顶栏/状态栏

```
┌──────────────────────────────────────────────────────────────────────────────┐
│ 顶栏：项目名* │ 新建/打开/保存/导入/导出 │ 目标 Xime 版本 [最新▾] │ 命令面板 │ 设置 │
├───────────────┬──────────────────────────────────────────┬───────────────────┤
│ 左栏（可折叠） │ 中栏：预览舞台（Preview Stage）            │ 右栏：检查器       │
│               │                                          │ （可拖宽/可折叠）   │
│ [模板库]       │ 工具条：设备▾ 方向▾ 明暗▾ 方案▾ 键盘页▾   │ [常规][配色]       │
│ [我的工程]     │       缩放▾ 编辑态/模拟态 输出区开关       │ [外观][布局手势]   │
│ [资源]         │ ┌──────────────────────────────────────┐ │ [版本校验][YAML]   │
│               │ │ 设备画框（或键盘裁切模式）             │ │                   │
│ 模板卡片列表   │ │   KeyboardPreview GPUI 组件（交互）    │ │ 表单 / 手势编辑器   │
│ 工程列表       │ │   · 按压/气泡/滑动/面板切换            │ │ 颜色方案 / 布局     │
│ 资源列表       │ └──────────────────────────────────────┘ │ YAML 编辑器/诊断    │
│               │ 输出区：模拟上屏文本 … [清空] 候选示例     │                   │
│               │ 状态行：目标版本/降级提示/错误提示          │                   │
├───────────────┴──────────────────────────────────────────┴───────────────────┤
│ 状态栏：保存状态 · 校验问题 n · 目标 Xime 版本 · 当前预览设备 · 渲染耗时(dev)  │
└──────────────────────────────────────────────────────────────────────────────┘
```

- 顶部栏（含系统原生菜单栏）：项目名/未保存标记；新建（模板/空白/导入）、打开、保存、另存为；导入 `.yaml`/`.xly`/资源包；导出 `.yaml`/`.xly`；**目标 Xime 版本选择器**（跟随最新 / 固定版本 + 版本摘要悬浮）；撤销/重做；命令面板；设置。macOS 提供系统菜单，Windows/Linux 同功能快捷键。
- 左栏（三页签，可折叠、可拖宽、记忆宽度）：
  - **模板库**：内置 15 个 `Xime-layouts` 模板 + 远端更新 + 本地导入；搜索、风格标签、兼容当前目标版本过滤；卡片含缩略图、主色、覆盖键盘范围、所需特性/版本徽标；点击看详情/直接用/在预览中试看。
  - **我的工程**：最近/已保存工程，来源（模板/导入/新建）、目标版本、修改时间；右键重命名/复制/删除/在文件管理器中显示；自动保存与崩溃恢复入口。
  - **资源**：当前工程的 `themes/`、`fonts/`、`sounds/` 等资源列表；导入/替换/删除/在文件夹中显示/缺失提示；后续支持资源包导入与另存模板。
- 中栏预览舞台：
  - 工具条：设备（手机竖屏 / 手机横屏 / 平板）、明暗（浅/深/跟随系统）、主题方案下拉（可逐个试看，不改文档）、键盘页面（中文 26 / 英文 26 / 九键 / 数字 / 常用符号 / 平板变体 / 笔画等）、缩放（适应/100%/自定义）、**编辑态 / 模拟态**切换、输出区开关、预览背景（玻璃效果时选择模拟 backdrop 壁纸/纯色）。
  - 画布：设备画框或键盘裁切模式；承载 `KeyboardPreview` 组件（Interactive/Select/Static 三模式）；支持 pan/zoom；缩放/DPI 变化防抖重绘。
  - 输出区：模拟上屏文本缓冲、清空、示例候选条，让手势/功能键效果可见。
  - 错误/降级横幅：YAML 解析错误保留上次有效预览；目标版本不支持的字段/模板要求更高版本时提示。
  - 状态行：当前目标版本、当前设备/面板、渲染状态（后台计算/就绪）。
- 右栏检查器（页签，可折叠、可拖宽）：
  - **常规**：metadata（app_name/app_version/config_version/generator 等）、显示模式 `dark_mode`、`style.color_scheme`、`xime_index.base_urls`。
  - **主题配色**：`color_schemes` 列表（色卡、增删复制、重命名）；选中方案编辑 13+ 颜色字段，亮/暗成对展示、颜色选择器 + 文本值；背景类型 solid/gradient（多停靠点、角度、暗色）/image（路径、fit、遮罩）；快捷方案预览切换。
  - **键盘外观**：`color_schemes` 背景；`keyboard.colors` 全局后备；`keyboard.background`（alpha/alpha_dark/blur_radius/corner_radius）；`keyboard.key`（corner_radius、spacing_x/y、各键盘覆盖、`*_tablet`、alpha/rim）；`keyboard.shadow`；`keyboard.glass`；`keyboard.fonts`；按键级外观覆盖（`keys.<id>.corner_radius/background/background_dark/text_color/text_color_dark`）。
  - **布局与手势**：键盘段选择器（qwerty / qwerty_en / qwerty_tablet / ... / t9 / stroke / number / common_symbols 等）；行布局可视化编辑（行列表、键 chips、增删/排序、`columns`、`row_align`、行级 `align`/`width`、合并键组）；按键检查器（width、tap / swipe_up / swipe_down / swipe_left / swipe_right / long_press / double_tap、动作类型/值/标签/display/bubble、图标/文本）；功能键行为配置；九键快捷符号等。
  - **版本校验**：错误/警告/提示分组；版本兼容分组（目标版本不支持字段、模板要求更高版本）；点击定位字段/YAML/预览高亮。
  - **原始 YAML**：语法高亮与诊断、格式化、与表单双向同步（导出规范化不保留注释）；错误不覆盖上次有效预览。
- 底部状态栏：保存状态、校验问题数（点击打开校验页签）、目标版本、当前预览设备/面板、开发模式下的解析/布局/光栅化耗时。
- 弹窗/次级窗口：
  - 模板详情（大图、说明、覆盖键盘、兼容版本、所需特性、使用/试看）。
  - 导入对话框（`.yaml`/`.xly`/资源包）与结果/安全校验报告。
  - 导出对话框（格式选择 `.yaml`/`.xly`、目标版本兼容报告、需清理字段、包含资源清单、`metadata.app_version` 建议、保存位置）。
  - 版本特性矩阵查看器/对比（也可作为独立窗口）；版本详情悬浮卡。
  - 设置：外观（跟随系统/浅/深）、语言、默认字体/预览字体、模板源/更新、默认设备、快捷键说明、关于/诊断日志。
  - 后续：推送到设备对话框（地址/扫码/上传结果）。
  - 可选：独立预览窗口（把 `KeyboardPreview` 放到第二窗口，方便双屏预览；GPUI 多窗口支持）。
- 平台行为与快捷键：
  - macOS 原生菜单与标准快捷键；Windows/Linux 等效；`Cmd/Ctrl` 统一抽象。
  - 常用：新建/打开/保存/另存为、撤销/重做、导入/导出、命令面板、切换编辑/模拟态、切换设备、切换明暗、切换面板页签、折叠左右栏、重新加载/恢复上次工程。
  - 文件关联/拖放：拖入 `.yaml`/`.xly` 直接作为新工程打开（未保存提示）；支持"最近打开"。
- 工程存储模型：
  - 工程为本地目录：`xime.custom.yaml` + 可选资源目录（`themes/`、`fonts/`、`sounds/`）+ `project.json`（工程名、目标 Xime 版本、模板来源、时间等元数据，不进入导出布局包）。
  - 导出 `.yaml` 只出配置；含资源导出 `.xly`（根级 `xime.custom.yaml` + 白名单资源，不含 `project.json`/缩略图）。
  - 自动保存/崩溃恢复（未命名工程放应用数据目录，命名后跟随用户目录）。
- 首版（1.0）范围 vs 后续：
  - 首版：三栏 + 预览组件交互态、模板/工程、直接导入 yaml/xly、四分区+原始 YAML、版本选择器/版本兼容校验、资源列表与导入、导出 yaml/xly、三端打包。
  - 后续：资源包分享/另存模板/模板缩略图管理、特性矩阵独立窗口增强、独立预览窗口、设备推送、自动更新/版本数据包。

### 3.11 AI 友好的命令行工具（apps/cli）

目标：让 AI / 脚本 / CI 可以**不经过 GUI** 完成「读配置 → 查询字段与版本能力 → 修改 → 校验 → 渲染预览图 → 导出/导入」的完整闭环；CLI 与桌面端复用同一套 core/versions/layouts/render 库，不维护第二套逻辑。

#### 3.11.1 设计原则

- **机器可读优先**：所有命令支持 `--json`（统一信封 `{ schemaVersion, ok, data, error }`）；默认人类可读，`--json`/`--quiet` 决定输出；非 TTY 默认不输出颜色/进度动画；日志走 stderr。
- **稳定退出码与错误结构**：0 成功；1 校验/操作失败；2 用法错误；3 未找到；4 版本不兼容（按需细化）；错误含 `code`、`message`、`path`、`hint`，可定位到 JSON Pointer。
- **可脚本化**：支持 `-` 表示 stdin/stdout；非交互模式永不提问（破坏性操作要显式 `--yes`/`--force`）；原子写文件；`--dry-run` 输出将发生的变化而不落盘；`--json` 输出禁止混入人类提示。
- **同一文档模型**：操作与桌面编辑器一致走 WorkingDocument + ops（保留字段顺序、未知字段、YAML 1.2 `y/n` 字符串）；导出规范化不保留注释；所有修改先经过 validate。
- **可发现性（供 AI 自描述）**：`xcg help --json` / `commands --json` 输出命令树、参数、输出 schema 版本；`schema --json` 提供字段描述/默认值/版本/平台；`actions --json` 提供合法动作与命令；`version features` 提供版本特性矩阵。
- **安全边界**：路径限制在项目/指定文件内；`.xly` 解包沿用白名单/防穿越；不执行布局包或用户内容中的任何脚本/命令；网络相关命令（模板远端同步、设备推送）显式参数开启。

#### 3.11.2 命令树（规划）

```
xcg
├── project
│   ├── init [--target <v>] [--no-clobber] <dir>   # 落地形态（--template 设想归 template use）
│   ├── import <file.yaml|file.xly> --dir <path>
│   ├── info <dir> [--json]                 # 工程元数据、目标版本、校验摘要
│   ├── set-version <dir> <version|latest>  # 切换目标 Xime 版本（仅元数据）
│   └── save/format <dir>
├── yaml（定名；早期规划曾写作 doc / config）
│   ├── get <dir|file> <pointer> [--json]        # 取值（含来源：custom/base/code default）
│   ├── describe <dir|file> <pointer> [--json]   # 字段说明/默认值/版本要求/平台
│   ├── set <dir|file> <pointer> <value> [--json] [--type yaml|json] [--dry-run]
│   ├── remove <dir|file> <pointer> [--dry-run]
│   ├── apply <dir|file> --ops <file|-> [--dry-run] [--atomic]  # 批量 set/remove/add/insert/replace/rename（JSON）
│   ├── resolve <dir|file> [--target <version>] [--json]       # 输出合并后 Resolved 配置/unsupported_fields
│   ├── validate <dir|file> [--target <version>] [--json]      # 错误/警告/版本兼容/资源引用
│   ├── compat <dir|file> --target <version> [--json]          # 版本兼容报告 + 可选清理
│   ├── diff <a> <b> [--json]                                  # YAML 结构差异（路径级）
│   ├── schema [--target <version>] [--section <s>] [--json]   # 字段/枚举/默认/版本
│   └── actions [--json]                                      # 合法 action / command / 图标 token
├── template
│   ├── list [--target <version>] [--json]
│   ├── show <id> [--json]
│   ├── use <id> --dir <path> [--target <version>]
│   └── sync [--json]                                         # 远端索引/发布附件（可选、显式开启）
├── resource
│   ├── list <dir> [--json]
│   ├── add <dir> <file...> [--dry-run]
│   └── remove <dir> <name...> [--yes]
├── version
│   ├── list [--json]
│   ├── show <version> [--json]
│   ├── features [--version <v>] [--json]
│   └── matrix [--json]                                       # 版本 × 特性
├── preview / render
│   ├── render <dir|file> --out <file.png> [--device phone|landscape|tablet] [--section <s>]
│   │        [--dark|--light] [--scheme <id>] [--scale <f>] [--width <dp>]
│   │        [--interaction '<key>:<gesture|long_press|pressed>'] [--meta <file.json>]
│   ├── scene <dir|file> --out <scene.json> [--json]          # KeyboardScene（含命中图/语义）
│   └── hitmap <dir|file> --json                              # 键位矩形/手势分区
├── export / import
│   ├── export <dir|file> --format yaml --out <file>
│   ├── export <dir|file> --format xly --out <file.xly>
│   ├── import <file.yaml|file.xly> --dir <path> [--force]
│   └── bundle <dir> --out <dir | .xly>                       # 资源/模板打包
├── device (后续)
│   ├── scan --json
│   └── push <file.yaml|file.xly> --address <url> [--json]
└── tools
    ├── help [--json] / commands [--json]
    ├── schema-version
    └── completions <shell>
```

#### 3.11.3 AI 典型工作流（示例意义）

1. `xcg template list --json` 找合适模板 → `xcg template use gboard ./my-layout`（模板起步；空白起步 `xcg project init ./my-layout`。规划期曾设想 `init --template`，落地为 `template use`）。
2. `xcg yaml schema --target latest --json` / `yaml describe ./my-layout /keyboard/qwerty/keys/q/swipe_up --json` 了解字段与限制。
3. `xcg yaml apply ./my-layout --ops - --dry-run --json`（AI 通过 stdin 提交批量路径修改）→ 确认 diff 后再执行（去掉 dry-run）。
4. `xcg yaml validate --json` 检查结构/版本兼容 → 失败则按返回 `path`/`code` 修正。
5. `xcg preview render ./my-layout --out preview.png --device phone --dark --section qwerty --interaction 'q:long_press' --meta meta.json` 生成图片+命中图供 AI/人类检查；多设备多状态批量渲染。
6. `xcg export ./my-layout --format xly --out my-layout.xly` 或后续 `device push`。
- 所有命令输出结果写入临时文件/指定路径，AI 可只读必要 JSON + PNG，不依赖 GUI；同一 ops 文件可重复执行、结果确定。
- 桌面端与 CLI 共享库：CLI 不另写渲染/校验；CLI 的 ops 格式同时可作为桌面端/未来 MCP/自动化的接口基础（后续可加 `xcg mcp` 包装，不在首版承诺）。

#### 3.11.4 实现与验收

- CLI 作为 `apps/cli` 独立二进制（二进制名 `xcg`）（`cargo install --path apps/cli` / 随 release 附带各平台二进制）；仅依赖 core/versions/layouts/render，不依赖 GPUI（便于在服务器/CI/低资源环境运行）。
- 阶段 1 先实现 `yaml get/set/apply/validate/schema/actions`、`version`、`project` 基础；阶段 2 加 `preview render/scene/hitmap`；阶段 3 加 `template/resource/export/import`；阶段 7 加 `device`。
- **验收**：
  - 在无 GUI 的 Linux CI 容器内完成示例闭环（模板→修改→校验→PNG 渲染→导出 xly）。
  - `--json` 输出有 schemaVersion 与稳定结构；错误全部可定位到 path/code；exit code 符合约定；`--dry-run` 不写盘；原子写/失败不产生半成品。
  - 所有命令的 `help --json`/`commands --json` 自描述完整；关键命令有 shell 冒烟测试与 AI 工作流集成测试。
  - 同一工程经 CLI 与桌面端产出的 Resolved/Scene/PNG 一致（共享逻辑 + 黄金测试）。

---

## 4. 分阶段开发计划

估算按 1–2 名熟悉 Rust + 前端/Android 的开发者、并行推进测试与文档；实际按评审调整。

| 阶段 | 主题 | 估算 | 依赖 | 关键产出 |
| --- | --- | --- | --- | --- |
| 0 | 调研与规格冻结 | 1–2 周 | — | 规格文档、parity 清单、版本/特性清单初稿、fixtures、决策记录 |
| 0.5 | Web / Android 统一 GPUI 可行性 Spike | 2–3 周（可与 1/2 并行） | 0 | Web WASM 原型 + Android 嵌入宿主原型、验证报告、Web/Android 路线决策 |
| 1 | 版本管理 + 配置核心增强 + CLI 基础 | 3–5 周 | 0 | `xime-versions` 目录/能力集、分版本基座、合并层 + Resolved 模型 + 回归测试、AI 友好 CLI 基础 |
| 2 | 键盘核心 MVP（P0） | 4–6 周 | 1 | Scene IR（分层/哈希）、布局/配色/交互、共享渲染器、PNG 快照、P0 对齐、增量缓存基础 |
| 3 | 模板库与布局包 | 2–3 周 | 1 | `xime-layouts` 快照、导入导出、`.xly` 安全、CLI |
| 4 | 桌面 App MVP（GPUI Kit） | 4–6 周 | 2,3 | 三端可运行应用、完整编辑/预览（实时管线）/导出流、打包 |
| 5 | 1.0 对齐硬化与发布 | 2–3 周 | 4 | P1 覆盖、截图对比矩阵、性能/无障碍、签名分发 |
| 6 | Web / Android 落地（按 0.5 结论） | 3–6 周 | 2,5 | Web：统一 GPUI WASM 或 React 壳 + 位图；Android：spike 通过则 GPUI 宿主接入，否则冻结 |
| 7 | 设备推送（后续） | 1–2 周（HTTP 版）/ 更大（P2P） | 3,4 | `xime-device-link`、推送 UI、协议文档 |

### 阶段 0：调研与规格冻结

- 从 Xime 源码梳理完整配置字段 → 解析/合并/视觉/交互映射，产出：
  - `docs/config-spec.md`（字段、默认值、合并规则、版本差异）
  - `docs/config-quirks.md`（怪癖清单）
  - `docs/parity-matrix.md`（优先级、Xime 源码定位、测试状态）
  - `docs/scene-ir.md`（IR 草案 + 单位 + 文本/字体规则 + 命中模型）
  - `docs/version-model.md`（版本目录结构、能力集模型、版本/特性矩阵初稿与维护流程）
  - `docs/device-push.md`（记录 §3.6 的协议调研与决策）
- 版本调研：拉取 Xime git 标签/提交历史，识别各版本新增/变更的配置字段与渲染行为，建立「版本 → 特性 → 配置路径 → 源码依据」候选表，并用 `Xime-layouts` 的 `app_version` 校验锚点。
- 收集 fixtures：Xime `docs/config_examples`、`xime.yaml`、`Xime-layouts` 全部 15 份配置及资源、真机/模拟器参考截图（固定分辨率/密度/明暗/各模板/各面板）。
- 已确认决策见 §6（跟随 Xime 最新版 + 支持版本管理、Web 优先评估统一 GPUI、Android 条件性验证 GPUI 宿主、导出不要求保留注释、内置模板资源并支持用户导入 `.yaml`/`.xly` 与资源、实时预览管线）。阶段 0 只需细化字体方案与两个 spike 的具体用例。
- **验收**：上述文档评审通过；每个 P0 项目有可执行的验收场景定义。

### 阶段 0.5：Web / Android 统一 GPUI 可行性 Spike

- **Web**：用 `gpui-kit 1.1.0` 做最小 WASM 原型：加载器、字体打包/加载、三栏壳、表单、YAML 文本输入、键盘位图预览、菜单/弹窗、文件打开/保存/下载；按 §3.5 门槛在目标浏览器跑输入法、字体、性能、体积、平台能力测试，记录结论与阻塞问题。
- **Android**：用 `gpui-kit` 移动端支持（`gpui-mobile`/`gpui-pre-mobile` 兼容 fork）做最小嵌入 Android 宿主原型：版本兼容性/依赖解析、Activity 生命周期、完整编辑器代表页面、中文 IME 软键盘与输入、字体加载、共享渲染器纹理显示、SAF 文件、触摸滚动/长按、性能/APK 体积；按 §3.5 门槛测试并记录。
- **验收/决策门**：分别给出 Web 与 Android 的路线决策（Web：统一 GPUI vs React 壳 + 位图 fallback；Android：统一 GPUI 宿主 vs 冻结），归档测试数据与阻塞清单；若采用统一 GPUI，明确 `PlatformServices` 抽象与各端入口实现清单。

### 阶段 1：版本管理 + 配置核心增强

- 实现 `xime-versions`：版本目录/特性条目数据格式、受支持版本与基座快照管理（最新内置 + 常用历史版本）、`CapabilitySet` 计算、版本规则校验；同步/差异检查脚本从 Xime 上游生成候选更新。
- 实现 merge 规则（含按键仅外观覆盖、列表替换、行解析）与目标版本基座选择；Resolved 模型输出 `unsupported_fields` 与版本兼容信息。
- 实现 Resolved 强类型模型与序列化；沿用/整合现有校验器，补齐颜色、布局、手势、资源引用、版本字段校验。
- 保证现有文档 API 与 JNI/WASM 绑定不破坏（Android/Web 现有功能继续工作）。
- 构建 fixtures 回归测试：解析往返、合并结果、Resolved JSON golden、多版本能力门控与兼容报告。
- 实现 §3.11 CLI 基础：`help/commands --json`、`project init/import/info`、`yaml get/set/remove/apply/validate/describe/resolve/diff/schema/actions`、`version list/show/features/matrix`；统一 JSON 信封、退出码、`--dry-run`、原子写、stdin/stdout。
- **验收**：15 份 Xime-layouts + config_examples 全部通过；最新与至少若干常用历史版本可切换；每个基座字段均映射到特性；旧版本下不支持字段的校验/导出报告正确；Xime 关键 quirk 有测试用例覆盖；CLI 可无 GUI 完成配置读取/修改/校验/版本查询闭环。

### 阶段 2：键盘核心 MVP（P0）

- 定义 `KeyboardScene` IR（版本化），实现纯 Rust 布局引擎：
  - 设备上下文、键盘高度/内边距/安全区、行/键几何算法（含 uniform/stretch/width/columns/合并键/功能键宽度）。
  - 配色解析与派生、背景（solid/gradient/image）、候选栏基础样式。
  - 键帽视觉（圆角/alpha/rim/阴影参数）、文案/手势提示/图标、compact/standard、字号规则。
  - 26 键中英、数字、常用符号、T9 基础、平板基础段。
- 实现交互状态机（点按、长按、双击、四向滑动、气泡、Shift/中英、面板切换、删除预览命令）。
- 为实时预览打好基础：Scene 分层（background/keys/overlays/candidateBar）、稳定节点 ID 与内容哈希、场景差值/失效范围输出（§3.8）。
- 实现 `xime-keyboard-render`（`tiny-skia` + `cosmic-text`）：`KeyboardScene` → RGBA 位图 / PNG，含渐变、模糊阴影、玻璃/背景模糊分层合成、图片 fit、文本整形、字形缓存、静态层缓存与脏矩形重绘；搭建 PNG 快照与真机/模拟器参考截图对比流程（固定 AVD、关闭动画、只比键盘区域或固定候选栏）。
- **验收（退出标准）**
  - P0 清单全部实现并有黄金测试；
  - 所有内置模板在手机竖屏/平板/明暗/中英/面板下的 PNG 截图与 Xime 参考图在几何上对齐，视觉差异在约定阈值内并通过人工评审；
  - 同一输入场景 JSON 确定性一致（哈希测试）；
  - 性能基线：360dp 宽 26 键场景构建 < 2ms（普通开发机，debug 放宽）。
- CLI `preview render/scene/hitmap` 可用（不依赖 GPUI 的共享渲染器），支持设备/明暗/section/交互状态参数与 `--meta` 输出。

### 阶段 3：模板库与布局包

- 实现 `xime-layouts`：内置快照（含许可证/来源清单）、模板索引、远端索引兼容、本地导入（含直接导入 `.yaml`/`.xly` 进入编辑）。
- 实现 `.yaml` / `.xly` 导入导出与安全检查、资源引用校验、版本兼容提示；实现工程资源管理与资源包导入。
- 实现 CLI：`validate`、`export`、`snapshot`、基座同步差异检查、批量准备 fixtures；并按 §3.11 扩展 `template`/`resource`/`export`/`import`/`bundle` 命令与 `--json` 输出契约。
- **验收**：模板库全部模板逐个导入→解析→导出→再导入语义等价；piano 的 `sounds/piano/*.ogg` 在 `.xly` 往返中完整保留且不进 `.yaml`；恶意 zip 用例全部拒绝；CLI 模板/资源/导入导出命令可通过 `--json` 闭环操作。

### 阶段 4：桌面应用 MVP（GPUI Kit）

- 搭建 GPUI Kit 应用骨架与工作区工程；实现可复用 GPUI 组件 `KeyboardPreview`（`xime-keyboard-gpui`：props/events、Interactive/Select/Static 三模式、纹理缓存、交互状态机与动画、命中/指针捕获、语义树），应用页面直接嵌入组件，不重复实现键帽绘制。
- 实现核心用户流：模板选择 / 直接导入 → 编辑（四分区 + 原始 YAML + 校验）→ 预览（设备/明暗/方案/面板/手势模拟/点键定位）→ 保存工程 → 导出 `.yaml`/`.xly`。
- 实现 §3.8 实时预览管线：后台 resolve/布局/光栅化、revision 单飞、防抖/帧合并、分层哈希缓存与脏区重绘、overlay GPU 合成、解析失败保留上次有效预览、纹理缓存 LRU。
- 实现版本相关界面：目标版本选择器（最新/固定）、版本兼容徽标与校验分组、特性矩阵查看/对比、导出兼容报告与按版本清理；工程保存目标版本。
- UI 视图与平台能力解耦（`PlatformServices`：文件/存储/剪贴板/通知/字体下载），为阶段 6 统一 GPUI Web 预留；若阶段 0.5 已判定走 React fallback，则桌面端只保留桌面实现。
- 最近文件、拖放、设置、基本 i18n；三平台打包脚本与 CI（macOS .app/.dmg 签名公证脚本、Windows zip/Inno Setup、Linux tar.gz/deb）。
- **验收**：
  - 现有 Web 的核心编辑能力在桌面端均有对应入口（功能对照表逐项签字；Android 若纳入再对照）；
  - 三平台安装包可启动、打开/保存/导出、预览交互正常；
  - GPUI 显示管线与共享渲染器黄金输出一致（纹理缩放/DPI 正确）；
  - 交互帧率达标，无阻塞主线程的重计算（配置解析/场景计算/光栅化后台化、缓存与脏矩形增量）。

### 阶段 5：1.0 对齐硬化与发布

- 补齐 P1 项（横屏、平板细节、阴影/玻璃/字体配置、状态切换、更多面板）。
- 全模板 × 设备 × 明暗 × 页面矩阵截图评审；修复差异并回流黄金测试。
- 稳定性、崩溃恢复、无障碍基础（键位标注/可访问性）、日志/诊断包。
- 发布 1.0（桌面三端），文档：用户指南、模板制作指南、格式说明（yaml/xly）、已知差异（如 Android 动态取色/窗口模糊的近似）。
- **验收**：矩阵评审通过；已实现范围与 `parity-matrix.md` 状态一致；发布检查清单完成。

### 阶段 6：Web / Android 落地（按阶段 0.5 结论分别选择）

- **Web 方案 A：统一 GPUI（spike 通过）**
  - 桌面与 Web 共用同一套 GPUI 视图与组件；提供 WASM 入口、加载器、浏览器 `PlatformServices` 实现（文件打开/下载、剪贴板、本地存储、字体/资源加载）。
  - 处理浏览器字体加载、CJK 覆盖、单窗口限制、URL/刷新恢复与资源端点；接入共享渲染器位图预览。
  - 统一场景哈希与像素测试：WASM 输出与桌面共享渲染器一致；截图验证显示管线。
  - 浏览器兼容、输入法、无障碍与首屏/体积/内存指标回归纳入 CI/发布检查。
- **Web 方案 B：React 壳 + core/render WASM（spike 未通过时的 fallback）**
  - 将 `xime-keyboard-core` + `xime-keyboard-render` 编译 WASM，输出 `KeyboardScene` 与 RGBA 位图；React 端用 Canvas 显示位图，保留现有编辑器 UI 与测试。
  - 统一场景哈希与像素测试：同一 fixture 下 WASM 输出与桌面共享渲染器一致。
- **Android 方案 A：GPUI 嵌入宿主（spike 通过）**
  - 复用同一套 GPUI 视图；Android 宿主提供渲染表面、输入法/触摸事件、SAF 文件、剪贴板、存储等平台能力；共享渲染器输出纹理。
  - 处理生命周期/配置变化/后台恢复、字体随包、性能与 APK 体积基线；真机/模拟器回归测试。
- **Android 方案 B：冻结（spike 未通过）**
  - 不投入 JNI/Compose 预览改造；现有 `app/` 保持现状，仅保留设备推送目标（手机 Xime 输入法）。

> 2026-12-27 落地注记：**6.1 Web 走方案 B 收口、6.2 Android 维持冻结**——编排宿主
> `xime-preview-wasm`（`Preview` 结构：基座/env/字体跨重建复用；`new`/`setConfigJson`/
> `setView`/`step`/`baseRgba`/`overlayRgba`/`hitRegions` 出口，与 GPUI `build.rs` +
> `KeyboardPreview` 同语义移植：调色板提取、机器状态承接、section/shift/ascii 视图
> 联动重建）。React 侧 **工作台复刻**：`StagePanel`（桌面舞台 1:1——顶栏/画布手势
> 缩放平移/取景裁切/缩放条/输出区/键盘｜YAML 视图）+ `PreviewSettings`（预览设置
> 全控件）+ 三栏工作台（`StageViewState` 同 Workspace 归属）+ ⌘1/2/3·⌘⇧D·⌘⇧M；
> `keyboard_crop_rect` 下沉 core 共用；黄金哈希三端一致（CLI 同步修 `latest` 请求
> 记号不进场景 `target_version`）。字体 JS fetch → `loadFont`（wasm 无 fs）。
> 余 W2 检查器页签、W3 顶栏 chrome。细节见 `docs/TODO.md` §6.1。

### 阶段 7：设备推送（后续，按 §3.6 预留实现）

- 先交付兼容当前 Xime 的 HTTP 上传路径：桌面端发现/输入地址或扫码 → 检查模式 → 选择 `.yaml`/`.xly` → 上传 → 展示结果；CLI 提供 `device scan` / `device push <yaml|xly> --address <url> [--json]`。
- 同步完善 `docs/device-push.md`、`xime-device-link` 抽象与错误码；与 Xime 侧确认 P2P 文件/布局传输协议扩展后再做常驻直连。
- **验收**：手机与电脑同网段，桌面成功推送单 `.yaml` 与含资源的 `.xly`，Xime 端导入成功并可选生效；失败场景（版本不兼容、包过大、资源非法、模式不匹配）有明确提示。

---

## 5. 测试与一致性保障

1. **配置层测试**：unit + fixture 回归（解析往返、合并、校验、Resolved golden）。
   - **版本层测试**：版本目录一致性（字段全覆盖、版本/特性引用有效）、能力集门控矩阵、固定旧版本解析/预览/导出兼容报告、未知版本回退规则。
2. **布局核心测试**：
   - 几何单测（行宽/键宽/圆角/间距/平板覆盖/横屏拆分）。
   - 颜色与派生单测（对照 Xime `KeyboardTheme` 规则）。
   - 交互状态机模型测试（事件序列 → 状态/命令）。
   - 场景 JSON 黄金快照（版本化，变更需显式更新说明）。
3. **视觉黄金测试**：
   - `xime-keyboard-render` 直接输出 PNG（RGBA 光栅结果）；由 CI 存档并提供 review 工具；不以 SVG 作为基线（滤镜/文本差异不可控）。
   - 参考图来源：Xime 真机/模拟器固定条件截图（分辨率、density、字体、locale、候选内容固定）；每个模板关键页面一张。
   - 对比指标：几何/颜色断言优先；像素差异率阈值 + 差异热图；阈值与豁免（Android-only 效果、抗锯齿）写入测试说明。
4. **跨端显示测试**：共享渲染器基线 vs 桌面 GPUI 纹理显示截图、Web 显示截图；同样的场景哈希 + 像素对比，验证显示管线未引入缩放/颜色偏差。
4.1 **实时预览性能测试**：单键编辑 / 主题切换 / 布局改动的更新耗时与帧率基准；revision 单飞与取消测试；连续拖动不堆积；缓存命中率与内存上限测试；解析失败保留旧预览。
5. **模板包测试**：所有模板往返、资源清单、安全用例、版本兼容。
6. **桌面端集成测试**：GPUI 无头/driver 测试关键交互（模板切换→编辑→预览变化→导出）；打包后在干净环境冒烟。
7. **CI**：Rust 三端编译测试 + wasm 检查（若启用）+ Windows/macOS/Linux 打包矩阵；黄金图差异作为必过门禁（允许显式更新基线）。

---

## 6. 风险与待确认决策

| 风险 / 决策 | 说明 | 建议 |
| --- | --- | --- |
| 「完美复刻」范围与 Xime 演进 | Xime 渲染代码体量大且持续改动（如 3.x 新增按键级外观、平板档） | 目标为跟随最新版：内置最新基座 + 上游差异监测与同步流程；按 P0/P1/P2 分阶段；每项挂源码定位与测试；未支持的新字段显式标记而非静默错画 |
| 字体与文本度量跨平台差异 | GPUI/macOS/Windows/Linux/浏览器字形与度量不同，影响居中、换行、截断 | 共享渲染器内用 `cosmic-text`/`swash` + 捆绑字体统一整形与光栅化，各端不调用平台文本排版；黄金测试约束文本框 |
| 共享软件渲染器性能与质量 | CPU 光栅化在动画/高 DPI 下可能成为瓶颈；文本 hinting/emoji 需工程处理 | 静态层缓存 + 脏矩形重绘 + 字形缓存 + 按 scale 渲染；emoji/图标优先矢量或打包资源；预留同 IR 的 GPU fast path，但以像素门禁验证 |
| GPUI Kit Web 成熟度 | 官方标注 WASM 仅演示（单窗口、字体为空、CJK 回退），浏览器兼容/输入/无障碍/分发未验证 | 阶段 0.5 限时 spike 验证统一 GPUI 的可行性并设指标门槛；不通过则走 React 壳 + core/render WASM 位图 fallback，键盘视觉仍一致 |
| Android 路线 | 双端维护成本高；但若能直接用 GPUI 可显著降低三端成本；官方移动端支持仍是实验性 | 阶段 0.5 做 GPUI Android 嵌入宿主 spike：通过则纳入统一 GPUI，否则现有 `app/` 冻结；不做 JNI/Compose 重写 |
| GPUI 移动端限制 | 文档仅验证有限聊天场景、Android 宿主路径独立、`gpui-pre-mobile` 版本与 Kit 需对齐、完整应用布局/输入法/无障碍未验证 | spike 明确版本解析与升级路径、真实编辑器代表页面、IME/字体/性能/体积门槛；决策门严格，失败不硬上 |
| 实时预览性能 | 帧内合并/解析/布局/光栅化若同步执行会卡 UI；高频拖动取色产生任务堆积 | 后台任务 + revision 单飞/取消 + 防抖/帧合并 + 分层哈希缓存 + 脏区重绘 + overlay GPU 合成；性能目标见 §3.8.4 |
| 配置版本与基座升级 | 基座 `xime.yaml` 随 Xime 升级；模板声明 `app_version` | 始终内置最新基座 + 常用历史快照 + 同步脚本/CI 差异报告 + fixtures 回归；旧模板兼容提示 |
| 版本/特性矩阵维护成本 | Xime 演进快、特性与字段映射需人工审校；漏标会导致预览/导出行為错误 | 目录与基座同源生成 + CI 字段全覆盖检查；模板 `app_version` 与 Xime 测试形成锚点；每次上游同步产出差异报告与待办；不支持字段强制显式标记 |
| 固定旧版本预览的准确性 | 旧版本基座快照可能不完整，或渲染行为与最新差异大 | 常用发布版本保留基座快照；能力按规则门控；未知版本采用不高于目标的最近快照并显式提示「近似」 |
| 注释保留 | 现有动态树往返可能丢注释；模板 YAML 注释很多（说明文档） | **已确认可有可无**：导出规范化、不保证保留注释；如后续需要再引入 YAML CST，不影响现有架构 |
| 许可证 | Xime / Xime-layouts / libximep2p 为 GPL-3.0；项目为 GPL-3.0-or-later | 兼容；内置模板与资源保留版权/许可；核对 piano 等音效资源许可 |
| `.xly` 安全 | 用户导入第三方包 | 白名单目录/扩展名、拒绝路径穿越/链接/超限、资源引用边界校验 |
| 模板资源体积 | 内置全部模板（含音频/图片）增大安装包；后续用户还会导入资源 | **已确认可内置**：全量内置模板与资源；同时开放用户导入资源/`.yaml`/`.xly` 编辑；安装包体积与资源分包按需下载作为后续优化 |
| 预览边界 | 系统取色、窗口模糊、输入法行为、语音等无法完全还原 | UI 明确标注「预览近似」；Parity 矩阵记录不可复刻项 |
| 预览/编辑点击冲突 | 现有交互点击按键即进入手势编辑 | 明确划分编辑态/模拟态（工具栏切换 + 快捷键） |
| 范围蔓延 | 容易滑向完整输入法/候选引擎 | 守住「布局/主题/手势预览」边界，非目标写进文档 |

**已确认决策（2026-12-24）**

1. **Xime 版本**：默认跟随最新版，同时**支持版本管理**：用户可选择目标版本，查看每个版本有哪些特性，解析/预览/校验/导出/模板均按目标版本工作；通过版本目录 + 分版本基座 + 上游差异监测/同步流程保持更新。
2. **Web 路线**：有了共享渲染器位图预览后，**优先评估「桌面 + Web 统一 GPUI 视图（WASM）」**，以阶段 0.5 spike 的浏览器/输入/字体/性能/体积指标为决策门；不通过则退回「保留现有 React 壳 + core/render WASM 输出位图 + React Canvas 显示」。两条路线键盘视觉一致。
3. **YAML 注释**：可有可无；导出按规范化文本输出，不做注释保留（文档层仍保留字段顺序与未知字段）。
4. **模板与资源**：模板及资源可直接内置；后续开放用户导入资源（图片/字体/音效等），并支持直接导入 `.yaml` / `.xly` 文件进入编辑、预览、再导出。
5. **Android**：暂不投入编辑/预览端；现有 `app/` 冻结，**除非**阶段 0.5 的 GPUI Android 宿主 spike 证明可直接复用 GPUI 视图且关键门槛达标——通过则与桌面/Web 统一 GPUI，否则保持冻结。手机端仍作为后续布局包推送目标（Xime 输入法本身）。
6. **实时预览**：采用 §3.8 的后台增量管线（revision 单飞、分层哈希缓存、脏区重绘、overlay GPU 合成），以性能指标作为阶段 2/4 验收项。

---

## 7. 立即可执行的下一步（阶段 0 清单）

1. 建立 `docs/` 下的 6 份规格文档骨架：`config-spec.md`、`config-quirks.md`、`parity-matrix.md`、`scene-ir.md`、`version-model.md`、`device-push.md`。
2. 从 Xime 源码（`KeysConfigHelper.kt`、`KeyBinding.kt`、`ui/keyboard/*`、`ui/theme/*`、`settings/LayoutPresets.kt`、`settings/WirelessImportHelper.kt`、`third_party/libximep2p`）整理字段与渲染/交互映射，填首批 P0 条目。
3. 版本调研：整理 Xime 发布标签与配置字段演进，形成版本/特性矩阵初稿与首批基座快照清单（最新 + 常用历史版本）。
4. 收集 fixtures：冻结 `xime.yaml` 基座快照；复制/链接 `Xime-layouts` 全部模板与 `docs/config_examples`；登记来源与许可。
5. 建立参考截图流程：固定 AVD 配置（分辨率 1080×2412 / density、平板、横屏），按模板与页面批量截图。
6. 按 §6 已确认决策补充文档（版本管理与同步机制、用户资源/文件导入流程、Web WASM 场景协议），随后进入阶段 1。

---

## 8. 后续演进路线与阶段工作包（持续规划）

### 8.1 版本化路线图（建议）

| 版本 | 主题 | 内容 |
| --- | --- | --- |
| 0.x（内部里程碑） | 核心与桌面 MVP | 阶段 0–4：版本目录/配置核心、键盘核心 P0、模板/包、GPUI 桌面应用三端可运行 |
| 1.0 | 桌面正式版 | P1 对齐、版本管理 UI（选择器/矩阵/兼容报告）、模板全量内置、`.yaml`/`.xly` 导入导出、三端签名分发 |
| 1.1 | Web 落地（Android 视 spike 结果决定是否同批） | 按阶段 0.5 结论采用统一 GPUI WASM 视图，或 React 壳 + core/render WASM 位图；Android 若 spike 通过则接入 GPUI 宿主 |
| 1.2 | 用户资源与模板工作流 | 资源管理增强（资源包导入、替换、分享）、另存模板/打包导出、模板缩略图生成与本地模板库管理 |
| 1.3 | 设备推送（HTTP 兼容路径） | 连接同网 Xime 网页导入/扫码/粘贴地址上传 `.yaml`/`.xly`，导入回执与版本兼容提示 |
| 1.4 | 版本数据包与自动跟进 | 可下载版本数据包（新基座 + 特性目录，校验签名/哈希）、更新提示、CLI 同步检查 |
| 2.0 | 生态与设备直连 | 与 Xime 协作的设备互联 P2P 布局推送/回执；远端模板/资源库（可选）；更多自动化 |

### 8.2 版本跟进的固定流程（SOP，贯穿所有阶段）

1. **监测**：CI/定时任务检查 Xime 上游新标签与 `xime.yaml`/配置文件/关键 Kotlin 渲染代码变化，产出字段级差异报告。
2. **分类**：为新增/变化字段建立或更新 `Feature` 条目、引入版本、配置路径、优先级（P0/P1/P2）与是否影响预览/导出/包格式。
3. **入库**：更新基座快照、版本目录、fixtures 与参考截图；跑全量配置/场景/视觉回归。
4. **实现**：按 parity 流程补齐引擎支持（未支持字段先在 UI/校验显式标记）。
5. **发布**：随应用版本或版本数据包发布；在特性矩阵与更新说明中列出支持的版本范围。

### 8.3 阶段 0–1 工作包（WBS）

| 编号 | 工作包 | 产出 | 依赖 |
| --- | --- | --- | --- |
| W0-1 | Xime 配置字段全量盘点 | `config-spec.md` 字段表（含默认值/合并/视觉映射） | — |
| W0-2 | 渲染与交互怪癖清单 | `config-quirks.md`（每项带源码定位） | W0-1 |
| W0-3 | 版本目录模型与初始矩阵 | `version-model.md`、`catalog` 草案、首批基座快照 | W0-1 |
| W0-4 | Scene IR 与文本/字体规则 | `scene-ir.md`、`KeyboardScene` schema 草案 | W0-1 |
| W0-5 | 设备推送调研 | `device-push.md`（HTTP 端点、P2P 现状与扩展点） | — |
| W0-6 | Fixtures 与参考截图 | 模板库全量模板 + config_examples + 固定 AVD 截图集 | W0-1 |
| W0-7 | Web / Android 统一 GPUI Spike | WASM 原型 + Android 嵌入宿主原型、浏览器/设备验证报告、Web/Android 路线决策 | W0-1 |
| W1-1 | 文档层兼容性保持 | 现有 config-core API 回归通过 | W0-1 |
| W1-2 | 版本目录与能力集 | `xime-versions` 数据格式、解析、校验、字段全覆盖 CI | W0-3 |
| W1-3 | 合并层与多版本基座选择 | 合并规则实现、按键仅外观覆盖、行解析、版本基座选择 | W1-2 |
| W1-4 | Resolved 模型与兼容报告 | 强类型模型、`unsupported_fields`、版本校验/导出报告 | W1-3 |
| W1-5 | 同步/差异脚本与 fixtures 回归 | 上游 diff 报告、基座更新流程、全量 golden | W1-2, W1-4 |
