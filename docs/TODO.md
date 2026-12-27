# Xime Config Generator 重构 TODO

> 对应规划：`docs/refactor-plan.md`（详细设计与背景见该文档）。  
> 用法：完成一项勾一项 `- [x]`；部分完成可拆子项，不要直接勾父项。  
> 图例：`[ ]` 未开始 · `[x]` 已完成。  
> 审计（2026-12-27）：逐项对照代码/测试/文档核定历史欠账（阶段 0/1/3、5.1 对齐、4.5 部分验收等
> 实质早已完成但勾选未维护），完成项已勾并附证据；「停工记录 · 仍未完成」兜底行内已完成子项已收编删除。

## 进度总览

- [ ] 阶段 0：调研与规格冻结（余参考截图采集两条）
- [ ] 阶段 0.5：Web / Android 统一 GPUI 可行性 Spike
- [x] 阶段 1：版本管理 + 配置核心增强
- [ ] 阶段 2：键盘核心 MVP（P0）（余旧 schema 对照/编辑器动作预览，305–308 归阶段 5 parity）
- [x] 阶段 3：模板库、直接导入与布局包
- [ ] 阶段 4：桌面应用 MVP（GPUI Kit）
- [ ] 阶段 5：1.0 对齐硬化与发布
- [ ] 阶段 6：Web / Android 落地（按 0.5 结论）
- [x] 阶段 7：设备推送（LAN 首版：CLI `device scan/push` + 桌面「导出到手机」；P2P 待启动）
- [ ] 持续：Xime 版本跟进流程（SOP）

---

## 已确认决策（记录用，已完成）

- [x] Xime 版本：默认跟随最新，同时支持版本管理，可选择目标版本并查看各版本特性
- [x] 预览渲染：纯 Rust 共享渲染器输出 RGBA 位图/PNG（渐变、模糊、玻璃分层合成均在渲染器内），SVG 不作为预览/黄金基线
- [x] Web 路线：优先评估「桌面 + Web 统一 GPUI 视图（WASM）」，阶段 0.5 spike 决策；不通过则 fallback 为 React 壳 + core/render WASM 位图 + React Canvas 显示
- [x] Android 路线：暂不投入；现有 `app/` 冻结，不做 JNI/Compose 预览；**除非阶段 0.5 GPUI Android 宿主 spike 通过**，则一并统一 GPUI
- [x] YAML 注释：可有可无，导出规范化、不保留注释
- [x] 模板与资源：全量内置模板资源；后续开放用户导入资源，并支持直接导入 `.yaml` / `.xly` 进入编辑
- [x] 实时预览：采用后台增量管线（revision 单飞、分层哈希缓存、脏区重绘、overlay GPU 合成）
- [x] CLI：提供 AI 友好的 `apps/cli`（`--json`、stdin/stdout、ops 批量修改、校验、渲染预览 PNG、模板/导出、后续设备推送），与桌面共享核心库
  - 注记：二进制名 **`xcg`**（`apps/cli` 包内 `[[bin]] name = "xcg"`）；阶段 1/2/3/7 与共享核心对齐（M0–M6）完成，缺口见 `docs/cli-spec.md` §8（余 `xcg mcp`、扫码、版本兼容门禁等零散项）。
  - 注记（2026-12-27）：文档编辑子命令 **`xcg doc` → `xcg yaml`**（未发布期定名，命令面直白；WorkingDocument 概念名不变，内部 Rust 标识符 `doc_cmds`/`DocCommand` 保留）。selfdesc 树 / completions / help / parity / 测试 / 文档全量同步；顺带修正 selfdesc 对 `describe` 误报 `--key`/`--pointer` flags（实际为位置参数 `describe <target> <pointer>`）。
  - 注记（2026-12-27）：新增**用户手册 `docs/xcg.md`**（安装/上手/命令参考/ops 与事件脚本/配方/排错；cli-spec 回归纯规格）。修正 cli-spec §5 工作流的 `project init --template` 幻影 flag（实际形态：模板起步 `template use <id> <dir>`、空白起步 `project init <dir>`）；README CLI 示例同步（`--output`/设备档全名/地址带 scheme）。

---

## 阶段 0：调研与规格冻结

### 0.1 文档骨架

- [x] 创建 `docs/config-spec.md` 骨架（字段 / 默认值 / 合并规则 / 版本差异）
- [x] 创建 `docs/config-quirks.md` 骨架（怪癖清单，带 Xime 源码定位）
- [x] 创建 `docs/parity-matrix.md` 骨架（源码位置 / 字段 / 优先级 / 测试 / 状态）
- [x] 创建 `docs/scene-ir.md` 骨架（IR 草案 / 单位 / 图层 / 命中模型）
- [x] 创建 `docs/version-model.md` 骨架（版本目录结构 / 能力集 / 特性矩阵 / 维护流程）
- [x] 创建 `docs/device-push.md` 骨架（HTTP 导入端点 / P2P 现状 / 扩展点）
- [x] 创建 `docs/config-merge-rules.md`（对照 Xime 合并规则与列表替换规则）
- [x] 创建 `docs/font-policy.md`（捆绑字体、字体覆盖、文本测量规则、回退链）
- [x] 创建 `docs/parity-testing.md`（截图环境、对比指标、阈值与豁免）
- [x] 创建 `docs/preview-pipeline.md`（实时预览更新管线、失效范围表、性能目标）
- [x] 创建 `docs/cli-spec.md`（命令树、JSON 输出信封/退出码、路径/ops 语法、自描述输出 schema、AI 工作流；源自计划 §3.11，现状与缺口已记录）
- [x] 初步盘点配置项覆盖差距（见 `docs/config-coverage.md`：actions 预设、section type、面板/T9/笔画/手写、颜色 Background、字体、PC-only 字段等）

### 0.2 Xime 配置与渲染调研

- [x] 盘点 `xime.yaml` 全部字段并映射到解析 / 合并 / 视觉 / 交互 → `docs/config-spec.md`（基座全部段含 `numbers_pad`/`qwerty_tablet`/面板/T9/笔画/手写）
- [x] 整理 `KeysConfigHelper.kt` 全部配置数据结构与默认值 → `docs/config-spec.md` + `docs/config-quirks.md`（含 `KeyboardColorsConfig`/`KeyboardKeyConfig`/`KeyboardGlassConfig`/`BackgroundConfig`/`ColorSchemeEntry`/`KeyboardT9Config`/`KeyboardStrokeConfig`/`MetadataConfig`/`StyleConfig`/`XimeConfig`）
- [x] 整理 `KeyBinding.kt` 手势模型（tap / double_tap / long_press / 四向滑动 / 动作类型 / display）→ `docs/gesture-model.md`（数据结构/槽位默认/long_press 两写法/style-only 合并/功能键 id/告警全集，源码逐行核对）
- [x] 整理 `ui/keyboard/*` 布局几何规则（行 / 键宽 / 间距 / 圆角 / 横屏 / 平板 / 面板 / T9 / 笔画 / 手写 / 气泡 / 候选栏）→ `docs/layout-geometry.md`
- [x] 整理 `ui/theme/*` 配色派生规则（色值为 `0xAARRGGBB`、`_dark`、对比文字色、选中态、alpha/rim、背景、玻璃/阴影）→ `docs/theme-color-rules.md`
- [x] 整理字体配置查找规则（`key_font` / `key_label_font` / `candidate_font` / `comment_font`）→ `docs/font-policy.md`（路径四规则、ChaiPUA 回退、旧别名无效）
- [x] 整理按键级外观（`keys.<id>.corner_radius/background/background_dark/text_color/text_color_dark`）与仅外观覆盖规则 → `docs/theme-color-rules.md` §5、`docs/gesture-model.md` §5、`docs/config-spec.md` §2.4
- [x] 整理平板档规则（`*_tablet` 段、`smallestWidth ≥ 600dp`、内衬 / 圆角 / 间距）→ `docs/layout-geometry.md` §2.6/§10
- [x] 整理横屏规则（拆分行、阶梯缩进、紧凑字号、行距、分体）→ `docs/layout-geometry.md` §2.5
- [x] 整理怪癖清单：`common_symbols` vs `symbol` 键名、`style.font_size` 死字段、字号长度兜底、`mode_change` 目标记忆、`earth` 文案、`y`/`n` 解析等（`docs/config-quirks.md` #1–#33 全部带源码定位；`y`/`n` 解析核对：布尔字段走 `toBooleanStrictOrNull`，`y`/`n` 字符串保持字符串不转布尔；新增 shadow 0.5 解析失败、平板覆盖整体替换、candidate bar 背景等怪癖）
- [x] 整理候选栏样式与配色字段 → `docs/layout-geometry.md` §9 + `docs/theme-color-rules.md` §6
- [x] 填写 `docs/parity-matrix.md` 首批 P0/P1/P2 条目（源码定位、配置字段、测试用例编号、验收场景定义）
- [x] 核对 `docs/config-coverage.md`：逐字段对照最新 `xime.yaml` / `KeysConfigHelper.kt` / `KeyBinding.kt` / `KeyActionRegistry.kt` / `GestureAction.kt`，补齐类型、默认值、版本、平台、源码定位并转入 `docs/config-spec.md` / `docs/config-merge-rules.md`（含旧版迁移差异与平台字段）
- [x] 整理完整动作/命令权威表（GestureAction 全集 + command 全集 + 未知动作/命令降级告警）→ `docs/action-registry.md`（源码逐行核对：27 动作 + 9 命令闭集 + 域分类；config-coverage §0.11 与源码一致，`commit_literal_digit` 为内部动作）
- [x] 整理 `keyboard.actions` 预设与 `{ use }` 引用语义（含未知预设告警）→ `docs/config-merge-rules.md` §3、`docs/config-quirks.md` Q-25（不可嵌套、缺省 commit、custom 覆盖基座）
- [x] 整理 section `type` / 任意段名 / `schemas` 并集追加 / 多 T9 笔画变体规则 → `docs/config-spec.md` §2、`docs/config-merge-rules.md` §5、`docs/config-quirks.md` Q-24/Q-25
- [x] 整理面板 `number`(columns: left/rows/right + 键柱) 与 `common_symbols`(full) 的布局、功能键 id、宽高/圆角规则 → `docs/layout-geometry.md` §4、`docs/config-spec.md` §4
- [x] 整理 `t9`（layout/keys/side_symbols/内置默认/外观限制）、`stroke`（标签 id/locale/side_symbols）、`handwriting`（键 id/外观）细节 → `docs/layout-geometry.md` §5–§7、`docs/config-spec.md` §5
- [x] 整理颜色方案全部字段：三种 Background（keyboard/key/candidate_bar）、selected 变体、`dynamic_color`、派生/对比色规则 → `docs/theme-color-rules.md` §2–§3、`docs/config-spec.md` §1.2/§3
- [x] 整理全局/字体/PC-only/非视觉字段：`keyboard.background`（含 `KeyboardGlassConfig` 怪癖）、`keyboard.key`（alpha/rim/覆盖）、`shadow.shape_radius`、`keyboard.fonts` 路径规则与 ChaiPUA 回退、`style` PC 字段与旧字体别名、`correction`/`fuzzy_pinyin` → `docs/config-spec.md`、`docs/font-policy.md`、`docs/config-quirks.md`
- [x] 确认预览「编辑态 / 模拟态」交互定义并写入文档（`docs/scene-ir.md` §6.1：Static/Select/Interactive 三模式 + 事件语义，源自计划 §3.8.0/§3.9）
- [x] 确认字体方案初稿（首版捆绑字体清单与许可）→ `docs/font-policy.md` §4.1：ChaiPUA 0.2.7（GPL-3.0，tansongchen/input 已核对）+ Noto Sans SC / Noto Sans（OFL-1.1）+ Inter（OFL-1.1）+ 可选 JetBrains Mono（OFL-1.1）
- [x] 确认 Android 路线：Android 端已废弃，保留 `app/` 不投入；不做 JNI/Compose 预览，不做 GPUI Android spike；读取 Xime 源码仅作配置语义参考

### 0.3 版本与特性调研

- [x] 拉取 Xime git 标签、发布日期与提交历史（稳定 tag 表见 `docs/research/03-version-feature-matrix.md` §1；上游 `~/StudioProjects/Xime` 本地镜像）
- [x] 对比各版本 `xime.yaml` 差异，整理新增 / 改名 / 删除 / 默认值变化字段（v3.3.0 起机器产出 `docs/research/version-diffs.{md,json}`；早期归档 `02-version-anchors.md`；脚本 `scripts/research/version_diff.py`）
- [x] 结合关键 Kotlin/渲染代码变更，整理「版本 → 特性 → 配置路径 → 源码依据」候选表（`03-version-feature-matrix.md` §3；提交用 `git tag --contains` 核验首次进入稳定 tag）
- [x] 整理 `Xime-layouts` 各模板 `metadata.app_version` 锚点（如 gboard `>=3.5.0`；全 15 模板见 `03-version-feature-matrix.md` §4）
- [x] 识别首批受支持版本与基座快照清单（v3.3.0~v3.7.2 + 历史关键版本；`03-version-feature-matrix.md` §5；历史基座快照待阶段 0.4 补齐）
- [x] 完成 `docs/version-model.md` 的版本条目 / 特性条目 / 版本规则草案 —— 目录已落库 `crates/xime-versions/catalog/{versions,features}.toml`（`Catalog::builtin()` 27 版；`version list/show/features/matrix/compare`）
- [x] 完成特性矩阵初稿（按类别分组，标注引入版本与预览状态）—— `catalog/features.toml` + `research/05-feature-matrix-draft.md`；`version matrix --query/--category` 可查

### 0.4 Fixtures 与参考素材

- [x] 冻结最新 `xime.yaml` 基座快照并记录来源提交 / 版本 / 哈希 / 许可证
- [x] 收集常用历史版本 `xime.yaml` 基座快照 —— `fixtures/xime/base/` 7 代（3.0.0/3.2.0/3.5.0/3.6.0/3.7.0/3.7.1/3.7.2）+ MANIFEST；`version compare` 基座 sha 差异
- [x] 收集 Xime `docs/config_examples` 全部样例
- [x] 收集 `Xime-layouts` 全部 15 个模板配置与资源（含 piano `sounds/`、templates `themes/` 等）
- [x] 记录 `Xime-layouts` 来源 commit、GPL-3.0 许可与归属
- [x] 核对第三方资源（如 piano 音效）许可（结论：piano `sounds/piano/` 33 个 OGG 与模板同仓库同提交新增（2e7b31cb，作者 kingzcheung），非独立第三方素材，随仓库 GPL-3.0 分发、无独立声明；实测 Ogg Vorbis 单声道 22050Hz、总 ~264KB；已记入 `fixtures/xime-layouts/SOURCE.json` `source.piano_sounds_check`。模板 images/ 预览截图同理为本仓库产物）
- [ ] 建立固定 AVD / 设备截图配置文档（分辨率 1080×2412 / density、平板、横屏、locale、关闭动画）
- [ ] 按模板 × 页面 × 明暗采集 Xime 真机 / 模拟器参考截图
- [x] 建立 `docs/device-push.md` 调研记录（WirelessImportHelper 端点、libximep2p 现状；端点/模式/后缀白名单/P2P topic 扩展点已核对写入）

### 0.5 阶段 0 验收

> 2026-12-27 审计：四项正式评审在实施中被实际消化（规格冻结进 core、验收场景落成测试套件、矩阵落库、fixtures 可复现命令），补勾。

- [x] 规格文档评审通过 —— `config-spec.md`（源码逐行核对 v3.7.2）+ `config-merge-rules.md` + `config-quirks.md` 冻结
- [x] P0 每项有可执行验收场景定义 —— `scene_build_test`(12) / `interaction_test`(11) / 黄金像素 / 性能预算
- [x] 版本/特性矩阵初稿评审通过 —— 落库 `catalog/features.toml` + `version matrix/compare` 可查
- [x] fixtures 与参考截图可复现 —— `snapshot layouts/xime [--sync]` sha256 差异 + `MANIFEST.json`/`SOURCE.json`

---

## 阶段 0.5：Web / Android 统一 GPUI 可行性 Spike

> 2026-12 Android 清理：根目录 `app/`（Kotlin/JNI）已删除，Android 路线整体废弃；
> 0.5.2 / 6.2 仅在重新引入 Android 时适用。内置默认模板移至
> `fixtures/xime/default_custom.yaml`（roundtrip 回归保留）。

### 0.5.1 Web（GPUI WASM）

- [ ] 用 `gpui-kit 1.1.0` 搭建最小 WASM 入口与加载器（参考 `gpui_web`/gallery 方式）
- [ ] 原型页面：三栏壳、模板选择、表单/配色编辑、YAML 文本编辑器、键盘位图预览、菜单/弹窗
- [ ] 字体加载与 CJK 覆盖测试（捆绑字体 / 子集 / 按需加载 / Canvas 回退）
- [ ] 中文/英文输入法与组合输入测试（表单与 YAML 编辑器）
- [ ] 平台能力验证：打开/保存/下载 `.yaml`/`.xly`、拖放导入、剪贴板、本地工程存储、URL/刷新恢复
- [ ] 浏览器矩阵：Chrome / Edge / Safari / Firefox 最近两个大版本
- [ ] 性能与分发指标：首屏时间、WASM/JS gzip 体积、内存、交互帧率、键盘纹理按 devicePixelRatio 缩放
- [ ] 无障碍/键盘操作底线检查
- [ ] 输出 Web 路线决策：统一 GPUI vs React 壳 + core/render WASM 位图（附测试数据与阻塞清单）

### 0.5.2 Android（GPUI 嵌入宿主，条件性验证，暂时不要做）

- [ ] 调研并验证 `gpui-kit 1.1.0` 与 `gpui-mobile`/`gpui-pre-mobile` 的版本对齐与依赖解析（避免双 `gpui-pre` 版本冲突）
- [ ] 搭建最小 Android Activity/View 嵌入 GPUI root view 原型（生命周期、前后台、配置变化、进程恢复）
- [ ] 原型代表页面：自适应壳、模板选择、表单/配色、YAML 编辑器（软键盘弹出/收起、中文 IME 组合输入、选区/复制粘贴/撤销）、弹窗/菜单/滚动、键盘位图预览
- [ ] 字体：CJK/界面字体随包加载，无方框/错位
- [ ] 共享渲染器纹理在 Android 表面显示正确（DPI/缩放/60fps/内存）
- [ ] 平台能力：SAF 打开/保存、分享/导出、拖放/剪贴板、本地存储、通知
- [ ] 触摸手势、长按、滚动；目标 Android 版本范围真机/模拟器测试
- [ ] 指标：启动时间、内存、APK 体积、崩溃/ANR 风险
- [ ] 无障碍底线检查
- [ ] 输出 Android 路线决策：统一 GPUI 宿主 vs 冻结 `app/`（附测试数据与阻塞清单）

### 0.5.3 决策与抽象

- [ ] 归档两平台 spike 报告与测试数据
- [ ] 若采用统一 GPUI：明确 `PlatformServices` 能力接口（文件/存储/剪贴板/通知/字体/资源/下载等）与各端实现清单
- [ ] 更新 `docs/refactor-plan.md` / TODO 中的 Web/Android 路线结论

---

## 阶段 1：版本管理 + 配置核心增强

### 1.1 Workspace 与基础

- [x] 规划并创建 workspace crate 结构：`xime-versions`、`xime-config-core`、`xime-keyboard-core`、`xime-keyboard-render`、`xime-keyboard-gpui`、`xime-layouts`、`xime-device-link`、`apps/cli`、`apps/desktop`
- [x] 保持现有 `xime-config-core` JNI / WASM 绑定与 API 兼容回归通过
- [x] 建立基础 CI：`cargo test`、clippy/fmt、wasm 目标编译检查

### 1.2 `xime-versions` 版本目录与能力集

- [x] 设计版本目录数据格式（版本条目：版本号 / commit / 发布日期 / config_version / 基座引用与哈希 / 变更摘要）
- [x] 设计特性条目数据格式（id / 名称 / 分类 / 引入版本 / 变更与废弃 / 配置路径模式 / section / 预览状态 / 源码定位）
- [x] 实现版本目录加载与校验（引用完整性、版本排序、最新标记）
- [x] 实现 `CapabilitySet` 计算（给定目标版本 → 支持特性集合 / 支持配置路径集合 / 降级列表）
- [x] 实现未知/中间版本回退规则（取不高于目标的最近快照 + 近似提示）
- [x] 导入阶段 0 的版本/特性矩阵数据到 `crates/xime-versions`
- [x] 实现「基座字段 → Feature 或 always」全覆盖检查
- [x] 实现上游差异检查脚本（Xime 新标签 / `xime.yaml` / 关键代码变化 → 候选差异报告）
- [x] 记录版本数据包（后续远程更新）格式与校验预留设计

### 1.3 配置核心（`xime-config-core`）

- [x] 管理基座快照（最新内置 + 常用历史版本；来源 / 哈希 / 许可元数据）
- [x] 按目标版本选择基座快照
- [x] 实现合并规则：标量 / 映射逐字段覆盖，未写回退基座
- [x] 实现合并规则：列表整段替换（`layout.rows` / 面板 `layout` / t9 `layout` / `side_symbols` / `base_urls` 等）；**`schemas` 并集追加**（含 `correction.schemas` / `fuzzy_pinyin.schemas`）
- [x] 实现 `keyboard.actions` 预设解析与 `{ use: 名称 }` 引用展开、未知预设告警
- [x] 实现 section `type`（full/t9/stroke/handwriting/columns）与缺省段名推断、任意自定义 section、多 T9/笔画变体
- [x] 实现按键合并：普通覆盖 vs 仅外观覆盖（保留原点按 / 长按 / 滑动；T9/笔画配色同理）
- [x] 实现行解析：数组行 / 对象行（keys / align / width）/ 标量行 / 合并键组（含默认手势规则）/ `columns` / `row_align` / 最大 5 行与缺行补齐规则
- [x] 实现手势解析：7 槽位、字符串简写默认动作、`long_press {display?, values≤10}` + 直写单动作兼容、`display`/`bubble` 独立、`label` 数组、`@` 图标、`icon`、`width<=0` 忽略、双击仅 shift
- [x] 实现完整 `action` / `command` 注册表与未知动作/命令降级告警
- [x] 实现面板/T9/笔画/手写的 Resolved 模型（columns/full 布局、功能键 id、side_symbols、按键级外观作用范围）
- [x] 实现 CLI 基础（`apps/cli`）：`help/commands --json`、JSON 信封、退出码、错误结构（code/message/path/hint）、stdin/stdout/`--dry-run`/原子写
- [x] 实现 CLI `project`（init/import/info/set-version）、`yaml`（get/set/remove/apply/describe/resolve/validate/compat/diff/schema/actions）、`version`（list/show/features/matrix）
- [x] 实现 CLI ops 批量格式（set/remove/add/insert/replace/rename）与 `--atomic`、可定位错误、AI 典型工作流集成测试
- [x] CLI 自描述输出完整（help/commands/schema/actions/version features JSON）并可被 AI 稳定解析
  - 审查修正（第二批）：`tools completions bash|zsh|fish` 自描述注册。
  - 审查修正：`get_field_descriptors` 49 → **175 条**（补 keyboard.background/key.alpha·rim·覆盖/tablet、section 级 `{section}` 模板与 `{key}` 手势/外观、actions 预设、三种方案 BackgroundConfig、PC style 字段、correction/fuzzy）；`yaml describe` 支持 `{id}/{section}/{key}/{name}` 占位匹配；`yaml schema --section` 过滤；`yaml validate --json` 失败也带 `data.errors`（此前丢失）。
- [x] 实现颜色解析与派生规则（`0xAARRGGBB`、`_dark`、`accent/primary/special/key/keyboard`、选中态、对比文字色、alpha 上限语义）
- [x] 实现 Resolved 强类型模型（metadata / style / color_schemes / keyboard 各段）
- [x] Resolved 模型输出 `unsupported_fields` 与版本兼容信息
- [x] 整合/补齐校验器：颜色、布局、手势、资源引用、版本字段、版本兼容级别（错误 / 警告 / 提示）
  - 审查修正（第二批）：`yaml validate` 输出带 `resources`（工程目录：missing/unreferenced/invalid/totalBytes，基于 `xime_layouts::check_resources`）与 `compat`（unsupported/appVersion/needsXly，基于 `compat_report`）。
  - 审查修正：动作/命令常量统一 re-export `gesture.rs`（补齐 cursor_*/tab/cycle_schema/select_candidate 与 command emoji/symbol）；`keyboard.key.alpha/alpha_dark/rim/各键盘覆盖/*_tablet`、`keyboard.background`、`common_symbols`/自定义段/对象行/面板 left·right、`side_symbols`、`correction/fuzzy_pinyin.schemas`、按键外观/声音字段均纳入校验；基座校验 0 误报（此前 6 条 unknown）。`yaml validate` JSON 已带 `resources` 与 `compat`（见上条）。
- [x] 实现导出兼容报告（不支持的字段 / 资源要求 / `metadata.app_version` 建议 / 是否需 `.xly`）
- [x] 实现「按目标版本清理不支持字段」导出选项
- [x] 保证未知字段保留、字段顺序保留、`y`/`n` 字符串与 YAML 1.2 / kaml 兼容

### 1.4 阶段 1 测试与验收

- [x] fixtures 解析往返回归（全部模板 + config_examples + 基座）
- [x] 合并结果回归测试（含按键仅外观覆盖、列表替换、行解析）
- [x] Resolved JSON golden 测试
- [x] 版本能力门控矩阵测试（多版本切换、未知版本近似）
- [x] 版本目录一致性测试（字段全覆盖、引用有效）
- [x] 导出兼容报告测试（旧版本不支持字段）
- [x] Xime 关键 quirk 测试用例覆盖
- [x] 阶段 1 验收通过

---

## 阶段 2：键盘核心 MVP（P0）

### 2.1 Scene IR 与基础

- [x] 完成 `KeyboardScene` IR 版本化 schema（Group / Clip / RoundedRect / Text / Icon / Image / Bubble / Overlay）—— `ir.rs`，`schema_version = 1`；Group 增 transform（动画）、Text 增 vertical 基线锚点；图标 id 清单定稿（scene-ir.md §3）
- [x] 定义单位（dp）、坐标系、图层 z-order、缩放约定 —— `docs/scene-ir.md` §2
- [x] 定义语义元数据（key_id / section / 命中矩形 / 手势分区 / 可编辑配置 JSON Pointer）—— `KeyMeta` / `HitRegion` / `HitSlot`
- [x] 定义交互帧结构与语义树（key 状态 pressed/active/shift/caps、overlay 气泡/长按列表/滑动提示、预览输出文本/候选、动画参数）—— `interaction.rs`（状态机本体 2.3）
- [x] 定义文本排版契约（字号、字重、颜色、对齐、最大宽、行数、省略、基线锚点）—— `TextNode` + `docs/scene-ir.md` §7
- [x] 确认共享渲染器依赖与版本（`tiny-skia` 0.11、`cosmic-text` 0.19、`image` 0.25、`fontdb` 0.23、`swash` 0.2；cosmic-text 内含 harfrust 免直依赖 rustybuzz）并验证 wasm 目标可编译 —— `xime-keyboard-render` `text.rs`（FontStore/TextParams 骨架）
- [x] 实现场景序列化与确定性哈希（同一输入字节级一致）—— `content_hash` + `tests/golden/scene_v1.json` 黄金测试（`XIMECGEN_BLESS`）
- [x] 实现 Scene 分层（background / keys / overlays / candidateBar）、稳定节点 ID 与内容哈希 —— `LayerId` / `NodePath`（`keys/2/1` 式稳定 ID）/ `layer_hashes` / `Node::content_hash`
- [x] 实现场景差值/失效范围输出（编辑路径 → 受影响层/节点，供实时预览缓存）—— `diff.rs` `SceneDiff`（changed_layers / changed_nodes / changed_keys / context / target_version）；配置路径映射表留 2.5
- [x] 实现预览上下文模型（设备档 / 宽高 / 安全区 / 密度 / 明暗 / 语言 / 面板 / Shift / 候选栏）—— `PreviewContext` + `SafeArea` / `CandidateBar` / `fonts` 资源表 / `scheme`；场景带 `target_version`
- [ ] 支持旧版文档对照：`keyboard-config.html` 的旧 schema 字段识别/迁移提示（`'`→`comma`、长按数组、3 行 rows 等）—— 随 2.2 布局实现时补

### 2.2 布局与视觉（P0）

> 实现落点：`xime-keyboard-core::layout`（`mod` 调度 / `palette` 配色 / `geometry` 常量规则 /
> `rows` 全键盘+行面板 / `columns` 数字面板 / `t9` / `stroke` / `handwriting` / `candidate`），
> 场景构建测试 `tests/scene_build_test.rs`（12 项）。

- [x] 实现键盘整体区域推导（高度、内边距、安全区、底部圆角、背景）—— `build_scene` stage + 背景层
- [x] 实现行/键几何算法：`layout.rows`、`columns`、`row_align` uniform/stretch、行宽 `width` —— `rows.rs` + `geometry.rs`
- [x] 实现键宽权重与功能键默认宽度、合并键组、标量行 —— `function_key_default_width` / `t9_key_weight` / `RowKey.parts`
- [x] 实现键间距（`spacing_x/y`、各键盘覆盖、`*_tablet` 覆盖）—— `LayoutCtx::spacing_for`（平板整体替换、qwerty 平板 4/6 怪癖）
- [x] 实现键圆角与各键盘覆盖、平板圆角规则 —— `key_corner` / `corner_radius_for`
- [x] 实现键帽/功能键/软功能键分类配色与按键级外观覆盖 —— `palette.key_style`（token/自动对比/暗色 bg_dark）
- [x] 实现 `button_layout: standard / compact` —— `rows.rs` compact（左上角标布局）
- [x] 实现主文案 / 上滑 / 下滑提示 / 图标 / 多行 label / 截断规则 —— `rows.rs` 提示三档 + `builtin_icon`
- [x] 实现字号选择规则（含长度兜底、面板功能键 14sp 等 Xime 行为）—— `content_scale` + 各 builder 字号档
- [x] 实现配色方案解析（light/dark、`style.color_scheme` 字符串或 `{light,dark}`、`color_schemes` 全部字段与派生）—— `palette::resolve_palette`
- [x] 实现三种方案背景：`keyboard_background` / `key_background` / `candidate_bar_background`（solid / gradient 多色标与角度 / image + fit + src_dark + overlay_alpha(_dark)）；`keyboard.background`（alpha/alpha_dark/blur_radius/corner_radius）独立配置 —— `bg_fill` + `build_background`
- [x] 实现候选栏基础样式（高度 / 配色 / 候选与选中态 / `candidate_selected_*` / 静态示例内容）—— `candidate.rs`（44dp/19sp/选中 accent20 圆角 5）
- [x] 实现 26 键中文 / 英文手机竖屏（P0）；`qwerty_14/17/18` 合并键布局与自定义全键盘段 —— `default_qwerty_rows` + ascii→qwerty_en 切换
- [x] 实现自定义全键盘段功能键与数字行（`"1"~"0"`、5 行布局、合并键 `[[q,w]]`）；`button_layout` 全键盘段继承规则
- [x] 实现数字面板 `number`（columns 三列：left 键柱/rows/right、固定列宽、功能键 id、back 图标/位置记忆、enter/delete 动作覆盖）与常用符号面板 `common_symbols`（full 行布局、中文形态/半角例外、`symbol` 键名怪癖）—— `columns.rs`（键柱 parts 展开、首尾圆角）
- [x] 实现 T9 九键完整布局（三列 layout、数字/功能/自定义键、side_symbols、内置键面/长按/上滑默认、按键级背景/文字色、无按键圆角/无 button_layout）—— `t9.rs`（数字角标 9sp、enter weight 2）
- [x] 实现笔画 keyboard.stroke（标签 id/locale 差异、side_symbols、默认手势、按键级配色）与手写 keyboard.handwriting（标点列/底栏 id、完整按键外观）—— `stroke.rs` / `handwriting.rs`（chrome 平板 ×1.35）
- [x] 实现平板基础段（`qwerty_tablet` / `qwerty_en_tablet` / `number_tablet` / `common_symbols_tablet`）—— `select_section` 整段替换
- [x] 实现手势气泡与长按列表呈现规则（内容/多项高度/`display: key/bubble/both`/`bubble: false`）—— `interaction::machine`（单项无气泡直接执行；多项弹列表）
- [x] 实现气泡 overlay 锚点定位（键上方、越界夹取/换向）与选中项高亮/拖动选择布局 —— `machine.rs bubble_body`（夹屏幕 4dp/顶部翻下方/等分选中）
- [x] 实现 overlay 透明精灵的分层渲染（基线纹理不含气泡；气泡/按压/滑动提示按状态生成）—— 2.4：`render_scene_with(scene, frame)` 基线 + `frame.overlays` 分层追加（气泡/按压为 IR 节点，基线纹理不含）
- [x] 实现背景与键帽透明度的 `alpha` / `alpha_dark` 语义（只压低不抬高、暗色补偿）—— `glass_key_alpha`
- [x] 实现动作/命令的预览行为（含 switch_route、cycle_schema、select_candidate、clear_all/undo_clear、repeat_space 等）与 `keyboard.actions` 预设 —— `machine::run_action`（27 动作 + 9 命令闭集）
  - 审查修正：`line_end` 从 `i32::MIN` 改 `i32::MAX`；`commit_literal_digit` 按 commit 上屏。
- [ ] 编辑器类动作预览（`select_all/copy/cut/paste/undo/redo/repeat`）在模拟态的输出效果 —— 当前 `run_action` 兜底无操作；`cycle_schema` 仅发命令由宿主显示。
- [x] 实现版本能力门控：目标版本不支持的特性按该版本行为降级/忽略；旧 schema（v2.x）字段迁移/警告 —— `ResolvedConfig::supports`（能力快照）+ `layout::gated_section`（不支持段回退 qwerty）；`gating_test.rs`（5 项）

### 2.3 交互状态机（P0）

> 实现落点：`xime-keyboard-core::interaction`（契约 `mod.rs` + 状态机 `machine.rs`），
> 测试 `tests/interaction_test.rs`（11 项）。

- [x] 定义预览输入事件模型（PointerDown / Move / Up / Cancel / 时间推进）—— 2.1 契约 + `machine::handle`
- [x] 实现点按选中/高亮/按压态 —— `on_down` 按压态 + press overlay 高亮
- [x] 实现长按气泡（`long_press.values` 列表、`display: key/bubble/both`、`bubble: false`）与长按计时器 —— `fire_long_press`（400ms/5dp/单项直执）
- [x] 实现气泡列表项拖动选择/松开提交/取消清理，并与预览输出区联动 —— `on_move` 选中 + `on_up` 提交 + `apply_side_effects`
- [x] 实现双击（`double_tap`）—— 300ms 窗口 + shift 锁定
- [x] 实现四向滑动阈值与手势提示显示规则 —— 50/15/30dp、0.3× 气泡阈值、±1.1 主导判定
- [x] 实现 Shift 状态机（单击 / 双击锁定 / 状态展示）—— ShiftSingle/ShiftCaps + Active 视觉
- [x] 实现中英切换 / ascii 状态预览 —— ToggleAscii + 帧回读
- [x] 实现面板切换（`mode_change` 记忆 vs `mode_change_number` / `mode_change_common_symbol`）—— `PanelTarget` 记忆
- [x] 实现删除预览命令（长按重复 / 上滑清空 / 下滑撤回 / 左右滑）—— 内置变体 + 绑定优先
- [x] 实现编辑态与模拟态切换语义（避免点击即编辑冲突）—— `PreviewMode::Static/Select/Interactive`
- [x] 实现动画参数输出（按压缩放 / 气泡淡入等，渲染器执行）—— `AnimSpec`（按压 100ms/0.96、气泡 150ms）
- [x] 实现交互动作命令输出（仅预览反馈，不接真实 IME）—— `Command` 16 变体

### 2.4 共享渲染器（`xime-keyboard-render`）与对齐测试

> 实现落点：`xime-keyboard-render`（`lib` 渲染器/黄金入口 / `text` cosmic-text 字体栈 /
> `icons` 13 内置矢量 / `blur` 可分离 box blur / `cache` 图片缓存+防穿越），
> 黄金测试 `tests/render_golden_test.rs`（6 项）+ `tests/golden/*.png`；
> CLI `preview scene/render/hitmap` 于 `apps/cli/src/preview_cmds.rs`。
> 合成约定：tiny-skia 0.11 无 `Pixmap::draw` → premultiplied source-over 手工合成；
> 文本 `SwashCache::with_pixels` 逐像素回调；空字体库跳过文本（cosmic-text panic 防护）。

- [x] 实现 `KeyboardScene` 光栅化到 RGBA 位图（`tiny-skia`：圆角、渐变、图片、裁剪、透明度、rim、阴影模糊）—— `lib.rs` Renderer（Group transform 累积 / Clip 临时 pixmap / 硬边阴影先画）
- [x] 实现共享文本栈（`cosmic-text`/`fontdb`/`swash`：字体加载、整形、断行、省略、字形光栅化与缓存）—— `text.rs`（0.19 内含 harfrust，免直依赖 rustybuzz；`shape_metrics` 度量入口）
- [x] 实现图标与资源图片绘制（内置矢量图标路径、`themes/` 背景图）—— `icons.rs`（24×24 设计空间，even-odd 挖空）+ `cache.rs`（注入/懒加载/missing 记录）
- [x] 实现渐变绘制（线性/径向、多色标、角度、`colors_dark`、兜底色）—— `fill_gradient` 遮罩法（IR 仅线性：angle+stops；`colors_dark` 由布局层选择）
- [x] 实现模糊效果（可分离高斯/多次 box blur：键帽阴影、气泡投影、背景 `blur_radius`）—— `blur.rs`（滑窗记账修正版，3 遍逼近高斯）
  - 审查修正：`keyboard.background.blur_radius` 已接入背景节点（此前 `blur_radius: None` 永远走不到 `box_blur`）；键帽阴影按 Xime 规格是**硬边投影**（theme-color-rules §4），不做模糊。
- [x] 实现玻璃/背景模糊分层合成（模拟 backdrop 内容 + 模糊层 + 半透明底板/键帽 + `rim` 高光边 + 透明度/混合模式）
  - 审查：玻璃态判定改按规格 `key.alpha < 100 || key.alpha_dark < 100`；真 backdrop 跨窗模糊仍为预览近似（文档已记）。—— rim 0.85dp 顶/底白近似 + blur 区域 clone→blur→composite；真 backdrop 跨窗模糊为预览近似（theme-color-rules §4 已记）
- [x] 实现图片背景绘制（cover / contain / fill / fit_width / fit_height / none、裁剪、遮罩）—— `fill_image`（fit 计算 + 圆角遮罩 alpha 相乘）
- [x] 实现层合成、裁剪、遮罩与混合模式—— background→candidate_bar→keys→overlays 层序 + frame.overlays；`composite` premultiplied source-over
- [x] 实现逻辑 dp → 设备像素 scale 渲染与输出约定—— `context.scale`（px = (dp×s+o)×scale，x/y 独立偏移映射）
- [x] 实现静态层缓存与交互层（按压/气泡）脏矩形重绘—— `RenderCache` 层级缓存（未变层复用）+ `frame.overlays` 分层追加 + overlay 按节点包围盒脏区裁剪（`render_overlay_region`）；单键 sub-rect 缓存未做（见 4.2）
- [x] 建立 PNG 黄金快照流水线（版本化，变更需说明）—— `render_golden_test.rs`（qwerty 明/暗 + hitmap 基线；`XIMECGEN_BLESS=1`；确定性/落墨/性能测试）
- [x] 明确 SVG 不参与预览/黄金基线；如需可选调试输出仅通过 feature 开关（无滤镜场景）—— PNG only（`docs/scene-ir.md` §8 约定 + 渲染器无 SVG 代码）
- [x] 验证所有纳入平台（桌面/Web；Android 视 spike 结论）不重复实现键盘绘制，仅显示共享渲染器输出—— 约定建立（`render_scene_with` 唯一像素来源；GPUI/Web 接线阶段 3 验证）
- [ ] 建立真机/模拟器参考截图对比流程（固定 AVD、固定候选内容、键盘区域对比）—— 阶段 5 parity
- [ ] 对比指标与阈值/豁免文档化（几何/颜色断言 + 像素差异率 + 差异热图）—— 阶段 5 parity
- [ ] 完成 P0 全部模板在手机竖屏 / 平板 / 明暗 / 中英 / 面板下的对比与评审—— 阶段 5 parity
- [ ] 修复 P0 差异并回流黄金测试—— 随 parity（首批已修：键面/滑动提示只取显式 label——`KeyAction::hint_text`，delete「cl」泄漏与 mode_change「?123」）
- [x] 性能基线：360dp 宽 26 键场景构建 < 2ms（开发机，debug 放宽）—— `build_perf_budget`（release 2ms / debug 25ms 防回归）
- [x] 实现 CLI `preview render/scene/hitmap`（设备/明暗/section/scale/交互状态参数、PNG + `--meta` JSON，不依赖 GPUI）—— `preview_cmds.rs`（`--meta` 场景/层哈希+键数；字体 `--font`/assets 扫描；`preview_scene_render_hitmap` 测试）

### 2.5 实时预览基础（增量与缓存）

> 实现落点：`xime-keyboard-core::invalidation`（路径→失效范围映射，10 测试）、
> `xime-keyboard-render::render_cache`（`RenderCache` 层级缓存 + `RevisionGate` 单飞）、
> `xime-keyboard-render::text`（`ShapeCache` 整形缓存 + 字体纪元失效）、
> 测试 `tests/preview_perf_test.rs`（缓存行为 + 性能三档基准）。

- [x] 实现配置路径 → 失效范围映射表（单键文案/手势、配色、布局/尺寸/字体、背景、交互 overlay）—— `invalidation::scopes_for_pointers`（InvalidScope 六档：Key/Palette/Layout/Background/Interaction/Context，Full 吸收其余）
- [x] 实现渲染缓存 keyed by（节点哈希 + 尺寸 + scale + 字体集），未变层/节点直接复用—— `RenderCache`（层粒度 4 键有界：section/层内容哈希/尺寸/scale/字体纪元；节点级留阶段 3 按实测决定）
- [x] 实现字形/文本 shaping 缓存与字形 atlas、纹理缓存 LRU 上限—— `ShapeCache`（cosmic-text CacheKey 子像素分箱 + 纪元整体失效 + **真 LRU** 512 条驱逐；文本原点整数对齐后缓存相对坐标 blit）；字形 atlas 走 swash 内部缓存（>4096 整清）
- [x] 实现 revision 单飞：只保留最新任务，过期结果丢弃/取消—— `RevisionGate::submit/next`（过期 revision 直接丢弃）
- [x] 实现 overlay 动画状态参数输出（按压/气泡/滑动时间曲线），不整帧重光栅化—— `AnimSpec`（2.3）+ `frame.overlays` 分层（基线层缓存复用，overlay 层重绘）
- [x] 编写实时预览性能基准（单键编辑/主题切换/布局修改/拖动取色）并达标（单键 ≤ 50ms、主题 ≤ 100ms、布局 ≤ 200ms）—— `preview_perf_test.rs`（拖动取色随宿主阶段）；debug 按 5× 放宽防回归（实测 debug 154/416/341ms）
- [x] 阶段 2 验收通过—— IR/布局/状态机/渲染器/预览基础全链路（四连回归 + 黄金基线 + 性能预算）

---

## 阶段 3：模板库、直接导入与布局包

### 3.1 模板库（`xime-layouts`）

> 实现落点（第一批）：`fixtures/xime-layouts/` 快照（80 文件 + MANIFEST sha256 +
> SOURCE.json 来源 commit）；`xime-layouts`（`lib` 模板模型/`.xly` 白名单 +
> `builtin` include_dir 内嵌索引/静态元数据表/清单校验）；CLI `template list/show/use`
> 于 `apps/cli/src/template_cmds.rs`；测试 `tests/builtin_test.rs`（6 项）
> + `apps/cli/tests/template_cli_test.rs`（6 项）。

- [x] 内置 `Xime-layouts` 快照（15 个模板，记录来源 commit 与 GPL-3.0 归属）—— commit 2e7b31c；MANIFEST 全量 sha256 校验测试（2026-12-25 同步至 `fde26dc` 工作区：18 模板，新增 christmas/newyear/pixel）
- [x] 模板模型（id / 标题描述 / 风格标签 / 主色 / 覆盖范围 / 来源 / 预览图 / 配置 / 资源目录 / 兼容版本 / 所需特性）—— `Template`（覆盖范围从 `keyboard.*` 段推导、纯样式模板 `*`；所需特性经 `yaml compat` 能力判定，如 piano sound 键 × 3.7.2 → unsupported 168）
- [x] 内置模板索引与离线加载—— `include_dir!` 内嵌（桌面/Web 离线可用）+ 静态元数据表（上游 README 表）+ `builtin_library()` 单例
- [x] 兼容现有 `index.ximei.me/layouts/index.yaml` 远端索引 —— `xime-layouts::remote`（RemoteIndex/RemoteLayout/RemoteVersion/RemoteDownload 模型 + parse；真实索引样本 fixture 21 条，`remote_test.rs` 4 项）+ CLI `template sync --index <url|path>`（报告 + builtin/remoteOnly 标记 + 兼容判定）
- [x] 支持 `Xime-layouts` GitHub Release 的 `.yaml` / `.xly` 附件 —— `template sync --download <id> --dir <path>`（当前版本附件 .xly/.zip/.yaml → ureq 拉取 → sha256 校验 → `import run_bytes` 入工程；网络门控测试 `XIMECGEN_REMOTE_TEST=1`，代理走 `https_proxy` 环境变量）
- [x] 模板详情展示兼容 Xime 版本（需 ≥ x.y.z）与所需特性 —— `template show`（min_app_version 从 `metadata.app_version` 推导 + 兼容判定 + 降级提示；特性经 compat）
- [x] 按目标版本过滤/标记模板兼容性，支持「切换目标版本」/「按当前版本降级预览」—— `template list --target` 兼容标记 / `show --target` / `use --target`（桌面端切换 UI 随阶段 4）
- [x] 从模板派生「我的布局」工作副本（配置 + 资源）—— `template use`（配置原样拷入 + 白名单资源去 id 前缀拷入 + `project.toml.template` 记录来源）
- [x] 重置为模板 / 另存为新模板 —— `project reset-template <dir> --yes`（恢复 project.toml 记录的模板配置+资源；多余资源走 resource remove）+ `template save-as <id> <dir>`（本地 store：`$XIMECGEN_TEMPLATES` > XDG > `~/.local/share/ximecgen/templates`；custom + 资源 + template.json 派生记录）；`template list` 并入本地条目（source=local）、`resolve_files` 内置优先/本地回退

### 3.2 直接导入 `.yaml` / `.xly`

> 实现落点（第一批）：`xime-layouts::xly`（`export_xly`/`unpack_xly` 安全解包 +
> 目录扩展名白名单 + `XlyLimits` 炸弹/总量防护）；CLI `export --format yaml|xly --force`
> 与顶层 `import`（`import_cmds.rs`）；测试 `crates/xime-layouts/tests/xly_test.rs`（9 项）
> + `apps/cli/tests/export_import_test.rs`（5 项）。桌面拖放随阶段 4。

- [x] 支持打开/拖入 `.yaml`（按自定义覆盖层与目标版本基座合并）进入编辑—— CLI `import <file.yaml> [dir] --target`（覆盖层合并既有 merge/resolve；桌面拖放随阶段 4）
- [x] 支持打开/拖入 `.xly` 安全解包为工程目录（`xime.custom.yaml` + 资源）—— `import <file.xly>`（PK 魔数嗅探 + `unpack_xly`：路径/扩展名/符号链接/条目数/总量/压缩比全挡，被拒条目报告不中断）
- [x] 统一到工作副本模型（配置 + 资源 + 目标版本）—— `.ximecgen/project.toml` + custom + 白名单资源（与 `template use` 同一模型）
- [x] 导出 `.yaml` 单文件—— 既有 `export`（规范化）+ `--format yaml`
- [x] 导出 `.xly`（根级 `xime.custom.yaml` + 白名单 `sounds/ themes/ fonts/`，不含预览图）—— `export --format xly -o out.xly`
- [x] 含自定义资源的工程强制/提示导出 `.xly`—— 单文件导出含资源 → `needs-xly` 拦截（exit 1 + hint），`--force` 放行
- [x] 导出规范化（不保留注释）—— yaml/xly 两格式统一规范化后输出（计划 §3.3.2/§3.3.4）

### 3.3 资源管理与安全

> 实现落点（第二批）：`xime-layouts::assets`（AssetEntry/AssetKind/ResourceRef/
> ResourceReport + `scan_assets`/`collect_refs`/`check_resources`）；CLI `resource
> list/add/remove` 于 `apps/cli/src/resource_cmds.rs`；测试
> `apps/cli/tests/resource_cli_test.rs`（5 项）。

- [x] 资源模型与清单（`themes/` / `fonts/` / `sounds/` 等）—— `AssetEntry`（path/kind/bytes）+ `scan_assets` 白名单目录递归扫描（工程相对路径排序）
- [x] 工程内资源管理：导入 / 替换 / 删除 / 预览即时生效 —— `resource add`（文件/目录/zip/xly 资源包；扩展名推断目标目录或 `--as` 显式；`--dry-run`）/ `resource remove`（`--yes` 确认）；预览即时生效随桌面阶段 4（资源变更 → 预览失效重算）
- [x] 资源包导入（目录 / 压缩包）—— `resource add`（xly/zip 安全解包白名单落位 + 目录递归 + 单文件；路径穿越/非白名单/未知扩展名拒绝报告）
- [x] 资源引用校验（存在性 / 路径范围 / 类型 / 体积，缺失明确提示）—— `check_resources`：配置引用收集（`keys.<id>.sound` 内置名过滤 / `keyboard.fonts.*` 路径判定 / `background {type: image, src}`）→ missing/unreferenced/invalid（绝对/穿越/非白名单）+ total_bytes；piano 33 资源 169 引用零缺失闭环测试
- [x] `.xly` / 资源包安全校验：拒绝绝对路径、`..`、符号链接、超限大小、压缩炸弹—— `xly::unpack_xly`（`validate_xly_entry` 路径 + `unix_mode` 符号链接 + `XlyLimits` 条目数/总量/压缩比 + 流式截断防撒谎尺寸；`xly_test.rs` 恶意用例）
- [x] 资源白名单目录与扩展名校验—— `XLY_ASSET_DIRS`（sounds/themes/fonts）+ `asset_ext_allowed` 按目录扩展名白名单
- [x] 另存为可分享的 `.xly` 布局包 / 模板—— 工程 → `export --format xly`（模板另存随 3.1 重置/另存批次）

### 3.4 CLI 与测试

> 实现落点（第二批）：`snapshot_cmds.rs`（layouts/xime 快照 diff+sync）+
> `template_cmds.rs`（sync/save-as/--all）+ `resource_cmds.rs` + `project_cmds.rs`
> （reset-template）；测试 `tests/{remote,snapshot_cli,resource_cli,template_remote,
> template_roundtrip,cli_e2e}_test.rs` 共 21 项；索引样本
> `tests/fixtures/remote-index-sample.yaml`；release `.github/workflows/cli-release.yml`。

- [x] CLI：`validate`
- [x] CLI：`export`
- [x] CLI：`snapshot` —— `snapshot layouts`（fixtures/xime-layouts ↔ xime-layouts 仓库；sha256 文件级 diff + 模板级状态 + `--sync` 重拷 + MANIFEST.json 重生成；排除 previews/scripts/.DS_Store；`snapshot_cli_test.rs` 2 项）
- [x] CLI：基座同步差异检查 —— `snapshot xime`（base/xime.yaml + config_examples diff；`--sync` 拷贝 + SOURCE.json sha256/synced_at/commit 更新且保留其余字段；`snapshot_cli_test.rs` 1 项）
- [x] CLI：批量准备 fixtures —— `template use --all <root>`（全部内置模板批量派生到 `<root>/<id>/`，含兼容标记）+ `template_roundtrip_test.rs` 全遍历（15 模板 use→export→import→resolve 等价 + 资源模板 xly 往返资源字节一致）
- [x] CLI：`template list/show/use/sync/save-as`、`resource list/add/remove`、`project reset-template`（均支持 `--json`）—— `template_cli_test.rs` 6 项 + `template_remote_test.rs` 4 项 + `resource_cli_test.rs` 5 项；selfdesc 同步注册
- [x] CLI：`export/import/bundle`（yaml/xly、安全校验、`--force`、`--json`）—— `export --format yaml|xly --force` + `import`（`export_import_test.rs` 5 项）；**审查修正（2026-12 第二批）**：`bundle <dir> --out <dir|.xly>` 已实现（目录→各 `<id>.xly`+manifest.json；文件→单 zip `manifest.json`+`<id>/...`，`xime_layouts::export_bundle`）；`tools completions`、`project format/save` 同批补齐
- [x] CLI：无 GUI Linux CI 闭环测试（模板→apply 修改→validate→preview render PNG→export xly）—— `cli_e2e_test.rs`（2 项：全链路 apply→validate→render PNG 魔数→export xly→import --target→resolve 等价 + sound 修改保留；资源缺失报告）；随 `test.yml` Linux `cargo test --workspace` 执行
- [x] CLI：release 附带各平台二进制与安装说明 —— `.github/workflows/cli-release.yml`（tag `cli-v*`/手动；macOS arm64/x64 + Linux + Windows matrix → tar.gz/zip + SHA256SUMS + INSTALL.md 并入 release body）
- [x] 15 个模板逐个导入 → 解析 → 导出 → 再导入语义等价测试 —— 解析半边（`builtin_test.rs::all_templates_resolve_with_base`）+ 全遍历闭环（`template_roundtrip_test.rs::all_templates_yaml_roundtrip`：15 模板 use→export yaml 规范化→import→resolve Value 等价；`asset_templates_xly_roundtrip`：资源模板 xly 往返资源路径+sha256 清单一致）
- [x] piano `.xly` 往返测试（`sounds/piano/*.ogg` 完整保留且不混入 `.yaml`）—— `piano_xly_roundtrip`（模板派生 → export xly → import → ogg 字节一致 + custom 规范化语义一致 + resolve 闭环）
- [x] 恶意 zip 用例全部拒绝 —— `xly_test.rs`：非白名单路径/坏扩展名/符号链接/压缩炸弹/总量超限/单资源超限/非 zip
- [x] 阶段 3 验收通过 —— 15 模板全遍历往返等价（yaml+xly）；piano 33 资源 .xly 往返字节一致；恶意 zip 全拒；`template`/`resource`/`export`/`import`/`snapshot`/`reset-template` 全 `--json` 闭环（selfdesc 注册）；无 GUI 全链路（use→apply→validate→preview PNG→export xly→import→resolve）；远端索引兼容 + Release 附件 sha256 下载；四连回归 269 passed / 40 套件 + wasm ✅

---

## 阶段 4：桌面应用 MVP（GPUI Kit 1.1.0）

### 4.1 应用骨架与布局

- [x] 搭建 `apps/desktop`（gpui-kit 1.1.0）与工作区结构 —— 已挂入 workspace members；`Workspace` 根实体 + 三栏壳（顶栏/左栏模板列表/预览舞台占位/检查器页签/状态栏）编译通过；API 要点：`Theme::global(cx).colors`、`gpui_kit::base::StyledExt`、滚动用 `component::scroll::ScrollableElement::overflow_y_scrollbar`
- [x] 实现应用壳：三栏工作台（左栏页签/中栏预览舞台/右栏检查器）+ 顶栏 + 底部状态栏；面板可折叠/可拖宽并记忆状态 —— 4.1b：`h_resizable` 三栏（拖宽范围限制 + 折叠 + keyed state 记忆）；状态栏已有保存状态/校验计数/目标版本/模板数（点击跳转、预览设备、dev 耗时随 4.2/4.3 补）
- [x] 实现顶栏：项目名/未保存标记、新建/打开/保存/另存、导入/导出、目标版本选择器、撤销重做、命令面板、设置；macOS 原生菜单与 Windows/Linux 菜单/快捷键 —— 4.1b 做了工程名/新建/打开/保存/另存（原生目录对话框）+ 目标版本 Select；**macOS 外壳批次**：`TitleBar` 组件（原生交通灯 + 文档标题 + 未保存 ●）、动作进原生菜单栏（`menu.rs`：文件/视图 9 动作 + ⌘N/⌘O/⌘S/⇧⌘S/⌘Q，`Action` derive + `bind_keys` + `AppContext::on_action` 全局监听，⌘N 已实测弹目录对话框）、左/右栏 Segmented 页签（`TabBar::segmented`）、左右栏 sidebar 底色、舞台工具条（静态/选择/模拟 Segmented）；**4.1c**：文件菜单加「模板库…」（⌘⇧T，回启动屏）+ 根 `FocusHandle`（track_focus + 初始 focus——keymap 在无聚焦输入时的派发起点）；**4.1d**：导入/导出菜单（⌘I 导入 `.yaml`/`.xly` 嗅探分流——xly 安全解包：有工程就地落盘、无工程选解包目录；⌘E 导出规范化 YAML / ⌘⇧E 导出 `.xly` 带白名单资源）+ 编辑菜单撤销重做（⌘Z/⇧⌘Z，custom 文本栈上限 50，打开/新建/导入清栈定界；E2E：菜单栏点撤销 colorful→默认键盘）；**4.1e/4.1f**：命令面板（⌘P，见快捷键条目）+ **设置**（应用菜单「设置…」⌘,——外观 浅色/深色/系统（`Theme::change`/`sync_system_appearance`，系统 = 打开时取窗口外观）+ 基础/等宽字号（`Theme::update`）；改动即生效即持久化 `~/.local/share/ximecgen/settings.json`，启动恢复；对话框三行 Segmented，Esc/点背景/完成关闭；菜单动作 `Settings` 与设置结构 `AppSettings` 同名冲突——动作叫 `Settings`）；**4.1g 收口**：帮助菜单（⌘/ 快捷键 + 关于）、视图菜单版本矩阵、设置补 UI 字行——macOS 全齐；Win/Linux 原生菜单壳随打包批次（4.4）
- [x] 实现左栏页签：模板库（搜索/风格/兼容过滤/卡片/详情）、我的工程（最近/来源/重命名/复制/删除/在文件夹显示）、资源（列表/导入/替换/删除/缺失提示）—— 4.1b 已做：模板列表 + 点击套用；**4.1c**：模板库移**启动屏**（应用入口：卡片网格 + 内嵌预览图解码裁底部键区 `PreviewImage` 显示 + 点模板套用并进工作台；`文件 > 模板库…` 可回）；左栏收「我的工程」（最近列表：点击打开/✕ 移除 + 打开工程…）/「资源」两页签；**4.1d**：启动屏搜索框（`component::input::Input`，匹配 id/标题/描述/tags）+ 风格 chips（12 tag 单选）+ 兼容过滤 chip（目标非 latest 出现）+ 详情覆盖层（大预览/元数据/套用；卡片标题主行 id 次行）；**资源页签**（`check_resources` 报告：列表/导入（扩展名→白名单目录）/✕ 删除/缺失引用红字/未引用计数）；**模板套用统一落成目录工程**——选目录 → `project.toml`+custom+资源（如有）落盘 → 打开（`Template.assets` 快照相对路径 + `file_bytes`；`apply_open` 必进工作台——顺带修「启动屏打开工程不切工作台」bug）；脏 → 确认卡（`PendingAction::Template`）；**4.1e 文件页签**：页签改「文件」——有工程显 IDE 文件树（目录先/字典序、`.DS_Store` 隐藏、展开状态记忆、文件大小、custom 蓝点 + 点击跳检查器「原始 YAML」、点行选中）；无工程保留打开工程 + 最近列表（行改两行制：名字 + `~/相对路径 · Xime 最新`，`shorten_home`）；目录对话框两型（建目录 `prompt_for_new_path` NSSavePanel 输名/浏览 `prompt_for_paths` NSOpenPanel）；**4.1f 工程管理**（树头四按钮）：重命名（新名对话框 → 空目录校验 → `fs::rename` 搬移 + 最近列表同步）/ 副本（`copy_dir_tree` 递归复制跳过 `.DS_Store` → `apply_open` 打开副本）/ 删除（**必确认**——`PendingAction::DeleteProject` 第六态，卡头「删除工程」、隐藏保存钮；删目录 + 移最近列表，当前工程被删回内存态 dir=None 缓冲区保留）/ 文件夹（macOS `open -R` / 其他 `xdg-open`）；**4.1g 收口**：资源行 ⟳ 替换（选文件覆盖写同路径，防穿越同删除）；右键菜单入口随 4.2 舞台批（树头按钮已覆盖全部动作）
- [x] 实现右栏检查器页签框架：常规 / 主题配色 / 键盘外观 / 布局与手势 / 版本校验 / 原始 YAML（可拖宽、折叠、记忆）—— 4.1b：六页签框架 + 常规页签内容（工程/目录/目标版本/模板来源/保存状态/校验）
- [x] 实现底部状态栏：保存状态、校验问题数（点击跳转）、目标版本、预览设备/面板、dev 耗时 —— **4.1d**：校验计数点击跳检查器「版本校验」+ 预览耗时（`sync_preview` 记 `Instant`，`Rendered` 事件回算 ms）；**4.1g**：面板 cell（当前舞台 section，点击跳回键盘舞台）+ 设备 cell（手机竖屏标签；真设备切换随 4.2b）
- [x] 实现工程目录模型：`xime.custom.yaml` + 资源目录 + `project.json`；导出不包含工程元数据 —— 4.1b 已做：目录模型 + `.ximecgen/project.toml`（新建/打开/保存/另存闭环）；**4.1d**：导出语义（YAML 规范化不保留注释；`.xly` = 根级 custom + `sounds/themes/fonts` 白名单资源收集，`export_xly` 复用 CLI 同一实现）；**4.1g**：资源目录管理齐（导入/替换/删除/缺失提示/未引用计数——白名单三目录）
- [x] 设置：外观（跟随系统/浅/深）、语言、字体、模板源/更新、默认设备、快捷键说明、关于/诊断
  - 现状：设置对话框 = 默认设备 + 外观三态 + 基础/等宽字号 + UI 字体 + **模板源（URL/路径可编辑，`AppSettings.template_source`）+「同步模板索引」**（后台 `xime_layouts::remote::load_index_text` 拉取 → 校验索引 → 写入 `~/.local/share/ximecgen/template_index.yaml` 缓存并显示远端数量/更新时间）；⌘/ 快捷键帮助 + 关于/诊断（目录完整性/目标解析）；语言全中文暂不需要。
- [x] 拖放导入 `.yaml` / `.xly`（未保存提示、解析/安全报告）—— **4.1d**：根视图 `on_drop`（`FileDropEvent::Entered` 存路径 → `Submit` 消费，`div::on_drop` 每帧 paint 注册）+ `import_path` 与菜单同一路（xly 嗅探/安全解包报告进状态栏）；未保存提示：拖入脏工程 → 确认卡片（`PendingAction::DropImport`：保存并导入 / 不保存导入 / 取消）
- [x] 未保存提醒 / 基本崩溃恢复 —— 4.1c：未保存确认卡片（打开/新建/退出三态）+ `on_window_should_close` 关闭拦截；**4.1g 崩溃恢复**：`recovery.json`（导入写/保存清/打开清——恢复目录匹配才删）；启动读到货 → 「缓冲区恢复」卡（工程名 + 字节数；恢复 = 文本回编辑器 + dirty + 清文件，丢弃 = 删文件）；真编辑器接入后 `mutate_custom` 也应写（同 `recovery_write` 一路）
- [x] 快捷键体系与命令面板（新建/打开/保存/导入/导出/切换模拟态/设备/明暗/页签/折叠栏）
  - 审查修正（第二批）：命令面板补设备（竖/横/平板）/明暗（系统/浅/深）/输出区开关命令；工程树头右键菜单（重命名/副本/在文件夹显示/删除/返回模板库）；TitleBar 目标版本 ⓘ 悬浮详情（近似/超目录/特性数，点击开矩阵）。—— 4.1c/4.1d 已有：⌘N/⌘O/⌘S/⇧⌘S/⇧⌘T/⌘I/⌘E/⌘Z/⇧⌘Z/⌘Q + 根 FocusHandle 派发（合成按键 E2E：⌘N 弹目录框、⌘⇧T 回启动屏实测通过）；**4.1e 命令面板**：⌘P 覆盖层（居中卡片 + `Input` 过滤，匹配分组/标签；行点击/Enter 执行、↑↓ 移动、Esc/点背景关闭；命令注册表 25+ 条 = 文件/编辑/视图/面板/检查器页签（4.2b +独立预览窗口/重置视图）；`InputState` 构造期建好——`on_action` 无 Window，聚焦/清空经 `palette_focus_pending` 在 render 消费；面板导航动作仅面板打开时生效防误吞全局按键）；**4.1g**：+⌘,（设置）/⌘/（快捷键帮助）/版本矩阵；明暗走设置、设备/折叠栏/页签命令面板全齐
- [x] 弹窗/次级窗口：模板详情、导入结果、导出对话框、版本矩阵查看器、版本详情悬浮、设置/关于（审查修正（第二批）：版本 Select 旁 ⓘ tooltip 已补） —— **4.1g 弹窗批**：模板详情✅（覆盖层）/ 导出✅（NSSavePanel）/ 设置✅ / **版本矩阵查看器**（视图菜单「版本矩阵…」+ ⌘P——`Catalog::builtin()` 版本降序列表（最新/EOL 徽标）+ 选中详情（schema 代际/通道/config_version/日期/摘要/基座快照哈希前 12 + 特性引入/变更/移除列表）+ 顶部当前目标能力摘要（支持特性数/未覆盖路径/近似/超出目录））/ **关于**（应用菜单+帮助菜单——应用版本/版本目录规模/`check_integrity` 引用完整性/目标解析含近似提示）/ **快捷键帮助**（帮助菜单 ⌘/——静态表与 menu.rs 绑定同源）/ **恢复卡片**（缓冲区恢复）；版本详情悬浮随 4.3 版本界面（版本 Select 项 tooltip）

### 4.2 GPUI 预览组件（`xime-keyboard-gpui::KeyboardPreview`）与预览舞台

- [x] 设计并实现可复用 GPUI 组件 `KeyboardPreview`（props/事件 API：config/revision、设备/明暗/方案/section、模式 Interactive/Select/Static、selected key、输出区、on_key_selected/on_commit/on_action/on_panel_changed 等）—— **4.2a**：`PreviewProps`（config/target + 视图侧 + `font_files`）+ `PreviewEvent::{Rendered, Error}` + `set_props`/`set_config`/`status()`；交互事件面 **4.2b 齐**：`KeySelected{key_id, config_pointer}` / `ActionPreviewed{command}` / `CommitText{text}` / `PanelChanged{section}` / `OutputChanged{output}` + `clear_output()` / `hit_regions()` / `selected_key()`
- [x] 组件内部封装共享渲染器纹理显示、DPI/缩放适配、纹理缓存与脏矩形增量刷新 —— **4.2a**：`PreviewImage` 自绘元素（GPUI `Img` 在 `ImageSource::Render` 路径不遵守显式 w/h，盒高被容器拉满——`request_layout` 确定尺寸 + `paint_image` 铺满）；容器查询等比 fit 居中；`PreviewFit::{Device, Keyboard}` 取景（键盘裁切 = hit_rect 联合 + 8dp 边距子矩形 `paint_image`，显示层切换不重渲）；脏区增量随 4.2b。**顺带修复**：`build_scene` 键盘舞台曾摊满屏高（行距 158dp）——按 layout-geometry §键盘高度收为 35%/25%（行距 54dp），黄金已 bless
- [x] 组件内部封装命中测试、指针捕获、交互状态机、长按计时/动画时钟与 overlay 合成（驱动 core） —— **4.2b**：命中测试/状态机 = core `InteractionMachine`（场景就绪即建，承接输出/Shift/选中）；指针 = 图像层 `on_mouse_down` + 按压期间**捕获层**（全舞台透明 div，滑出图像 move/up 不丢；gpui-fast 无公开 pointer-capture，HitboxId 不透明——捕获层替代）；坐标换算 = `PreviewImage::origin_out` paint 回写窗口原点 + 裁切框/crop/scale 反推 dp；长按计时 = 按压期 16ms Tick 后台任务（stop 标志 + 5s 自愈；try_recv 轮询不阻塞执行器）；overlay 合成 = 独立透明位图叠基础帧
- [x] 实现三种模式：Interactive（模拟态完整交互）、Select（编辑态选键定位配置）、Static（模板卡片/缩略图） —— **4.2b**：Static 不挂指针；Select tap → `KeySelected{key_id, config_pointer}`（场景 `KeyMeta.config_pointer` JSON Pointer）+ Active 高亮；Interactive 全手势（机器 commands → 事件/视图联动）；模式经视图菜单/命令面板（`set_mode` → props 重建）
- [x] 实现语义树到 GPUI 无障碍属性的映射 —— 组件根 `role=Image` + `aria_label`，**逐键 Button 语义子树**（`preview-key-<id>` ElementId / accessibility_id、`aria_label`、key 的 config JSON Pointer 作 `aria_description`、按裁剪+缩放定位），`hit_regions()` / 机器 API 保留
- [ ] 支持 GPUI driver 无头交互测试 —— 需启用 `gpui-kit/test-support`（其 proptest→rand_xorshift ^0.5 当前镜像缺可用版本，待依赖可用/上游修正后补测试批）；此前逐键无障碍已实现
- [x] 实现后台任务管线（解析/resolve/布局/光栅化不阻塞 UI 线程）—— **4.2a**：`background_spawn`（后台线程 `build_render`）+ oneshot 回主线程 + revision 单飞 stale 丢弃；`RenderEnv` 随产物跨任务复用（字体/shaping 缓存不冷启动）
- [x] 实现防抖/帧合并/revision 单飞与取消（连续拖动取色器不堆积、不卡顿）
  - 审查修正（第二批）：GPUI `set_props` 加 16ms 防抖/帧合并（generation 只让最后一次触发渲染）；GPUI 接入 `RenderCache`（跨帧复用未变层，字体变更失效）与 `render_overlay_nodes`（overlay 用组件合成节点：Active 高亮此前未真正渲染，已修）；独立预览窗口 `render_now()` 初始加载。—— **4.2a**：revision 单飞（`requested_rev`/`applied_rev`，stale 产物丢弃；错误总是显示）；防抖/帧合并随 4.2b 交互批次
  - 现状：revision 单飞 + 16ms 防抖/帧合并 generation + GPUI 接入 `RenderCache`（跨帧复用未变层）。
- [x] 实现解析失败保留上次有效预览并显示诊断（不闪白）—— **4.2a**：错误横幅（底部红条）+ 保留上次 frame/scene；状态栏 `PreviewEvent::Error`
- [x] 实现 overlay 层 GPU 变换/透明度合成（按压缩放/气泡动画 60fps） —— **4.2b**：`render_overlay`（render crate：透明底 overlay 独立位图）+ 组件叠层合成——交互中只重栅格化 overlay（少量图元）不重绘整场景；GPU 上传走 GPUI `paint_image`；按压缩放 AnimSpec 由渲染器/宿主消费（视觉高亮先行）
  - 审查修正（第二批）：`AnimSpec` 的按压缩放已由 overlay 重绘消费（100ms 缓出；按压 Tick 期间 16ms 推进）；气泡淡入动画已补齐（`BubbleNode.opacity` + `animate_overlay_nodes`：气泡与指针 150ms 缓出淡入，按压按 `AnimSpec.scale` 仅缩放一次；AnimSpec 切换时重新记时）。
  - 现状：overlay 独立位图 + `AnimSpec` 消费者（按压缩放/气泡淡入，见上条）。
- [x] 窗口缩放显示层适配 —— 容器查询等比 fit 是**显示层**缩放（纹理定尺寸，改窗口只重布局不重栅格）；100% 模式 1 纹素 = 1 px 超出滚动；重栅格只随 config/视图 props 变化（revision 单飞）
- [ ] 窗口缩放/DPI 变化后的防抖与延迟全分辨率重绘 —— `props.scale` 固定默认 2.0，未跟随真实 DPI 触发防抖高分辨率重渲（当前依赖显示层缩放；后续接入 window scale_factor）
- [x] 实现缓存 LRU 与内存上限、资源（图片/字体）异步加载与解码缓存
  - 现状：`ImageCache` 有 LRU 上限（`IMAGE_CACHE_LIMIT=24`）；`ShapeCache` 真 LRU 512；`RenderEnv` 跨任务复用 shaping/字形缓存；帧纹理单槽（新帧顶旧帧即释放）；字体由后台构建线程加载（`font_files` 变化重置环境，非 UI 阻塞；未做增量异步加载）
  - 审查：`ShapeCache` 为「超限整体清空」近似 LRU；`ImageCache` 是无界 HashMap（无 LRU/上限）；字体在后台线程同步加载。
- [x] 页面接入 `KeyboardPreview` 组件，不直接操作纹理/命中细节 —— 工作台 `sync_preview` 只写 props（custom/target/font_files/mode）
- [x] 预览舞台工具条：设备（竖/横/平板）、明暗、方案试看、键盘页面切换、缩放（适应/100%）、输出区开关、**玻璃 backdrop 选择（无/暖色/冷色/夜色）** —— 工具条 = 设备单选组 + 明暗（系统/浅/深）+ 方案试看 + 缩放 + backdrop 单选组（`PreviewBackdrop` → 共享场景背景层模拟 backdrop 图元）+ 输出区 + 重置；键盘页切换 = 视图 tabs + 机器 SetPanel 联动跟随 + YAML 页；编辑态/模拟态经视图菜单/命令面板切换
- [x] 预览画框/键盘裁切模式；pan/zoom；缩放/DPI 防抖重绘 —— 键盘裁切（hit_rect 联合 + 8dp）既有 + 设备框 `PreviewFit::Device`；缩放 适应/100% + 捏合/⌘ 滚轮（4.2b）；pan 双指滚动 + 重置（4.2b）
- [x] 输出区 UI（模拟上屏文本、清空、候选示例）与状态行（目标版本/降级/错误横幅） —— **4.2b**：舞台输出条（模拟态 + 开关时显示：上屏缓冲 + ✕ 清空 → `clear_output`；`OutputChanged` 事件驱动）；状态行 = 顶栏目标版本 Select + 底部错误横幅 + 状态栏校验/目标；候选示例随场景候选栏（props.candidates）
  - 审查修正：桌面 `preview_props` 补 `candidates` 静态示例（此前从不设置 → 桌面无候选栏）。
- [x] 设计并实现独立预览窗口（可选/后续）：复用 `KeyboardPreview` 组件 —— **4.2b**：视图菜单/⌘⇧P/⌘P「独立预览窗口」——`PreviewWindowRoot` 复用组件，props 随 `sync_preview` 同源同步（`preview_props()` 单源）；弱句柄持有（窗口关闭自动失效，重开复用判断）；`open_window` 回 Task（`App::spawn` await 后进弱句柄）
- [x] 明暗 / 跟随系统、主题方案切换 —— **4.2b**：工具条明暗单选组（系统 = `DarkMode::FollowSystem` → 基座 `style.dark_mode`）+ 方案试看单选组（`resolve_palette` 同规则提取气泡/高亮配色 → `env.bubble` + 机器 `BubblePalette`）
- [x] 键盘页面切换：中文 26 / 英文 26 / 九键 / 数字 / 常用符号 / 平板变体 / 笔画等 —— 视图 tabs（`sections_of`）+ 机器 `SetPanel` 命令联动（123/符号键点击 → 舞台页跟随 + 状态栏）；平板/笔画变体随设备档/模板
- [x] 缩放/平移 —— 缩放 适应/100%（工具条）+ **捏合/⌘ 滚轮**连续缩放（0.25–4×，`view_zoom` 乘在 fit 上）；平移 = **触控板双指滚动**（`on_scroll` 无修饰键，±2000px 夹取）；`on_pinch` 捏合同路径；工具条「⟲ 重置」/⌘P 回基准；坐标换算不受影响（origin 每帧 paint 回写含 pan/zoom 实际位置）
- [x] 编辑态 / 模拟态切换（编辑态单击选中键并定位配置；模拟态单击触发按键交互） —— **4.2b**：模式经视图菜单/命令面板/⌘P；编辑态点键 → Active 高亮 + `KeySelected` → 检查器「已选键」行（key_id + config JSON Pointer）+ 状态栏定位；模拟态完整手势
- [x] 手势模拟：按压高亮/缩放、长按气泡与列表选择、双击、四向滑动与提示、Shift/中英/面板切换、删除预览命令 —— core `InteractionMachine`（2.3 已实现）+ **4.2b 接线**：tap/双击/长按（400ms Tick）/四向滑（阈值含横屏紧凑）全通；按压高亮 overlay 图元 + Active 高亮合成；气泡（长按列表滑动选择/滑出提示）独立位图；Shift/中英经 props 联动重建；delete 内置四向（清空/撤回/光标）
- [x] 预览输出区：模拟上屏文本/候选示例与清空（不接真实 IME） —— **4.2b**：机器维护输出缓冲（commit/delete/undo_clear/repeat_space/select_candidate 联动）→ `OutputChanged` → 舞台输出条 + ✕ 清空
- [x] 交互 overlay 脏区裁剪渲染与动画合成（60fps 按压/气泡） —— overlay 独立透明位图 + 帧 diff；按节点包围盒裁剪渲染 `render_overlay_region`（`nodes_bounds_dp`，与全幅像素一致）并定位叠层；按压/气泡动画消费 `AnimSpec`
- [ ] overlay 精灵级/单键独立缓存 —— 当前每帧重绘整个 overlay 节点包围盒（未按 press/bubble/active_highlight 拆分精灵缓存）
- [x] 语义树/命中图暴露给自动化测试与平台无障碍层 —— `hit_regions()`（语义键 + 指针 + 命中矩形）+ `render_hitmap` + 组件根 accesskit `role=Image`/`aria_label` + **逐键 Button 语义子树**（`preview-key-<id>`/`aria_label`/config pointer 描述）
- [x] 点击按键高亮并定位右侧对应配置 —— **4.2b**：编辑态点键 → Active 高亮（accent 40% 合成图元）+ 检查器「已选键」行（JSON Pointer 如 `/keyboard/qwerty/keys/q`）；指针 → 表单字段定位随 4.3 编辑器
- [x] 预览标题显示当前目标版本与降级提示 —— **4.2b**：舞台标题「预览舞台 · Xime {目标}（基座 {base}）」；目标固定且基座不同 → 「降级近似」提示（`PreviewEvent::Rendered.base_version` 接回——BuildOutput 早有，事件面 4.2a 一直发 None）
- [ ] 可选开发模式：参考真机画质对比开关

### 4.3 编辑器与版本界面

- [x] 常规分区（metadata / 显示模式 / 主题引用 / 索引端点） —— **4.3**：检查器「常规」页签 = 工程信息 + 表单引擎（`form.rs`：descriptor 渲染 + pointer 读写；Enter/失焦提交 → ops 写回 → `value_to_yaml` → `mutate_custom` 管道；空输入 = 删字段回退基座）。core 补 `/xime_index/base_urls` 描述符。输入框懒建（`form_inputs`）+ 订阅句柄持有（drop 即退订）+ 非聚焦显示同步
- [x] 主题配色分区（`color_schemes` 增删复制、13+ 组颜色、solid/gradient/image 背景、亮暗双套） —— **4.3**：「主题配色」页签 = 方案 chips（选中/复制 `_2` 唯一化/删除/+新建）+ 13+ 组颜色（descriptor `{id}` 替换）；亮暗双套 = `style.color_scheme.{light,dark}`（常规）+ 方案内 `*_dark` 色；背景在外观分区（见下）
- [x] 键盘外观分区（colors、key 圆角/间距/各键盘覆盖、shadow、glass、fonts、background） —— **4.3**：「键盘外观」页签 = descriptor 四组（colors/key/shadow/fonts）+ `keyboard.background` 自定义块（type solid/gradient/image 条件字段 + alpha/alpha_dark/blur_radius/corner_radius，v3.6.0 玻璃）；glass 判定即 key alpha
- [x] 布局与手势分区 —— **4.3**：「布局与手势」页签 = 段 chips（sections）+ columns/row_align + 行列表（行头 align 继承/uniform/stretch + 移动/删除 + chips ◀▶✕ 增删排序 + 对象行行宽 + 合并键组 chip 拼接显示 + 新键 id Enter 插入选中位置）+ 按键检查器（width + 七手势槽折叠：action/value/label/icon/display/bubble 表单行 + 清槽；rows 形态：数组行/对象行 keys/标量升级——`row_keys_mut`；long_press values 列表等复杂形态注明走 YAML 视图）
- [x] 原始 YAML 编辑器 + 诊断（语法高亮、格式化、与表单双向同步、错误保留上次有效预览） —— **4.3**：「原始 YAML」页签 = `EditorState` 代码编辑器（language "yaml" 高亮 + 行号）+「格式化」（`normalized_yaml`，pending 标志 render 消费）+ Change 订阅提交（1.5s 会话合并撤销项 `commit_yaml`；外部改动断会话）+ 双向同步（非聚焦跟随 custom_text；表单/布局写回自动进编辑器）+ **错误保留上次有效预览**（`effective_custom`：解析失败喂 `last_valid_custom` 给预览，错误显示在校验面板）
- [x] 校验面板 + 版本兼容分组（点击定位字段/YAML/预览高亮） —— **4.3**：「版本校验」页签 = 错误明细（`ValidationSummary.issues` 全量——path+message+severity）/警告/版本兼容分组（`compat_report`：不支持字段 × 特性 × 需 ≥ v + 近似来源 + `app_version` 建议一键应用 + 按目标清理 `prune_for_target`）；点击行 `jump_to_path` → 分区页签映射 + 高亮 + 键路径选中 chip + 舞台 section 跟随
- [x] 目标 Xime 版本选择器（跟随最新 / 固定版本） —— 4.1 顶栏 Select 已有（最新 + 目录版本）；4.3 消费点：徽标/过滤/兼容报告/矩阵全接 `self.target`
- [x] 版本徽标（字段需 Xime ≥ x）与「仅显示当前版本支持的项」过滤 —— **4.3**：表单行徽标（`features_for_path` 最大 introduced_in > target →「需 ≥ v」）+ 分区头「仅当前版本支持项」开关（`version_filter`；不支持口径 = capabilities().unsupported_paths 模式命中 ∪ 徽标）
- [x] 特性矩阵查看器（可搜索、按分类、两版本对比） —— **4.3**：矩阵加搜索框（名称/id/描述，Change → notify）+ 分类中文标签 + 「两版本对比」模式（选中 vs 下一低版本 ✓/—/✕ 支持表）
- [x] 从矩阵/徽标跳转编辑器字段与预览高亮 —— **4.3**：特性行点击 → 关矩阵 + `jump_to_path`（path_patterns[0] 去 `/*`）；徽标行同路 `jump_to_path`；键路径 → 布局分区 + chip 选中 + 舞台 section 切换（预览高亮）；表单行高亮（`inspector_highlight`）
- [x] 导出对话框：格式选择、兼容报告、按目标版本清理、`metadata.app_version` 建议 —— **4.3**：⌘E/⌘⇧E/菜单/⌘P → 导出覆盖层（YAML/.xly 格式 choice + 清理开关 + 报告：不支持字段/资源要求/needs_xly/app_version 建议一键应用 + 确认 → 先清理再路径 prompt → 导出）
- [x] 模板库界面与模板兼容性展示 —— 启动屏模板库：搜索/风格/兼容过滤 chips + 卡片 `min_app_version`；**启动屏目标版本 Select**；详情覆盖层展示 `min_app_version`、**所需特性（id + 引入版本）** 与目标不满足时的降级提示
- [x] 直接导入 `.yaml` / `.xly` 与资源管理界面 —— 4.x 已有（文件菜单/⌘I 路径导入 + 拖放导入 + `.xly` 解包白名单 + 左栏资源页签树）；4.3 验证点检

### 4.4 打包与发布准备

- [x] 应用标识 / 版本 / 图标 / 许可文本 —— `com.ximeiorg.ximecgen`；版本单一来源 `packaging/version.sh`（workspace Cargo.toml）；图标键帽+X+雪花（`packaging/icons/` SVG → icns/ico/hicolor 产物已提交，`generate-icons.sh` 可重生成）；`LICENSES/THIRD-PARTY.md`（字体来源/模板语料/基座快照）+ 根 LICENSE 随包 —— 见 `docs/packaging.md` §1/§5
- [x] macOS `.app` / `.dmg` 打包、签名与公证脚本 —— `packaging/macos/make-app.sh`（Info.plist + icns + 随包字体 + **ad-hoc 签名**（`SIGN_IDENTITY` 环境变量钩子，无证书口径）+ hdiutil Applications 拖放 dmg）；公证留接口（Developer ID + notarytool，packaging.md §4）
- [x] Windows zip / Inno Setup 脚本与签名流程 —— `packaging/windows/ximecgen.iss`（per-user、字体/图标/许可、xcg 随包、AppId GUID 固定）；签名流程留注释钩子（signtool，packaging.md §4）
- [x] Linux tar.gz / `.deb` 打包 —— `packaging/linux/make-linux.sh` 单入口：tar.gz + **deb**（dpkg-deb）+ **rpm**（fpm）+ **AppImage**（linuxdeploy，缺工具跳过并提示）；desktop/appdata/hicolor 图标齐套；deb/rpm/AppImage 同构安装布局（usr/share/ximecgen/fonts）
- [x] CI 三端构建与产物上传 —— `.github/workflows/release.yml`：tag `v*`/dispatch；macos（arm64+x86_64 同机交叉）/ linux（x86_64+aarch64）/ windows 矩阵；内嵌冒烟（dmg 挂载+codesign verify / deb 安装+xcg --version+xvfb 启动 / iss 编译）；release job 汇总 + SHA256SUMS + GitHub Release
- [x] 干净环境安装、启动、升级、卸载冒烟验证 —— CI 内嵌冒烟（上述）+ 手动清单 `docs/packaging.md` §7（发版前逐项）
- [x] 附带：随包字体运行时解析 —— `preview_fonts` 此前编译期 `CARGO_MANIFEST_DIR` 硬编码（安装后失效）→ exe 相对安装布局（`../fonts`、`../share/ximecgen/fonts`、`../Resources/fonts`）优先，dev 仓库根兜底

### 4.5 阶段 4 测试与验收

- [ ] 现有 Web 核心编辑能力对照表逐项确认（Android 若纳入再对照）
- [x] GPUI 显示管线与共享渲染器 PNG 基线一致（DPI/缩放/颜色）—— BGRA 通道修复（`frame_bgra`）+ 黄金基线同源 + 多批 E2E 截屏色值点检（stage 特殊键/选中底/薰衣草紫/粉栏）
- [ ] GPUI 无头/驱动测试关键交互流（模板/导入 → 编辑 → 预览变化 → 导出）
- [ ] `KeyboardPreview` 组件测试：props 更新/revision 增量、Interactive/Select/Static 三模式、指针捕获/滑动出界、语义树
- [ ] 交互预览测试：按压/长按气泡/双击/四向滑动/面板切换/Shift 状态/删除命令/输出区文本与预期一致（桌面 + Web 共用场景/交互用例）
- [x] 三平台安装包可启动、打开/保存/导出、预览交互正常 —— `release.yml` 内嵌冒烟（dmg 挂载 + codesign verify / deb 安装 + xcg --version + xvfb 启动 / iss 编译）+ `packaging.md` §7 手动清单
- [ ] 交互帧率达标（60fps，目标兼顾 120Hz）
- [ ] 实时预览性能达标（§3.8.4 指标）、无闪烁、连续拖动不排队卡顿、内存有上限
- [x] 配置解析/场景计算/光栅化不阻塞主线程（后台化、缓存、脏矩形增量）—— `background_spawn` 后台管线 + revision 单飞 + `RenderCache` 层缓存 + overlay 脏区裁剪（`render_overlay_region`）
- [ ] 阶段 4 验收通过

---

## 阶段 5：1.0 对齐硬化与发布

### 5.1 P1 对齐

> 2026-12-27 审计：P1 对齐项随阶段 4.x 批次实质完成，补勾（横屏分体/两侧布局仍缺）。

- [ ] 手机横屏（拆分行、阶梯缩进、紧凑字号、2dp 行距、分体/两侧布局）—— 横屏档/hint 钳位已做，分体/两侧布局未做
- [x] 平板 `*_tablet` 全键盘与面板细节、各键盘覆盖规则 —— `select_section` 整段替换 + 平板档自动换段 + T9/special 底色/功能键图标对齐（真机 dump 比对批）
- [x] 阴影（`shadow.enabled/elevation/shape_radius`、玻璃态禁用）—— `palette::shadow_color` + 硬边投影（theme-color-rules §4）+ 外观页签 shadow 组
- [x] `key.alpha/alpha_dark`、`rim`、玻璃效果配置与预览近似标注 —— `glass_key_alpha` + rim 高光边 + 玻璃态判定（`key.alpha < 100`）+ 近似标注（theme-color-rules §4）
- [x] 字体配置查找与加载（绝对路径 / 相对 `rime/` / 工程资源）—— `--font` 可重复 + 工程根/`assets/fonts`/安装布局扫描（`preview_fonts` 运行时解析）
- [x] 轨道切换状态：中英、Shift/Caps、图标与文案、`mode_change` 长按菜单、emoji 路由 —— 状态机 27 动作/9 命令闭集 + `preview interact` 17 种事件实证（ascii/shift_caps/panel/route）
- [x] 笔画 / 手写 / 语音键盘布局示意与配置 —— `stroke.rs`/`handwriting.rs` 完整 builder（含 locale/平板 ×1.35）+ 语音走 `voice` 路由（无独立 section，与 Xime 同构）
- [x] 图片背景加载（工程 / `.xly` 内 `themes/`）—— `fill_image`（5 种 fit + 遮罩）+ `ImageCache` LRU + `.xly` 解包落 `themes/`（夏日苏打真机验证）
- [x] 版本矩阵在 P1 新特性上的能力门控补齐 —— `catalog/features.toml` + `ResolvedConfig::supports` 门控 + 175 字段描述符版本标注

### 5.2 硬化与评审

- [ ] 全模板 × 设备 × 明暗 × 页面矩阵截图评审
- [ ] 修复差异并回流黄金测试
- [ ] 稳定性与崩溃恢复
- [ ] 无障碍基础（键位标注 / 可访问性）
- [ ] 日志 / 诊断包
- [ ] 性能回归检查
- [ ] 更新 `docs/parity-matrix.md` 状态与已知差异（动态取色 / 窗口模糊近似等）

### 5.3 发布

- [ ] 用户指南
- [ ] 模板制作指南
- [ ] 格式说明（`.yaml` / `.xly`）
- [ ] 版本管理 / 特性矩阵使用说明
- [ ] 发布检查清单
- [ ] 发布 1.0 桌面三端
- [ ] 阶段 5 验收通过

---

## 阶段 6：Web / Android 落地（按阶段 0.5 结论）

### 6.1 Web

#### 方案 A：统一 GPUI（spike 通过）

- [ ] 桌面与 Web 共用同一套 GPUI 视图与组件（含 `KeyboardPreview` 组件源码直接复用），抽出 `PlatformServices` 浏览器实现（文件打开/下载、剪贴板、本地存储、字体/资源加载、通知）
- [ ] 提供 WASM 入口与加载器、资源端点、字体加载/CJK 覆盖、URL/刷新恢复
- [ ] 接入共享渲染器位图预览（Canvas/纹理），验证 DPI/缩放
- [ ] 浏览器兼容、输入法、无障碍、首屏/体积/内存与帧率回归纳入 CI/发布检查
- [ ] 统一场景哈希与像素测试：WASM 输出与桌面共享渲染器一致

#### 方案 B：React 壳 + core/render WASM（fallback）

- [ ] 将 `xime-keyboard-core` + `xime-keyboard-render` 编译 WASM，导出 `KeyboardScene` 与 RGBA 位图
- [ ] 现有 React 编辑器壳接入 Canvas 位图显示（不按图元重画）
- [ ] 保留现有编辑器 UI 与测试
- [ ] 统一场景哈希与像素测试：WASM 输出与桌面共享渲染器一致
- [ ] 版本能力/目标版本在 Web 端可用（与桌面共用数据）
- [ ] 字体处理（子集 / 按需加载，不依赖浏览器测量）

### 6.2 Android（条件项）

#### 方案 A：GPUI 嵌入宿主（spike 通过）

- [ ] Android 宿主接入同一套 GPUI 视图（含 `KeyboardPreview` 组件复用）与 `PlatformServices` 实现（SAF、剪贴板、存储、通知、字体资源）
- [ ] 触屏/输入法/软键盘、生命周期/配置变化/后台恢复处理
- [ ] 共享渲染器纹理显示、DPI/缩放、性能与 APK 体积达标
- [ ] 真机/模拟器回归与无障碍检查
- [ ] 场景哈希/像素基线测试

#### 方案 B：冻结（spike 未通过）

- [ ] 不做 JNI/Compose 预览改造；记录结论，现有 `app/` 保持现状
- [ ] 确认设备推送目标仍为手机 Xime 输入法（见阶段 7）

- [ ] 阶段 6 验收/结论记录

---

## 阶段 7：设备推送（后续）

### 7.1 抽象与调研（可提前）

- [x] 定义 `LayoutPayload`（`YamlFile` / `XlyPackage` + 资源清单 + 目标导入语义）—— `xime-device-link`（`file_name`/`byte_len`/`manifest_len`）
- [x] 定义 `xime-device-link` 接口：`discover()` / `push()` / `probe_config()`（`pair()`/`status()` 随 P2P 后续）
- [x] 完善 `docs/device-push.md` 错误码与流程（`device-unreachable`/`push-failed`/`device-not-found` 映射；编排收口 `xime-workspace::device`）
- [ ] 与 Xime 侧确认 P2P 布局/文件传输协议扩展需求

### 7.2 HTTP 兼容路径（首版实现）

- [x] CLI：`device scan [--host <ip>] [--timeout <ms>]` / `device push <dir|file> --address <addr> [--format xly|yaml] [--dry-run] [--json]`（M5，`device_cli_test.rs` mock 全链路 5 项）
- [x] 输入/粘贴地址或扫码获取 Xime 网页导入 URL（桌面手填 URL 已落；**扫码 2026-12-27 落地**：`xime_device_link::qr` rqrr 解码 + `device pair`/`push --qr` + 桌面拖图 `device_qr_drop`，v1 仅 PNG 截图，摄像头实时扫码归后续增强；`device-push.md` §4.1）
- [x] 预检 `/config` 模式（指纹验明；`/tree` 待补）
- [x] 上传单个 `.yaml` / `.xly` 到 `/upload`（multipart，Xime 端只认 `filename=`）
- [x] 展示设备端导入结果回执（`receipt{ok,kind,detail}`；桌面状态行）
- [ ] 目标版本兼容检查与阻止/提示（`yaml compat` 可先行手动核查）
- [x] 推送 UI 入口与引导（菜单「文件 → 导出到手机…」+ 对话框自动扫描/手填兜底）
- [ ] 失败场景提示：版本不兼容、包过大、资源非法、模式不匹配（现覆盖不可达/推送失败/来源缺失）
- [x] 测试：同网段推送单 `.yaml` 与含资源 `.xly` 成功（mock 回环全链路：发现/推送/回执/dry-run/不可达）

### 7.3 P2P 常驻直连（待 Xime 协议扩展）

- [ ] 评估复用 `libximep2p`（GPL / 版本基线 / 加密与配对）
- [ ] 配对流程与桌面端身份
- [ ] 文件/布局传输消息类型扩展
- [ ] 推送回执与状态查询
- [ ] 安全与权限处理

---

## 持续事项：Xime 版本跟进 SOP

每次 Xime 上游更新时执行：

- [ ] 检查上游新标签与 `xime.yaml` / 关键渲染代码变化，产出字段级差异报告
- [ ] 为新增/变化字段建立或更新 Feature 条目（引入版本 / 配置路径 / 优先级 / 影响范围）
- [ ] 更新基座快照、版本目录与 fixtures
- [ ] 更新参考截图并跑全量配置 / 场景 / 视觉回归
- [ ] 补齐引擎支持；未支持字段在 UI/校验/导出中显式标记
- [ ] 更新特性矩阵与发布说明，发布应用或版本数据包

### 跟进记录

- [x] **2026-12-25 跟进 Xime `eca73d57`（v3.7.2 之后 + 工作区未提交）**：
  - 差异报告：上游 3 个新提交（b9e7b678 sound / afb2dd43 候选栏底色 / eca73d57 候选栏图标 + keys icon）+ 工作区未提交（`style.inherit_default_color_schemes`、`keyboard.key.background_image(_dark)`、布局市场资源回收）；无新 stable tag
  - 基座快照：`fixtures/xime/base/xime.yaml` → `eca73d57` 工作区（sha256 `c7ffe053...`，1282 行）；`SOURCE.json`/`base/MANIFEST.json`/`versions.toml` 快照条目 `3.7.3-dev.b9e7b678` → `3.7.3-dev.eca73d57`（latest 迁移）；`bases.rs` 内嵌 sha/commit/版本同步
  - Feature 条目新增：`key.icon-override`、`candidate-bar.background-color`（replicated，补5 已接渲染）、`candidate-bar.icons`、`glass.key-background-image`、`style.inherit-default-color-schemes`（android-only）；`keyboard.colors` 补 `candidate_bar_bg_color(_dark)` changed_in
  - 解析/校验：`STYLE_FIELDS` + `icon`；validator `keys.<id>.icon` 类型检查、`keyboard.key.background_image(_dark)`、`style.inherit_default_color_schemes`；parser 字段描述符补 `/style/inherit_default_color_schemes`、`/keyboard/key/background_image(_dark)`
  - 文档：config-spec §1.2/§1.4/§2.4/§3.1、config-quirks Q-27/Q-33 跟进 + Q-34–Q-37、version-model 基线/快照条目/特性表/验收、config-coverage/theme-color-rules 等基线注记
  - 模板库同步：`fixtures/xime-layouts` → 上游工作区（快照 commit 记 `fde26dc`，18 模板：新增 christmas/newyear/pixel；预览图迁 `screenshots/`；adcd 手势更新 ecb1709）；`builtin.rs` META +3、预览图扫描补 `screenshots/`；`.xly` 扩展名白名单 + `themes/*.svg`（图标）、`fonts/*.txt`（随包许可）
  - 验证：workspace 315 passed / fmt / clippy 0 告警 / wasm OK
  - 遗留：参考截图未重采；引擎未补 `keys.<id>.icon` 渲染、`candidate_bar_icons` 空闲态占位、键帽九宫格背景（均标 unsupported/后续）

- [x] **2026-12-26 跟进 Xime `59890e48` + layouts `7712351`（Xime 适配轮，上述遗留全部收口）**：
  - 模板库同步：`fixtures/xime-layouts` 19 → 28 条目（27 模板，+9：frizon/goat/jelly/modernia/pudding/snow/stitch/versa/wind）；快照工具 3 bug 修复（MANIFEST 不再自记录、SOURCE.json 先于 MANIFEST 写入、新增 `git_commit_date`）；`builtin.rs` META +9；硬编码 18/commit → 27/`7712351`（lib/builtin/tests ×4 文件）；`snapshot xime` 复核 base/config_examples 零漂移
  - Q-34~37 配置建模：`StyleInfo.inherit_default_color_schemes`；`KeyGeometry.background_image(_dark|_special|_special_dark)` 四变体；`CandidateBarIcons` 六字段（顶层段 + 字段级合并 + `toolbar_icons(_dark)` 按 id 合并）；`KeyBinding.icon`（style-only + merge）；parser/validator/features.toml 同步；quirk 测试 +6（config-core 117 → 123）
  - SVG 光栅化：`resvg 0.49`（default-features off + `text`）入工作区依赖；`svg.rs::rasterize_svg`（长边 ≤1024 超采样、scale clamp 1–4）；`cache.load_rgba` 按扩展名分发；wasm OK
  - 键帽九宫格（Q-37）：`nine_patch.rs` 1:1 移植 `KeyBackground.kt`（引导线解析/填充蒙版 BFS/阴影蒙版/最近邻九宫格/tint）；IR 新变体 `KeycapNode`；`render_keycap`（轮廓阴影 + 填充区底色 + 图片叠层 + rim，缺图回退纯色）；layout `keycap_bg_image`（scheme `key_background`(image) > 全局 `background_image`；功能键 special ?: 普通，接 Xime `FUNCTION_KEY_IDS`/`T9_FUNCTION_KEY_IDS`）；`emit_key` 有图发 Keycap
  - 候选栏（B6+B9）：底色三型（`candidate_bar_background` 对象 > `candidate_bar_bg_color(_dark)` token > 透明；Q-27 对象在 app 无渲染消费者，ximecgen 取超集语义）；空闲态 18 工具栏按钮 id 全映射 + logo 55×22 槽 + tint 载体 `Fill::Image.tint`；core 测 15 + render 测 3
  - 按键图标（Q-35）+ 空格插画：`IconNode.src`；rows/t9/columns 图标位接线；文本键图标覆盖（app `customKeyIcon`）；空格键 `customArt` FillBounds 整键面**无 tint**（qwerty + T9）；T9 数字键 26dp 图标且角标消失（`NineKeyButton` 语义）
  - CLI 修复：`preview render/scene/hitmap` File 目标此前不设 `set_root`（仅 Project）→ yaml 同级目录同样解析 `themes/` 图片
  - 语料测试挂具（27 模板）：scene 层 10 用例（resolve × 12 场景档 × 明暗 + 确定性 + 告警白名单 + 资源完整性 557 引用 0 缺失）+ 渲染层 54 帧（非空白阈值，26.9s ≪ 120s 预算）
  - 验证：workspace **359 passed / 0 failed** + fmt + clippy -D warnings 0 + wasm OK；jelly/snow/pudding/T9 渲染目检（九宫格键帽/空格插画/special 键图/背景图全部出图）
  - 遗留（后续）：键帽九宫格渲染层专项测试（现仅 nine_patch 单测 + corpus_render 非空白级）；T9 symbol 键内置图标形态（现文字兜底）；工具栏图标空闲态视觉快照基线；声音预览（piano 33 sound）；真机截图大矩阵（P2-04）

---

## 后续路线（1.x / 2.x，待启动）

- [ ] 1.1 Web 落地（统一 GPUI WASM 或 React 壳 + 位图；Android 视 spike 结果决定是否同批）
- [ ] 1.2 用户资源与模板工作流增强（资源包导入、分享、另存模板、缩略图生成、本地模板库管理）
- [x] 1.3 设备推送 HTTP 兼容路径（LAN 首版：CLI + 桌面同源编排；P2P 归 2.x）
- [ ] 1.4 版本数据包远程更新与自动更新
- [ ] 2.0 设备互联 P2P、远端模板/资源库、Android（若统一 GPUI）深化、更多自动化

---

## 停工记录（2026-12-24，待续）

> 当前改动未提交（分支 `refactor/rust-gpui`）。本轮「审查修正」已落地：校验器常量统一 + 合法字段白名单、`yaml validate --json` 带 `data.errors`、描述符 49→175、CLI `describe` 占位匹配/`schema --section`、GUI 方案三种 BackgroundConfig + actions 预设/段级字段/侧列/keys chips、`blur_radius` 接线、候选栏、`RenderCache`/防抖/`AnimSpec` 按压缩放/`render_overlay_nodes`（Active 高亮修复）、`ImageCache` LRU、4.1 右键菜单/默认设备/命令面板设备明暗/版本 ⓘ tooltip、CLI `completions`/`project format·save`/`bundle`/`validate` 资源+兼容/`template show` 所需特性。
>
> 四连结果（补录）：`test --workspace` **292 passed** / fmt OK / wasm OK；clippy 剩 1 处 `type_complexity`（CLI bundle）已改用 `xime_layouts::xly::BundleProject` 修复，**下次开工重跑 clippy 确认**。新增界面未做 E2E 点检。
>
> UI 改进配套：`.opencode/skills/` 装入 13 个 skill（2026-12-25）——`cnwzhu/gpui-skills` 11 个（fundamentals/elements/styling/actions/entities/async/patterns/testing/troubleshooting/code-quality/init）+ `apple-design`（Apple 设计语言/流体动效）+ `better-ui`（打磨数值）。注意：apple-design/better-ui 示例偏 Web（CSS/JS），原则通用；部分 gpui skill 提及 `gpui-component` 库，本项目用裸 GPUI 不引入。做 UI 批时加载 `apple-design` + `better-ui` + `gpui-styling`/`gpui-patterns`。

> 续作（2026-12-24，第三批）：气泡淡入动画完成（`BubbleNode.opacity` + renderer 透明度合成 + GPUI `animate_overlay_nodes`）；修正项清理：设置「模板源」URL + 同步模板索引缓存、预览工具条 glass backdrop 选择（`PreviewBackdrop` 共享场景模拟 backdrop，CLI `--backdrop` 同步）、逐键无障碍 Button 语义子树（`preview-key-<id>`）、overlay 节点包围盒脏区裁剪渲染（`render_overlay_region`）、`ShapeCache` 真 LRU、`⌘⇧E` 导出 `.xly` 绑定、启动屏目标版本 Select + 模板所需特性/不兼容提示、删除遗留 `app.rs.tmp`、更新 cli-spec/TODO 过期注记。四连：非 GUI crates、gpui 单测、desktop check、wasm check、fmt 通过（本机 stable 1.99 缺 gpui 所需库特性，用 `RUSTFLAGS` 注入 `trim_prefix_suffix`/`drop_guard` 验证）。**仍未完成**：GPUI driver 无头测试（`gpui-kit/test-support` 的 proptest 依赖 rand_xorshift ^0.5 镜像缺可用版本）、窗口缩放/DPI 防抖全分辨率重绘、overlay 精灵级缓存、编辑器类动作预览输出、`device scan/push`、`template sync` 本地缓存、桌面 `template save-as/reset-template` UI。

> 续作（2026-12-24，第四批 · review 缺陷修复）：修复桌面输入订阅被 drop（矩阵/模板/命令面板/布局新键/YAML 编辑器订阅均 detach + 补齐 tpl_search/palette_input）、预览事件回调缺 `cx.notify` + 选键 `jump_to_path`、工具条单选组点击恒为索引 0、`latest` 目标在 Catalog::resolve/compat/prune 中按目录最新版本解析（避免清理删光字段）、YAML 解析错误进入校验面板且表单写入被拦截、表单数值型 Select 保持整数、校验路径无前导斜杠的跳转归一化；修复 `ImageCache::join_safe` 路径穿越、本地模板 `save-as` id/资源路径校验、`snapshot layouts --sync` MANIFEST 结构（`{bytes,sha256}`）、固定版本基座无 fixtures 时内嵌历史快照、图片背景 overlay_alpha/board_alpha/圆角/兜底与 ImageFit::None、气泡投影/图标、`repeat` 手势解析与长按连发、长按移动容差、delete 内置上/下滑、`src_dark` 引用与反斜杠分类、`candidate_bar_bg_color_dark` Resolved 字段、暗色 keyboard_bg 派生、RenderCache 字体纪元键、CLI `--atomic`/`yaml resolve --format`/`--interaction`/补全 bundle/`resource add` skipped 报告、预览工程 `fonts/` + 图片根、资源版本失效、恢复缓冲写入/恢复目录、启动屏导入切工作台、目标版本下拉回显、独立窗口模式/页签同步、布局收起/槽折叠、配色背景字段去重、模板所需特性/目标提示、`⌘⇧E`、ShapeCache 真 LRU、overlay 脏区裁剪等。四连：fmt / clippy / test workspace / wasm 通过（gpui 依赖用 RUSTFLAGS 注入未稳定库特性验证）。

> 续作（2026-12-25，第五批 · UI 全面改进）：新增 `apps/desktop/src/ui.rs` 设计令牌模块（`brand_gradient`/`brand_mark` 135° 0x7828C8→0x006FEE、语义色 `ok/warn/err` 0x17C964/0xF5A524/0xE04F4F、`kbd_chip` 键帽、`dialog_header`、`scrim_opacity` 0.45、`form_section_title` 强调条分区头）。命令面板：动态高度（随结果数 clamp 96–360）、底部 ↑↓/↵/esc 提示条 + 计数、↑↓ 选择（卡片 `on_key_down` + 全局 MoveUp/MoveDown 监听双路）+ PressEnter 订阅执行 + Change 归零；「明暗：*」命令改应用主题（`settings.appearance` + `change_settings`，「外观：…」组）。TitleBar：brand_mark、去「工作台」冗余、⌘K 键帽、分隔线。Statusbar：可点单元格 hover 药丸、校验语义色（0 错 0 警绿/有警琥珀/有错红）。启动屏：hero 降高 + 白底主按钮（渐变上不撞蓝）+ 第三装饰圆、最近行文件夹图标、模板卡「详情」→ 半透明图标圆钮。对话框统一：scrim 0.45、`dialog_header` 头（关于/快捷键/恢复/确认/设置/导出/矩阵）；设置 480→520 三分组（预览与设备/界面文本/模板源）。**右栏检查器**：图标页签行（Eye/SlidersHorizontal/Palette/Paintbrush/LayoutGrid/ShieldCheck/Braces + 激活下划线）修复**页签头被内容 100% 高压扁**（头部 `flex_shrink_0` + 常规/配色/预览内容根 `size_full`→`flex_1().min_h_0()`）；工程信息卡语义色状态值 + hover 行；表单行 hover、分区头强调条统一（工程信息/元数据/样式/配色方案/bg_block/校验页）；校验页计数药丸 + 错误红点/兼容蓝点；bg type chips 与 Select chips 统一样式。E2E：明暗主题切换（面板 Enter 执行外观命令）、↑↓ 选择、启动屏/工作台/设置/矩阵/校验/配色截图点检通过。四连：42 套件全过（`preview_perf_budgets` 并行下偶发抖动、单跑过）/ fmt / clippy 0 告警 / wasm OK。

> 续作（2026-12-25，第五批 · 补）：修复**配色方案表单不显值**——方案下拉选项含基座方案（22 个），但表单指针解析只走 `cfg_value()`（custom-only），基座方案（lavender_purple 等）全部解析为空。新增 `cfg_display()`（基座 ∪ custom 深合并，custom 逐字段覆盖；`deep_merge` 递归）供常规/配色/外观三个页签**显示**，写回仍走 custom（覆盖语义不变）；`theme_scheme_select` 渲染期 `set_selected_index` 后补 `cx.notify()`（否则下拉显示滞后于 `scheme_edit`）。E2E：选 lavender_purple → 方案名称「薰衣草紫」+ 主题强调色 0x008F73E2/特殊键底色带色样正确回显。

> 续作（2026-12-25，第五批 · 补2）：**配色页打磨 + 预览候选栏 + 模式收敛**。(1) 滚动卡顿修复：`sample` 定位 toml_edit 热点 → `Catalog::builtin()` OnceLock 进程缓存（表单行不再每次重解析两份 TOML）+ `theme_synced` 守卫防渲染期 set+notify 循环，滚 30 格采样空闲渲染 0 次、滚动 3 次，用户确认流畅。(2) **自绘无级调色盘** `color_widget`（替换 gpui-component 格子色板）：色块触发器（当前值色样）+ `Popover(BottomRight)` + 2D 饱和/明度渐变面（十字标记、按下/拖拽取色）+ 6 段 hue 条 + featured 常用色行；`ColorPickerState` 仅作值容器（拖拽 → `update_color` → Change → hex 写回）。(3) **动态配色方案只读**：按 `/color_schemes/{id}/dynamic_color`（id=="dynamic" 兜底）判定 → 方案表单行渲染文本值（含色样）+ bg_block chips 禁点 + 只读提示条；`dynamic_color` 字段行**恒隐藏**（仅动态方案有意义，要改走 YAML）。(4) **候选栏**：`keyboard_crop_rect` 取景并入 candidate_bar 层包围盒（此前 Keyboard 取景把候选栏裁掉）；舞台「候选栏：示例/空闲」分段——空闲态渲染品牌徽标（紫底 X）+ 三工具图标占位（开放配置后换真内容）；示例候选定为 你好/曦码/输入法。(5) **预览模式收敛为 Select**：舞台模式 seg、命令面板三个 Mode 命令、菜单三项、`set_mode` 全删（Static 留模板卡片用、Interactive 上屏调试价值低）；舞台默认 `PreviewMode::Select`。四连：42 套件 / fmt / clippy 0 告警 / wasm OK。

> 续作（2026-12-25，第五批 · 补3）：**表单实时保存 + 方案列表 custom 化**。(1) **自动保存**：`mutate_custom` / `commit_yaml` / 撤销重做 / 资源导入（两处）/ 恢复缓冲恢复 → `schedule_save`——代号计数合并高频变化（调色盘拖拽逐帧提交只写一次），600ms 防抖后台写盘（`save_project`：custom + project.toml），写完代号仍最新且内容未变才清脏 + 清恢复缓冲；未命名工程留内存由 ⌘S 另存。脏标记 ● 退化为「未落盘窗口/无目录」语义。E2E 插桩验证：粘贴 → Enter/blur 提交 → 600ms 落盘（E2E 注意：粘贴后首个按键被 IME 吞、`IMKCFRunLoopWakeUpReliable` 告警，回车按两次；cliclick 字符键不存在，⌘A/⌘V 用 osascript keystroke 投递）。(2) **方案列表 custom 化**：`scheme_options` 原为 基座∪custom——基座 `fixtures/xime/base/xime.yaml` 自带 22 个框架方案（lavender_purple 等），灌进舞台/检查器下拉并从基座加载显示值；改为 **custom 声明才进列表**（`dynamic` 防御性剔除——Xime 运行时保留方案），空 custom → 「Please select」+「选中或新建方案后编辑颜色」占位、舞台只剩「默认」；`unique_scheme_id` 新建/复制保留 `dynamic` id（基座方案想编辑/预览需先声明覆盖）。基座仍服务 `cfg_display` 深合并与预览调色。四连：42 套件 / fmt / clippy 0 告警 / wasm OK。

> 续作（2026-12-25，第五批 · 补4）：修复 **blur 提交读回旧值**——`sync_input` 原按「未聚焦即重置回配置值」同步，但失焦与 Blur 事件派发存在竞态：焦点先丢 → 中间穿插渲染把输入框重置 → Blur 后才提交，提交读到的已是旧值（E2E：粘贴「薰衣草紫·自动」→ blur 落盘却是「薰衣草紫」）。改为 `form_synced`（pointer → 上次同步的来源文本）：**来源变化才回写**，失焦不再重置；用户输入中的值留给 blur 提交（外部改动 YAML/模板套用/提交后显示源变化仍正常刷新）。E2E：新建方案 → 粘贴 → 点空白失焦 → 600ms 后文件含粘贴值 ✓。

> 续作（2026-12-25，第五批 · 补5）：修复 **检查器改方案颜色预览不动**——`resolve_palette` 优先级 stage_scheme 覆盖 > style 引用 > 首个方案，检查器选/建方案只改 `scheme_edit`，舞台停在「默认」解析到基座首个方案 → 改强调色预览无变化。修法：**检查器方案选择（`theme_scheme_select` Confirm）/ 新建 / 复制 / 删除 / 校验路径跳转（`jump_to_path`）→ 同步 `stage_scheme` + `sync_preview`**，舞台预览实时跟随编辑中方案。E2E：新建 scheme_2 → 主题强调色 0xFF3366CC → blur 提交 → 舞台候选选中底色/文字即时变橙红 + 落盘 ✓。

> 续作（2026-12-25，第五批 · 补6）：**颜色落盘十六进制 + hue 单位修正**。(1) 调色盘选色落盘是**十进制**（featured 品牌蓝 0x006FEE 写成 `28654`）——值对但不可读，与基座 YAML `0x8F73E2` 风格不一致。`value_to_yaml` 后处理：键名以 `color` 结尾的 0..=0xFFFFFFFF 整数 → `0x` 十六进制（≤0xFFFFFF 六位、含 alpha 八位；`dynamic_color: true` 等解析失败原样），回读同值（roundtrip 测试 `color_keys_emit_hex`）。(2) **hue 单位错配**：gpui `Hsla.h` 为 0..1 归一制（yaml "range from 0 to 1"，`to_rgb` 按 `h*6` 定段），`pick_hue` 却写**度**（`*360.`）→ 拖 hue 条产出超范围垃圾色、hue 标记 `cur.h/360*W` 恒贴左缘。改 `pick_hue` 存 0..1、标记 `cur.h * W`。E2E：featured 品牌蓝 → `primary_color: 0x006FEE` 落盘 ✓。四连：43 套件（+1）/ fmt / clippy 0 告警 / wasm OK。

> 续作（2026-12-25，第五批 · 补7）：**BGRA 通道对调修复 + rows flow 风格 + hex 规则放宽 + 基座方案复制**。(1) 排查「选蓝方案舞台渲染成橙」——场景/CLI/层哈希三层全对，最终锁定 **gpui `RenderImage` 纹理约定 BGRA**（官方 doc "in BGRA format"）而 `Frame::new(img)` 喂的是 image crate RGBA → R/B 对调（蓝 0x6FEE 显橙 0xDC730F）。新增 `frame_bgra()`（chunks_mut(4) swap(0,2)）统一主帧（build.rs）与 overlay（lib.rs）两处构造点。E2E：stage 特殊键/选中底 (208,225,250) 浅蓝 ✓。(2) **rows 折叠 flow 风格**（模板同款 `- [q, w, e, …]`）：`value_to_yaml` 后处理 `flow_sequences`——块式嵌套序列递归折叠为一行 flow（含 T9 三维合并键 `[[q, w], [e, r]]`），映射项/块标量/含冒号值安全退出原样；输出项缩进 +2 对齐模板手写风格；roundtrip 同值（测试 `rows_fold_to_flow_style`）。(3) **hex 规则 `ends_with("color")` → `contains("color")`**：`color_dark` / `special_key_bg_color_dark` 等后缀变体不再漏转十进制（测试扩 `_dark` 嵌套断言）。(4) **基座方案一键复制**：配色栏 Import 按钮 + Popover 基座方案列表（id + 名，`dynamic` 不列，OnceLock 缓存），点选整案复制进 custom（同 id 覆盖）→ `scheme_edit`/`stage_scheme` 同步 + 预览跟随；`SwatchTrigger` 提升 pub(super) 复用。E2E：单弹层单方案 `lavender_purple`、四色键全 hex 落盘、舞台薰衣草紫实时跟随 ✓。四连：42 套件 / fmt / clippy 0 告警 / wasm OK。

> 续作（2026-12-25，第五批 · 补8）：**检查器页签 tooltip + 方案栏收敛**。(1) **页签行 Div → ghost Button**（Button 自带 `.tooltip()`，裸 Div 没有）：七图标全挂提示——预览/常规/配色方案/外观/布局/校验/YAML 源码；激活下划线保留。语义澄清：外观 = 键盘级整体默认（按键底色/文字、键盘背景、阴影、字体 sections），配色方案 = `color_schemes` 命名录色盘（可引用/新建/复制/删除）。(2) **方案栏 4 图标 → 3**：基座复制（Import）与 + 新建留栏，复制/删除收进 ⋯（Ellipsis）Popover 菜单（文字标签 + 删除危险色 `err_color()`）；`scheme_more_pop` 状态位。E2E：外观 tooltip ✓、⋯ 复制方案 → `lavender_purple_2` 落盘（53 行）✓、⋯ 删除 → 45 行复原 ✓。**E2E 踩坑注记**：页签 Button 化后 x 坐标位移（间距 33→30、起点左移）；⋯ 菜单 BottomRight 上展，行 1 y≈138（页签行重叠区，菜单在上层）；终端窗口会抢窗口层——每批点击前 osascript 抬窗；y≈102 一带是 TitleBar（曾误点「最新」版本下拉）。四连：42 套件 / fmt / clippy 0 告警 / wasm OK。

> 续作（2026-12-25，第五批 · 补8 续 · 外观页签功能 E2E）：外观（Paintbrush）tab 全链路验证通过——(1) 页签切换渲染键盘颜色 16 字段 ✓；(2) 按键底色（浅色）粘贴 `0xFFD8A8` → blur 提交 → `keyboard.qwerty.colors.key_bg_color: 0xFFD8A8` hex 落盘 ✓；(3) **舞台实时跟随**（键底暖杏色）✓；(4) × 清除 → 再聚焦失焦提交 → 空值剪枝（`colors: {}`）+ 舞台复原白色 ✓。**小遗留**：空 map 未整块剪掉（`colors: {}` 残留，Xime 语义无害，纯观感）。**E2E 坐标注记**：表单输入框中心 (1410,245)、× 清除钮 (1502,236)——x 差 90px、y 差 17px 就全落空；× 点击自身会先触发 blur（提交旧值）再清空，清空后需再一轮聚焦→失焦才提交；cliclick 无滚轮、拖拽不滚 GPUI 面板。

> 续作（2026-12-25，第五批 · 补9）：**舞台头明暗快速切换 + 暗态方案解析修复**。(1) 舞台顶栏右侧新增 [☀ 浅色 | ☾ 深色] 两态分段（`stage_dark_seg`：muted 底药丸容器 + 激活段 background 底/前景色），点击即 `stage_dark` + `sync_preview`——此前明暗切换藏在检查器预览工具条的「明暗」三态段里。「跟随系统」不在此分段（两态都不亮），仍走预览工具条。E2E：深色 → 舞台全暗（画布/键底/候选栏）+ 段高亮 ✓、浅色 → 复原 ✓。(2) **暗态 primary 丢失修复**：基座 `style.color_scheme` **分模式引用**（base: `light: lavender_purple` / `dark: slate_gray`，Xime 框架默认）；舞台 `stage_scheme=None`（重启后）时解析落 style 引用——light 恰好撞对 lavender_purple，**dark 换成 slate_gray 灰 primary**，编辑中方案色全丢。`apply_open` 补默认：`stage_scheme` 空且有 custom 方案 → 取首个（对齐检查器默认选择；select 回显自动跟随）。CLI 双证：`--dark dark` 无 scheme 场景零紫色 fill（slate accent 同灰不可见）/ 加 `--scheme` → `0x8673C7`=darken(0x8D79D1,0.95) 回来。E2E：重启 → 深色 → 你好选中底紫调 + shift 0x8D79D1 紫 ✓。**E2E 坐标注记**：读图截屏缩放比不同导致目测坐标漂移（1440 宽 vs 1080 宽裁剪图显示比例各异）——以**同批小裁剪图**定坐标最稳（舞台头分段实际在 (820/872,133)）。四连：42 套件 / fmt / clippy 0 告警 / wasm OK。

> 续作（2026-12-25，第五批 · 补10）：**预览图标真机同源 + 键帽内容对齐 Xime**。(1) **图标 SVG 文件化**：`crates/xime-keyboard-render/src/icons/*.svg` = npm `@material-design-icons/svg` 0.14.15 filled 变体（Apache-2.0，LICENSE 随目录；重新同步 = 从包复制），`include_str!` 编译期嵌入零运行时依赖（WASM 友好）；`d` 属性走内置迷你解析器（M/L/H/V/C/S/Q/T/Z/A 相对式，弧线 SVG F.6 端点→中心参数化三次逼近；解析器四修：数字间空白、行尾 Z 吞参、循环头空白吞命令字符致绝对 (0,0)、**无分隔双数吞并**——`c-.08.66-.14` 是 −.08/.66/−.14 三数，旧扫描「数字或 .」把 `-.08.66` 吞成单 token → parse 失败归 0 → 后续数值整体错位（language 唯一中弹：黑圆实心；修法 = SVG 数字语法最多一个小数点 + 弧线旗标按规范**单字符** 0/1）。真机对位（Xime `KeyboardLayout.kt` FunctionKeyCell 全清单核对，subagent 扫源）：shift OFF = keyboard_control_key ⌃（Xime ShiftCapsKeyButton TwoTone 同源轮廓，**非经典 ⇧**）、shift_caps/caps = keyboard_capslock、delete = backspace（X 挖空 nonzero 绕向）、space = space_bar、earth = language、symbol = keyboard_alt、emoji = emoji_emotions、voice = mic、cursor = keyboard_arrow_left/right、back = arrow_back。(2) **24×24 设计视口整格缩放**：`render_icon` 由 bounds 撑满改 `/24.0`——小字形（⌃/箭头）不再被拉伸放大（Xime iconSize 20dp 整格规则）；图标 20dp 固定不随 contentScale。(3) **键帽提示对齐**（Xime KeyButton.kt 三件套）：图标键（delete）**单提示槽** swipeText「清空」（swipe_right label 兜底；上/下 label 只进气泡不上键帽——此前「上滑清空/下滑撤回」被 2 字截断画上了键帽）；文本键上滑 ≤4 字/Medium/alpha 0.6、下滑 ≤4 字/Normal/alpha 0.5（去 CJK×0.85）、左右 ≤3 字；`text_node_alpha` 砍掉（8 参超限）改 `text_node` + `apply_alpha` 包色。(4) **enter 文本化**（EnterCell 是文本键非图标）：builtin_icon 去 enter → 「确定」（tap.label 可覆盖）；open_symbols → 文本「符号」。黄金像素 BLESS 重生成（16K px 图标换形）。(5) **language 图标黑圆修复**：解析器数字扫描「数字或 `.`」把无分隔双数 `-.08.66`（= −.08/.66 两数）吞成单 token → parse 失败归 0 → 参数错位、子路径塌成实心圆（nonzero/evenodd 同黑，与 SVG 数据无关——npm 原文件逐字节 SAME）；修 = SVG 数字语法最多一个小数点 + 弧旗标单字符 0/1。(6) **预览档高度插曲（800 试改→实测回退 640）**：「确定」18sp 观感偏大逐项排查与 Xime 全同源（EnterCell 18sp Normal、enter 权重 1.2/7.2 = 56.3dp、墨迹 34×16dp），曾误判「640 档是老机型」提到 360×800——键宽被 360dp 定死、行高随 35% 屏高比例拉长，键高 61.5dp 变竖长条（高宽比 1.97）。**真机截图实证**（`xime-layouts/previews/src/xime_default.png` 1272×2800 像素量测：键 110.5px 宽、行距 187px、屏高 2800px；按 360dp 宽反推 density 3.533 → 键宽 31.3dp、行距 53dp、设备 360×792dp）与 640 档（31.2 / 54）**几乎全同**——Xime 行等高 `Modifier.weight(1f)`，640 档键形即真机键形；「确定」在真机同为 18sp。回退三处（`PreviewContext::default` / `device_dims` / `PreviewProps::default`）+ 黄金 1920 回 BLESSL + `renders_solid_rect` 断言。**教训**：定预览档要宽高一起对（真机屏高 ÷ 宽比例），单动一个轴键形就崩。E2E：⌃ 正常尺寸 / delete 键帽仅「清空」/ enter「确定」文本 / 空格双文案（中位方案名 + 左下角「空格」）/ 地球键镂空 / 360×800 真机比例 ✓。四连：42 套件 / fmt / clippy 0 告警 / wasm OK。

> 续作（2026-12-25，第五批 · 补11）：**候选栏底色接入（Xime afb2dd43 ↔ 生成器同构）**。真源考据：Xime 旧版 `candidate_bar_bg_color` 是**死字段**——`keyboard.colors`（KeyboardColorsConfig）只有 8 字段没它；`ColorSchemeEntry` 有字段+深合并但消费链已断（theme `candidateBarBgLight = kbdBg` 直接赋键盘背景、`getCandidateBarBackgroundColor` 全仓零调用、渲染端 `CandidateBarVisuals.backgroundColor = Transparent`）。**用户 Xime 侧接入**（afb2dd43）：两级字段（KeyboardColorsConfig +2 / Entry 补 `_dark` SerialName / Partial+parse+tiered）→ `resolveCandidateBarBgColor(entry)` 专用解析（顺带修动态路径被 keyboard_background 顶掉的语义 bug、DynamicThemes 删 neutral 硬编码）→ theme 默认 **Transparent** → getter 三级回退（scheme 非透明 → 全局 → 透明）→ 消费点 KeyboardView visuals / Service 紧凑条 / 设置色块+预览。评审要点：Transparent 哨兵安全（配置 hex 必带 alpha FF）。**生成器侧**：`palette.rs` + `candidate_bar_bg = pick(candidate_bar_bg_color(_dark))`（pick = scheme > 全局，与 Xime 同构）+ `candidate.rs` `push_bar_bg`（普通/空闲两态，有值才画全宽 rect）；测试 `candidate_bar_bg_two_tier`（未配置不画 / 全局明暗 / scheme 压过全局 / **scheme 无字段回退全局**——考据发现：暗态 base `style.color_scheme.dark = slate_gray` 无候选字段，正确回退全局暗色，实现没错是测试期望值先错）。之前「keyboard.colors 死项 4 个」剩 keyboard_bg×2 仍死（Xime 未接）。四连：42 套件 / fmt / clippy 0 / wasm OK；E2E：adcdtest 0xDB9A9A 粉栏 ✓。

> 续作（2026-12-25，第五批 · 补12）：**空格方案名 + 键面大小写对齐 Xime**。(1) **空格键中央重复「空格」**：SpaceKey 中央 = `if (isAsciiMode) "English" else schemaName`（引擎方案显示名，KeyboardLayout:2490 14sp）；我们兜底写成 `ctx.language.unwrap_or("空格")` → 无 language 工程中央/左下双「空格」。修 = 中文态固定兜底「明月拼音」（luna_pinyin 内置默认方案；静态预览无引擎，schema_name 可配置留后续检查器批次）。(2) **字母键面大小写**：Xime 双规则——中文态 `getKeyDisplayLabel`：无 label 回退 **id 大写**、label 含字母**一律全大写**（真机截图 shift-off 键面 Q W E R T Y）；ascii 态 `asciiKeyFaceText`：提交值**跟随 shift**（按下转大写），显式 label ≠ 提交值（忽略大小写）保留原样。实现：rows.rs 文本键分支 label 算完接大小写变换（中文 any-alphabetic → to_uppercase；ascii + shifted + label 无显式覆盖 → to_uppercase）。黄金像素 BLESS（键面换大写 + 空格文案）。E2E：A B C… 大写 / 空格「明月拼音」+ 左下「空格」✓。四连：42 套件 / fmt / clippy 0 / wasm OK。

> 续作（2026-12-25，第五批 · 补13）：**检查器配色分层 + 布局页优化**。**(1) 配色方案页签分层**：此前方案级 17 字段平铺一段「颜色」、全局后备（keyboard.colors 12 项）藏在外观页签——两层关系不可见。改 = 配色页签拆两段：「方案级 · color_schemes.{id}」（17 字段 + 3 bg 块）→「全局后备 · keyboard.colors」（12 项），顶注「解析顺序：方案级 → 全局后备 → 内置默认」；`render_form_sections` 加 `header`（同页多段只出一次工具条）+ `headings`（逐段标题覆盖）参数；**行内来源徽标**：方案级字段在全局有同名键时标注生效层——「方案」（accent 底，压过全局）/「全局」（muted 底，兜底中），仅两层都有该键才出（消歧）。**(2) 布局页 chips 单行化**：行卡片 chips 缺 `flex_row`——id/◀/▶/✕ 竖堆三行（每格 ~60px 高）；改单行药丸（id + 三操作横排，py 2px）。**(3) padding 基线统一**：右列控件 `w(172) + justify_end`（输入框/分段钮右缘对齐）；body 级缩进统一 0.5rem（段级 6 字段包 `px(0.25)` + form_row 0.25；侧列/行卡片/添加行/新键输入本就 0.5）；动作预设 bar 补 `px(0.75)`（块区基线）。**(4) 段类型 → 布局类型下拉**：5 choice 按钮组折行错位 → Select 下拉（已知 5 ∪ 配置出现 ∪ 当前值）+「＋ 自定义类型」输入（Enter 提交 `commit_sec_type`，同 layout_new_key 惯例不清空）；命名：**type = 段的渲染形态**（full 全键盘/t9/笔画/手写/columns 面板三列，Xime SECTION_TYPE_*），`layout.rows` = 键面布局（行列键位）——「键盘布局」一词已被 layout/向导预设占用，故叫「布局类型」。四连：42 套件 / fmt / clippy 0 / wasm OK。

> 续作（2026-12-25，第五批 · 补14）：**布局页交互重做 + padding 基线**。**(1) 行 chips 拖放**：裸药丸 chip（去掉每枚 ◀▶✕ 三操作）——`ChipDrag{ri,ei,id}` 载荷 + `ChipGhost` 虚影，`chip.interactivity().on_drag/on_drop`（**坑：Div 没有 on_drag 方法/fluent 不解析，必须走 `Interactivity` 固有 API**；`on_drop` 同理）；同行 drop = swap 换位，跨行 drop = 源摘除 + 目标行插入（`chip_drop`）。**(2) 操作收进选中条**：点击 chip 选中（高亮描边）→ 行下方出操作条「id ◀ ▶ ✕」（`chip_shift`/`chip_del`）；操作不再常驻占宽。**(3) 行内添加**：行尾 ＋ → 内联输入（Enter 提交到该行，`layout_row_add`），✕ 收起；底部「新键 id」输入保留（插入选中行/侧列）。**(4) 纵排表单**：`form_row` 由「左标签+右 172px 控件」改纵排（标签→描述→全宽控件）——330px 窄面板里右侧定宽列把输入框压成短条；「参考列数」→「uniform 列数」（对齐 Xime layout.columns 语义）。**(5) padding 基线 0.5rem**：行卡片包 `px(0.25)`（边框与 fields 基线齐）+ 卡间 `pb(0.25)`；head「键盘段」/动作预设 bar/keys chips/检查器 body 由 0.75 归 0.5。四连：42 套件 / fmt / clippy 0 / wasm OK；E2E 拖拽换位 + 选中操作条 + 基线对齐 ✓。

> 续作（2026-12-25，第五批 · 补15）：**YAML 源码迁中栏 + 真高亮**。此前中栏「YAML」视图是只读卡片（提示去右栏 `{ }` 页签编辑）、右栏 330px 窄条里塞真编辑器——源码的家应在宽画布。改：**中栏 YAML 视图升级为编辑器**（`render_inspector_yaml` 整体迁 stage.rs——格式化消费/非聚焦跟随 custom_text/标题栏放「格式化 + N 错 N 警 + 与表单双向同步」/主体 `Editor`）；**右栏 `InspectorTab::Yaml` 页签删除**（7→6；命令面板「原始 YAML」改向 `stage_yaml = true`；左栏文件树点 custom 文件同理）；**高亮真源**：workspace 此前无 tree-sitter/syntect 后端 → `language("yaml")` 是零高亮裸文本，gpui-kit 加 feature `tree-sitter-yaml`（→ gpui-component tree-sitter 后端）后 key/字符串/符号分色 + 行号；**入口直达**：舞台工具条「布局」下拉右侧加「键盘 | YAML」分段开关（不藏下拉/命令面板里——下拉自动化点不开、面板路线太长）。E2E：分段切换/编辑器高亮/输入 commit→1 错→⌘Z→0 错 全链路 ✓。四连：42 套件 / fmt / clippy 0 / wasm OK。

> 续作（2026-12-25，第五批 · 补16）：**工具条门控 + 主题下拉 + 解析错误单行化**。(1) **舞台工具条分层**：明暗段/预览态设备 pill/布局下拉属键盘视图，`if !stage_yaml` 门控；YAML 视图只留「键盘 | YAML」分段开关；布局下拉 views 去掉 YAML 项（由分段开关切换）。(2) **常规页签浅色/深色主题下拉**：`style.color_scheme.{light,dark}` 从手输 id 改 `Select`（`style_theme_select`——选项 = **用户添加的方案**（`scheme_options` = custom `color_schemes` 键；基座池是框架调色板不进列表，没添加过就空列表空选中）；回显值不在列表 → 无选中）；选中 → `apply_style_theme` 写配置 + 当前明暗与所编辑模式一致时同步舞台方案（预览即时可见）。**(3) 解析错误单行化**：saphyr 解析错误带多行代码框（错误行 + `-->` 定位 + 上下行摘录），预览错误条/状态栏/校验行原样铺出——多行块从左栏溢到中栏还重复两份。修 = `ConfigError::summary()` 取首个非空行；build.rs 三个 fail 站点（custom 解析/基座解析）、desktop revalidate Err 消息全部摘要化；预览错误条加 `overflow_hidden + whitespace_nowrap + text_ellipsis` 兜底（完整信息在校验页签/CLI `--json`）。复现排查：adcdtest `color_schemes:` 键被 YAML 编辑器事故性删成 `  :`（null 键）——核心 round-trip/apply_set 复现均稳定，非核心 bug；坏文件恰好当错误显示回归 fixture。回归测试 `config_error_summary_single_line`。(4) **平台多选 + harmonyOS**：`metadata.platform` 从单选项改多选 pill（`commit_platform`——0 清除 / 1 标量回写 Xime 原生形态 / ≥2 数组）；descriptor options 加 `harmonyos`；validator 接受标量或数组、未知值才告警（测试 `platform_scalar_array_warns`）。(5) **表单行单行化**：form_row 从纵排（标签→描述→全宽控件）改「左标签定列 112pt（长标签自然换行）+ 右控件自适应」；**描述次级文本不再渲染**（要说明走 YAML/描述列）；PC 生效四字段（font_size/candidate_count/show_code_hint/horizontal，`PC_ONLY_FORM_PATHS` 跳过）+ **高级段**（邻键纠错/模糊拼音，常规 titles 收成 `["metadata","style"]`）不进右栏——descriptor 保留走 YAML/CLI。(6) **显示模式 radio 单选**：0/1/2 pill+提示 → `RadioGroup::horizontal`（浅色/深色/跟随，受控 selected_index，点击 `commit_form_field`；「跟随」短标签 + `.small()` 尺寸——默认尺寸项宽超控件列会折行）；**数字落盘修复**——数值型 Select 的整数保持原来只在 cur 已是 Number 时生效，缺省首写落成字符串 `"0"`；扩为「cur Number **或选项全数字**」→ `dark_mode: 1` 整数落盘。四连：workspace 全绿 / fmt / clippy 0 / wasm OK。(7) **布局下拉去 `*_tablet` 休眠段**：选中 `qwerty_tablet`（手机档）→ resolved 已剔 tablet 段 → `select_section` 落空**静默回退 qwerty**——画出别的段（用户报「只有全键盘正常，其他没对齐」；离屏 hit_rect 逐段比对 Xime 真源 `rowWidthFraction` 全部吻合：uniform 9/10 居中、功能键行 stretch、t9 0.8/3.4/0.8、行内相对宽度——唯一下拉列表把设备变体当独立页）。修 = `sections_of` 过滤 `_tablet` 后缀（平板档由 `select_section` 自动换段）。排查手法：section 逐段离屏 dump `hit_rect` 按行分组（无 E2E 不抢焦点）。四连复跑 308 全过。(8) **矮键 hint 溢出键帽**：横屏（640×360）行高压到 39.5dp，上/下滑 hint 仍按 54dp 键偏移定位（`cap.y + cap.h/2 − hint_offset − hint_size`）→ 符号/上滑提示飘到键帽上方（用户报「溢出键帽」）。修 = `rows.rs` 三处 hint y 钳进帽内（`up_y = max(…, cap.y+1)`、`down_y = min(…, cap.y+cap.h−hint_h−1)`）；竖屏 golden 同步 bless（hint 从帽顶外收进帽内更正确）。排查 = base+custom 合并横屏离屏 dump 复现（另确认 `*_tablet` 回退渲染内容 = custom qwerty，几何本身 9/10 居中对）。四连全绿 + 重启。(9) **平板功能键图标补全**：`builtin_icon` 只映射 shift/caps/delete/earth——tab/emoji/cursor_left/cursor_right/voice/symbol/back 全空白键帽（用户平板截图报出）。真源 Xime KeyboardLayout.kt：tab→KeyboardTab、open_symbols→PanelTextCell(icon "symbol")→KeyboardAlt。修 = `IconId` 加 `Tab`（icons.rs 接回 `keyboard_tab.svg`——原先被挪用给 OpenSymbols；OpenSymbols 改映 Symbol/keyboard_alt）；`icon_for` 加 `"tab"`；`builtin_icon` 补 tab/emoji/voice/symbol/cursor_left/cursor_right/back|back_right。离屏平板 dump：→|/⇪/☺/‹› 全对上。四连全绿 + 重启。(10) **T9 键面语义对齐**（用户平板九键截图）：base+custom 平板离屏 dump 比对 Xime T9KeyboardLayout.kt——几何/轨道/角标/左栏 side_symbols（基座 ，。？！% 五项 32dp 堆叠）全对，差两处键面：① number 格 Xime text="123"，我们走 `fn_text_default` 落了 "?123"（mode_change 才是 ?123）；② space 键 Xime T9SpaceKey = **方案名居中 + 左下「空格」小标**（同 qwerty 空格键帽），我们只画了「空格」13sp。修 = t9.rs 功能键分支：`space` 抄 rows.rs 空格块（方案名/English + 空格 10sp α0.3），其余 fn `number` 特判 "123"。四连全绿 + 重启。(11) **面板键帽 special 底色对齐**（用户：九键/数字键盘底色全紫）：三个 builder 都用「除空格全 special」的偷懒判定 → 数字/笔画/运算符键全成 special 淡紫。Xime 真源逐文件核对——T9 `KeyCell` 分发：special 仅 **delete/clear/enter/symbol**，DigitKey/number/space/earth/CustomKey 全 `keyBackgroundColor`，CandidatesPanel 普通底；Stroke：sidePanel 普通底、符号键/delete/clear/enter special；Panel（columns 数字面板）`PanelKeyCell`：值键普通底，FunctionKeyCell/PanelBackCell/PanelTextCell(number/open_symbols/space_bar) special。修 = t9.rs `special = matches!(delete|clear|enter|symbol)` + candidates 面板 false；stroke.rs 左栏面板 false；columns.rs special 集 = back|back_right|delete|emoji|enter|open_symbols|space_bar。离屏 t9/stroke/number 平板三图比对：白底键/special/深 delete 全对上。四连全绿 + 重启。(12) **符号面板键面文案漏 id**（用户：`OPE…`/`NUM…`/`SPACE_KEY`/`ENTER`）：面板 fn 键走了「tap label 优先、否则键面 = id」——基座 tap value 是裸 id → 原始 id 上键面。Xime 真源两级：值键 `PanelTextCell` **硬编码内置文本**（number=123/open_symbols=符号/space_bar=空格，配置 label 不上键面）；其余 `FunctionKeyCell`/`EnterCell` = tap label 优先、内置文案兜底（enter→确定）。修 = rows.rs 面板 fn 文案分两级 + `fn_text_default` 拆 `number`→"123"（mode_change 才是 ?123）；columns.rs 同款硬编码集。离屏符号平板：→|/⇪/确定/符号/123/空格/‹› 全对上。四连全绿 + 重启。(13) **预览点键 → 右栏按键检查器联动**（用户需求）：链路本就大半在（`PreviewEvent::KeySelected` → `jump_to_path` → Layout 页签 chip 选中），断在三处——① `KeySelected` 只在 Select 模式发，舞台默认**模拟态**点键只跑动作不选中；② `jump_to_path` 只在 custom `layout.rows` 里找 chip，面板/T9/笔画固定行/基座键全落空 → 检查器空；③ keys chip 点击三连赋值（`layout_key=Some → layout_sel=None → layout_key=None`）把自己清了。修 = machine tap 即 `selected_key`（两模式）；组件发事件去 Select 门控（`!= Static`）；`jump_to_path` rows 落空 → `layout_key = Some(kid)` 按 id 直开检查器；chip 点击去掉末行清空；「收起 ✕」补清 `layout_key`；**键检查器上移**到键盘段选择正下方（点键跳转免滚过行列表）。四连全绿 + 重启。(14) **点键聚焦视图**（用户：跳布局页签后键盘段/行对齐/布局模式陪跑——点键时早就知道段了；两种视图混一起）：`key_focus` 状态——`PreviewEvent::KeySelected` 设聚焦，`render_inspector_layout` 聚焦分支**只出该键检查器**（无键盘段下拉/行列表/段字段；head 置空 div）；「收起 ✕」清聚焦回完整结构页；手动切页签/段下拉切换清聚焦。tablet 段收编：`jump_to_path` 段名认 custom 里的 `*_tablet`（下拉过滤但预览点平板键 pointer 指它）；键盘段下拉项 = sections ∪ custom tablet 段；`layout_sec` 改认 `layout_section_items`（修 cfg_value &mut 借用）。四连全绿 + 重启。(15) **动作枚举下拉 + ⓘ 描述提示**：手势槽 action 原为手输文本——改 Select（`gesture::GESTURE_ACTIONS` 30 项 ∪ 当前值防吞自定义/未知动作）。「组合语义（literal=字面提交）」「预设引用（keyboard.actions 预设名…）」长标签挤爆 112pt 标签列打架——`form_row` 标签列加 **ⓘ ghost Button tooltip**（页签图标同款；desc 参数复活：非空才渲染，长说明不再占标签列），槽位字段短标签化（组合语义/预设引用/图标，解释归 desc）。踩坑：`Div::tooltip` 是 builder 闭包签名——用 Button 的 SharedString 版；`when` 闭包参数遮蔽 `d`（FieldDescriptor→Div）要提前 clone。(16) **长枚举 Select 真下拉**（用户：30 项动作全铺成 pills 墙）：`form_row` 的 Select 分支带 options 一直渲染**内联 pills**（2-4 项快捷切换合适，动作 30 项铺满面板）——加阈值分流：`opts.len() > 6` → 真下拉（per-path `form_selects` 懒建 `SelectState<Vec<String>>` + 订阅 Confirm → `commit_form_field`；选项快照去重 set_items；回显 `selected_value` 定位）；短枚举保持 pills。踩坑：`SelectEvent` 带泛型参数 `<Vec<String>>`；`Context::subscribe` 闭包第二参**按值** `Entity<T>`（非 `&Entity`）；clippy type_complexity 加 allow。(17) **气泡 Boolean → Switch**（用户：真假 pill 对不像开关）：`FieldType::Boolean` 从「真/假」双 pill 改 gpui-kit `Switch`（stage 输出区同款 `.small()` 受控式）——未配置 = 默认开（bubble 缺省 true）显示 checked，拨动才显式落盘 true/false（原 pill 未配置时两个都不亮）。四连全绿 + 重启。(18) **布局页签视觉收敛**（用户截图：太乱）——三处：① **布局类型**还是老「标签→描述→全宽控件」纵排块（描述挤进标签行被截断 + 常驻自定义输入行）→ 并成标准单行 form 行（ⓘ 描述 + Select，>6 项自动下拉），自定义类型输入只在当前值不在已知五类时出现（编辑非常规形态才需要）；死代码清掉（sec_type_select/sec_type_items 字段+订阅）；② **keys (0) 空 chip 行**不出；③ **未配置手势槽的「清除」**收起（没东西可清）。四连全绿 + 重启。(19) **表单行布局：label 优先 + 控件填充**——试错两轮：先给控件列 `max_w(190)` 上限 → 右边留死区；定稿 = label 列去 `w(112)` 定宽改 `flex_shrink_0` **按内容取宽**（label 优先），控件 `flex_1` **填充剩余**（无上限）。`form_row` 一处改全表单生效。四连全绿 + 重启。(20) **模拟态预览「动着动着不见」**：上轮 KeySelected 去 Select 门控引入的回潮——模拟态点**面板切换键**（123/符号）同拍连发 `PanelChanged`（机器面板切换 → 重建到面板段）+ `KeySelected` → `jump_to_path` 回写 `props.section` = 键所在段 + `stage_section` → **把刚切过去的面板顶回来**（双重建打架，键盘视图弹跳/丢失）。修 = `KeySelected` 按预览模式分流：**编辑态（Select）** 维持全跳（舞台+检查器跟随）；**模拟态** 只聚焦检查器（`key_focus` + `layout_section` + Layout 页签），不重置舞台段。四连全绿 + 重启。(21) **槽位枚举补齐**：组合语义 `composition`（gesture.rs 闭集 `literal`）与预设引用 `use`（custom `keyboard.actions` 预设名键 ∪ 当前值；空 → Select 分支回落手输）从 Text 手输改枚举 Select（`literal` 单项自动渲染切换 pill）。四连全绿 + 重启。(22) **导出到手机**（设备推送首版）：`xime-device-link` 落 LAN 实现——手搓最小 HTTP/1.1（Content-Length/chunked/EOF 三态）、主网卡 /24 + 回环扫 5000–5099（150ms 连接超时、3 连超时判死主机、线程 scope 并发）、`/config` 指纹验明（`app:"xime"` 优先 → `mode` 键回落）、`POST /upload` multipart（Xime 端只认 `filename=`）+ 回执解析；mock 服务测试 8 项（推送/发现/chunked/回执）。桌面侧：菜单「文件 → 导出到手机…」+ `Overlay::DevicePush` 对话框（自动扫描列表/选中/重扫/手填 URL 兜底/推送状态回执），阻塞网络走后台执行器。四连全绿（315）+ 重启。(23) **推送载荷统一 .xly**：用户见对话框还是 `xime.custom.yaml`——改推 `<工程名>.xly` 布局包（抽 `build_xly_bytes` 与导出对话框共用；Xime 端 /upload 路由 LAYOUT_PACKAGE 解压 rime/），底部文件行同步「布局包导入」；包字节数打开时算一次缓存（`device_pkg_bytes`）不逐帧打包。顺修 mock 测试并发竞争：单发 accept 被并行扫描连接抢掉 → 循环 accept + 线程 detach（`join` 等永远阻塞的 accept 会悬死）+ 返回实际绑定端口。四连全绿（315）+ 重启。

### 仍未完成（按优先级）
- [ ] **验证**：CI 上复核 `cargo test --workspace` / `clippy -- -D warnings` / `fmt --check` / wasm check 四连（本地 gpui 依赖需更新工具链）；桌面 UI E2E 点检
- [ ] 预览：GPUI driver 无头点击测试（gpui-kit/test-support proptest 依赖镜像问题）；窗口缩放/DPI 防抖；overlay 精灵级缓存；逐键无障碍状态（pressed/selected/shift）与手势分区元数据
- [ ] 4.1 遗留：Win/Linux 原生菜单壳（4.4 打包批）；桌面「另存为本地模板 / 重置为模板」UI；最近工程来源/时间与未打开工程右键菜单；导入结果详情弹窗；设备/明暗/模式快捷键绑定
- [ ] 4.2/4.3 遗留：编辑态选键定位到表单字段高亮（已跳布局/指针行）；YAML 编辑器定位到文本；特性矩阵分类筛选/通配路径跳转；按键级外观/音效表单、侧列新建、数组行 align、多行 label/compact 细节；T9/笔画提示与 locale；平板 number_tablet/qwerty_en_tablet 选择；手写 corner_radius；validator 错误/警告分级与警告路径；`PreviewContext.fonts` 族名映射
- [ ] 3.1 遗留：模板套用的自动「按当前版本降级预览」（当前仅详情提示不兼容 + 目标版本 Select）；远端模板索引入模板库列表/下载套用（当前仅设置页同步缓存）
- [x] 阶段 7：`device scan/push` + 桌面推送 UI 入口（TODO 7.2；M5 收口——CLI `device_cmds.rs` + `xime-workspace::device` 同源编排 + mock HTTP 测试；P2P/扫码/版本兼容门禁归后续）
- [ ] 其它：`xcg mcp` 包装（计划不承诺）
