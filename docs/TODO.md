# Xime Config Generator 重构 TODO

> 对应规划：`docs/refactor-plan.md`（详细设计与背景见该文档）。  
> 用法：完成一项勾一项 `- [x]`；部分完成可拆子项，不要直接勾父项。  
> 图例：`[ ]` 未开始 · `[x]` 已完成。

## 进度总览

- [ ] 阶段 0：调研与规格冻结
- [ ] 阶段 0.5：Web / Android 统一 GPUI 可行性 Spike
- [ ] 阶段 1：版本管理 + 配置核心增强
- [ ] 阶段 2：键盘核心 MVP（P0）
- [ ] 阶段 3：模板库、直接导入与布局包
- [ ] 阶段 4：桌面应用 MVP（GPUI Kit）
- [ ] 阶段 5：1.0 对齐硬化与发布
- [ ] 阶段 6：Web / Android 落地（按 0.5 结论）
- [ ] 阶段 7：设备推送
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
- [x] CLI：提供 AI 友好的 `tools/ximecgen-cli`（`--json`、stdin/stdout、ops 批量修改、校验、渲染预览 PNG、模板/导出、后续设备推送），与桌面共享核心库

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

- [ ] 盘点 `xime.yaml` 全部字段并映射到解析 / 合并 / 视觉 / 交互（0.3 素材已备：基座差分 627 路径，`version-diffs.json`）
- [ ] 整理 `KeysConfigHelper.kt` 全部配置数据结构与默认值
- [x] 整理 `KeyBinding.kt` 手势模型（tap / double_tap / long_press / 四向滑动 / 动作类型 / display）→ `docs/gesture-model.md`（数据结构/槽位默认/long_press 两写法/style-only 合并/功能键 id/告警全集，源码逐行核对）
- [ ] 整理 `ui/keyboard/*` 布局几何规则（行 / 键宽 / 间距 / 圆角 / 横屏 / 平板 / 面板 / T9 / 笔画 / 手写）
- [ ] 整理 `ui/theme/*` 配色派生规则（色值为 `0xAARRGGBB`、`_dark`、对比文字色、选中态、alpha/rim、背景）
- [ ] 整理字体配置查找规则（`key_font` / `key_label_font` / `candidate_font` / `comment_font`）
- [ ] 整理按键级外观（`keys.<id>.corner_radius/background/background_dark/text_color/text_color_dark`）与仅外观覆盖规则
- [ ] 整理平板档规则（`*_tablet` 段、`smallestWidth ≥ 600dp`、内衬 / 圆角 / 间距）
- [ ] 整理横屏规则（拆分行、阶梯缩进、紧凑字号、行距）
- [x] 整理怪癖清单：`common_symbols` vs `symbol` 键名、`style.font_size` 死字段、字号长度兜底、`mode_change` 目标记忆、`earth` 文案、`y`/`n` 解析等（`docs/config-quirks.md` #1–#20 全部补源码定位；`y`/`n` 解析核对：布尔字段走 `toBooleanStrictOrNull`，`y`/`n` 字符串保持字符串不转布尔，见 config-coverage #13）
- [ ] 整理候选栏样式与配色字段
- [ ] 填写 `docs/parity-matrix.md` 首批 P0/P1/P2 条目
- [ ] 核对 `docs/config-coverage.md`：逐字段对照最新 `xime.yaml` / `KeysConfigHelper.kt` / `KeyBinding.kt` / `KeyActionRegistry.kt` / `GestureAction.kt`，补齐类型、默认值、版本、平台、源码定位并转入 `docs/config-spec.md`（含旧版 `keyboard-config.html` 迁移差异）
- [x] 整理完整动作/命令权威表（GestureAction 全集 + command 全集 + 未知动作/命令降级告警）→ `docs/action-registry.md`（源码逐行核对：27 动作 + 9 命令闭集 + 域分类；config-coverage §0.11 与源码一致，`commit_literal_digit` 为内部动作）
- [ ] 整理 `keyboard.actions` 预设与 `{ use }` 引用语义（含未知预设告警）
- [ ] 整理 section `type` / 任意段名 / `schemas` 并集追加 / 多 T9 笔画变体规则
- [ ] 整理面板 `number`(columns: left/rows/right + 键柱) 与 `common_symbols`(full) 的布局、功能键 id、宽高/圆角规则
- [ ] 整理 `t9`（layout/keys/side_symbols/内置默认/外观限制）、`stroke`（标签 id/locale/side_symbols）、`handwriting`（键 id/外观）细节
- [ ] 整理颜色方案全部字段：三种 Background（keyboard/key/candidate_bar）、selected 变体、`dynamic_color`、派生/对比色规则
- [ ] 整理全局/字体/PC-only/非视觉字段：`keyboard.background`（含 `KeyboardGlassConfig` 怪癖）、`keyboard.key`（alpha/rim/覆盖）、`shadow.shape_radius`、`keyboard.fonts` 路径规则与 ChaiPUA 回退、`style` PC 字段与旧字体别名、`correction`/`fuzzy_pinyin`
- [x] 确认预览「编辑态 / 模拟态」交互定义并写入文档（`docs/scene-ir.md` §6.1：Static/Select/Interactive 三模式 + 事件语义，源自计划 §3.8.0/§3.9）
- [ ] 确认字体方案初稿（首版捆绑字体清单与许可）
- [ ] 确认 Android 路线：不做 JNI/Compose 预览；制定 GPUI Android 嵌入宿主 spike 用例与门槛（见阶段 0.5）

### 0.3 版本与特性调研

- [x] 拉取 Xime git 标签、发布日期与提交历史（稳定 tag 表见 `docs/research/03-version-feature-matrix.md` §1；上游 `~/StudioProjects/Xime` 本地镜像）
- [x] 对比各版本 `xime.yaml` 差异，整理新增 / 改名 / 删除 / 默认值变化字段（v3.3.0 起机器产出 `docs/research/version-diffs.{md,json}`；早期归档 `02-version-anchors.md`；脚本 `scripts/research/version_diff.py`）
- [x] 结合关键 Kotlin/渲染代码变更，整理「版本 → 特性 → 配置路径 → 源码依据」候选表（`03-version-feature-matrix.md` §3；提交用 `git tag --contains` 核验首次进入稳定 tag）
- [x] 整理 `Xime-layouts` 各模板 `metadata.app_version` 锚点（如 gboard `>=3.5.0`；全 15 模板见 `03-version-feature-matrix.md` §4）
- [x] 识别首批受支持版本与基座快照清单（v3.3.0~v3.7.2 + 历史关键版本；`03-version-feature-matrix.md` §5；历史基座快照待阶段 0.4 补齐）
- [ ] 完成 `docs/version-model.md` 的版本条目 / 特性条目 / 版本规则草案（§2 锚点表已更新，目录落库待 1.2）
- [ ] 完成特性矩阵初稿（按类别分组，标注引入版本与预览状态；素材就绪，待转 `catalog/features.toml`）

### 0.4 Fixtures 与参考素材

- [x] 冻结最新 `xime.yaml` 基座快照并记录来源提交 / 版本 / 哈希 / 许可证
- [ ] 收集常用历史版本 `xime.yaml` 基座快照
- [x] 收集 Xime `docs/config_examples` 全部样例
- [x] 收集 `Xime-layouts` 全部 15 个模板配置与资源（含 piano `sounds/`、templates `themes/` 等）
- [x] 记录 `Xime-layouts` 来源 commit、GPL-3.0 许可与归属
- [x] 核对第三方资源（如 piano 音效）许可（结论：piano `sounds/piano/` 33 个 OGG 与模板同仓库同提交新增（2e7b31cb，作者 kingzcheung），非独立第三方素材，随仓库 GPL-3.0 分发、无独立声明；实测 Ogg Vorbis 单声道 22050Hz、总 ~264KB；已记入 `fixtures/xime-layouts/SOURCE.json` `source.piano_sounds_check`。模板 images/ 预览截图同理为本仓库产物）
- [ ] 建立固定 AVD / 设备截图配置文档（分辨率 1080×2412 / density、平板、横屏、locale、关闭动画）
- [ ] 按模板 × 页面 × 明暗采集 Xime 真机 / 模拟器参考截图
- [x] 建立 `docs/device-push.md` 调研记录（WirelessImportHelper 端点、libximep2p 现状；端点/模式/后缀白名单/P2P topic 扩展点已核对写入）

### 0.5 阶段 0 验收

- [ ] 规格文档评审通过
- [ ] P0 每项有可执行验收场景定义
- [ ] 版本/特性矩阵初稿评审通过
- [ ] fixtures 与参考截图可复现

---

## 阶段 0.5：Web / Android 统一 GPUI 可行性 Spike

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

### 0.5.2 Android（GPUI 嵌入宿主，条件性验证）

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

- [x] 规划并创建 workspace crate 结构：`xime-versions`、`xime-config-core`、`xime-keyboard-core`、`xime-keyboard-render`、`xime-keyboard-gpui`、`xime-layouts`、`xime-device-link`、`tools/ximecgen-cli`、`apps/desktop`
- [x] 保持现有 `xime-config-core` JNI / WASM 绑定与 API 兼容回归通过
- [x] 建立基础 CI：`cargo test`、clippy/fmt、wasm 目标编译检查

### 1.2 `xime-versions` 版本目录与能力集

- [ ] 设计版本目录数据格式（版本条目：版本号 / commit / 发布日期 / config_version / 基座引用与哈希 / 变更摘要）
- [ ] 设计特性条目数据格式（id / 名称 / 分类 / 引入版本 / 变更与废弃 / 配置路径模式 / section / 预览状态 / 源码定位）
- [ ] 实现版本目录加载与校验（引用完整性、版本排序、最新标记）
- [ ] 实现 `CapabilitySet` 计算（给定目标版本 → 支持特性集合 / 支持配置路径集合 / 降级列表）
- [ ] 实现未知/中间版本回退规则（取不高于目标的最近快照 + 近似提示）
- [ ] 导入阶段 0 的版本/特性矩阵数据到 `crates/xime-versions`
- [ ] 实现「基座字段 → Feature 或 always」全覆盖检查
- [ ] 实现上游差异检查脚本（Xime 新标签 / `xime.yaml` / 关键代码变化 → 候选差异报告）
- [ ] 记录版本数据包（后续远程更新）格式与校验预留设计

### 1.3 配置核心（`xime-config-core`）

- [ ] 管理基座快照（最新内置 + 常用历史版本；来源 / 哈希 / 许可元数据）
- [ ] 按目标版本选择基座快照
- [ ] 实现合并规则：标量 / 映射逐字段覆盖，未写回退基座
- [ ] 实现合并规则：列表整段替换（`layout.rows` / 面板 `layout` / t9 `layout` / `side_symbols` / `base_urls` 等）；**`schemas` 并集追加**（含 `correction.schemas` / `fuzzy_pinyin.schemas`）
- [ ] 实现 `keyboard.actions` 预设解析与 `{ use: 名称 }` 引用展开、未知预设告警
- [ ] 实现 section `type`（full/t9/stroke/handwriting/columns）与缺省段名推断、任意自定义 section、多 T9/笔画变体
- [ ] 实现按键合并：普通覆盖 vs 仅外观覆盖（保留原点按 / 长按 / 滑动；T9/笔画配色同理）
- [ ] 实现行解析：数组行 / 对象行（keys / align / width）/ 标量行 / 合并键组（含默认手势规则）/ `columns` / `row_align` / 最大 5 行与缺行补齐规则
- [ ] 实现手势解析：7 槽位、字符串简写默认动作、`long_press {display?, values≤10}` + 直写单动作兼容、`display`/`bubble` 独立、`label` 数组、`@` 图标、`icon`、`width<=0` 忽略、双击仅 shift
- [ ] 实现完整 `action` / `command` 注册表与未知动作/命令降级告警
- [ ] 实现面板/T9/笔画/手写的 Resolved 模型（columns/full 布局、功能键 id、side_symbols、按键级外观作用范围）
- [ ] 实现 CLI 基础（`tools/ximecgen-cli`）：`help/commands --json`、JSON 信封、退出码、错误结构（code/message/path/hint）、stdin/stdout/`--dry-run`/原子写
- [ ] 实现 CLI `project`（init/import/info/set-version）、`doc`（get/set/remove/apply/describe/resolve/validate/compat/diff/schema/actions）、`version`（list/show/features/matrix）
- [ ] 实现 CLI ops 批量格式（set/remove/add/insert/replace/rename）与 `--atomic`、可定位错误、AI 典型工作流集成测试
- [ ] CLI 自描述输出完整（help/commands/schema/actions/version features JSON）并可被 AI 稳定解析
- [ ] 实现颜色解析与派生规则（`0xAARRGGBB`、`_dark`、`accent/primary/special/key/keyboard`、选中态、对比文字色、alpha 上限语义）
- [ ] 实现 Resolved 强类型模型（metadata / style / color_schemes / keyboard 各段）
- [ ] Resolved 模型输出 `unsupported_fields` 与版本兼容信息
- [ ] 整合/补齐校验器：颜色、布局、手势、资源引用、版本字段、版本兼容级别（错误 / 警告 / 提示）
- [ ] 实现导出兼容报告（不支持的字段 / 资源要求 / `metadata.app_version` 建议 / 是否需 `.xly`）
- [ ] 实现「按目标版本清理不支持字段」导出选项
- [ ] 保证未知字段保留、字段顺序保留、`y`/`n` 字符串与 YAML 1.2 / kaml 兼容

### 1.4 阶段 1 测试与验收

- [ ] fixtures 解析往返回归（全部模板 + config_examples + 基座）
- [ ] 合并结果回归测试（含按键仅外观覆盖、列表替换、行解析）
- [ ] Resolved JSON golden 测试
- [ ] 版本能力门控矩阵测试（多版本切换、未知版本近似）
- [ ] 版本目录一致性测试（字段全覆盖、引用有效）
- [ ] 导出兼容报告测试（旧版本不支持字段）
- [ ] Xime 关键 quirk 测试用例覆盖
- [ ] 阶段 1 验收通过

---

## 阶段 2：键盘核心 MVP（P0）

### 2.1 Scene IR 与基础

- [ ] 完成 `KeyboardScene` IR 版本化 schema（Group / Clip / RoundedRect / Text / Icon / Image / Bubble / Overlay）
- [ ] 定义单位（dp）、坐标系、图层 z-order、缩放约定
- [ ] 定义语义元数据（key_id / section / 命中矩形 / 手势分区 / 可编辑配置 JSON Pointer）
- [ ] 定义交互帧结构与语义树（key 状态 pressed/active/shift/caps、overlay 气泡/长按列表/滑动提示、预览输出文本/候选、动画参数）
- [ ] 定义文本排版契约（字号、字重、颜色、对齐、最大宽、行数、省略、基线锚点）
- [ ] 确认共享渲染器依赖与版本（`tiny-skia`、`cosmic-text`/`swash`、`image`、`fontdb`、`rustybuzz`）并验证 wasm 目标可编译
- [ ] 实现场景序列化与确定性哈希（同一输入字节级一致）
- [ ] 实现 Scene 分层（background / keys / overlays / candidateBar）、稳定节点 ID 与内容哈希
- [ ] 实现场景差值/失效范围输出（编辑路径 → 受影响层/节点，供实时预览缓存）
- [ ] 实现预览上下文模型（设备档 / 宽高 / 安全区 / 密度 / 明暗 / 语言 / 面板 / Shift / 候选栏）
- [ ] 支持旧版文档对照：`keyboard-config.html` 的旧 schema 字段识别/迁移提示（`'`→`comma`、长按数组、3 行 rows 等）

### 2.2 布局与视觉（P0）

- [ ] 实现键盘整体区域推导（高度、内边距、安全区、底部圆角、背景）
- [ ] 实现行/键几何算法：`layout.rows`、`columns`、`row_align` uniform/stretch、行宽 `width`
- [ ] 实现键宽权重与功能键默认宽度、合并键组、标量行
- [ ] 实现键间距（`spacing_x/y`、各键盘覆盖、`*_tablet` 覆盖）
- [ ] 实现键圆角与各键盘覆盖、平板圆角规则
- [ ] 实现键帽/功能键/软功能键分类配色与按键级外观覆盖
- [ ] 实现 `button_layout: standard / compact`
- [ ] 实现主文案 / 上滑 / 下滑提示 / 图标 / 多行 label / 截断规则
- [ ] 实现字号选择规则（含长度兜底、面板功能键 14sp 等 Xime 行为）
- [ ] 实现配色方案解析（light/dark、`style.color_scheme` 字符串或 `{light,dark}`、`color_schemes` 全部字段与派生）
- [ ] 实现三种方案背景：`keyboard_background` / `key_background` / `candidate_bar_background`（solid / gradient 多色标与角度 / image + fit + src_dark + overlay_alpha(_dark)）；`keyboard.background`（alpha/alpha_dark/blur_radius/corner_radius）独立配置
- [ ] 实现候选栏基础样式（高度 / 配色 / 候选与选中态 / `candidate_selected_*` / 静态示例内容）
- [ ] 实现 26 键中文 / 英文手机竖屏（P0）；`qwerty_14/17/18` 合并键布局与自定义全键盘段
- [ ] 实现自定义全键盘段功能键与数字行（`"1"~"0"`、5 行布局、合并键 `[[q,w]]`）；`button_layout` 全键盘段继承规则
- [ ] 实现数字面板 `number`（columns 三列：left 键柱/rows/right、固定列宽、功能键 id、back 图标/位置记忆、enter/delete 动作覆盖）与常用符号面板 `common_symbols`（full 行布局、中文形态/半角例外、`symbol` 键名怪癖）
- [ ] 实现 T9 九键完整布局（三列 layout、数字/功能/自定义键、side_symbols、内置键面/长按/上滑默认、按键级背景/文字色、无按键圆角/无 button_layout）
- [ ] 实现笔画 keyboard.stroke（标签 id/locale 差异、side_symbols、默认手势、按键级配色）与手写 keyboard.handwriting（标点列/底栏 id、完整按键外观）
- [ ] 实现平板基础段（`qwerty_tablet` / `qwerty_en_tablet` / `number_tablet` / `common_symbols_tablet`）
- [ ] 实现手势气泡与长按列表呈现规则（内容/多项高度/`display: key/bubble/both`/`bubble: false`）
- [ ] 实现气泡 overlay 锚点定位（键上方、越界夹取/换向）与选中项高亮/拖动选择布局
- [ ] 实现 overlay 透明精灵的分层渲染（基线纹理不含气泡；气泡/按压/滑动提示按状态生成）
- [ ] 实现背景与键帽透明度的 `alpha` / `alpha_dark` 语义（只压低不抬高、暗色补偿）
- [ ] 实现完整动作/命令的预览行为（含 switch_route、cycle_schema、select_candidate、clear_all/undo_clear、repeat_space 等）与 `keyboard.actions` 预设
- [ ] 实现版本能力门控：目标版本不支持的特性按该版本行为降级/忽略；旧 schema（v2.x）字段迁移/警告

### 2.3 交互状态机（P0）

- [ ] 定义预览输入事件模型（PointerDown / Move / Up / Cancel / 时间推进）
- [ ] 实现点按选中/高亮/按压态
- [ ] 实现长按气泡（`long_press.values` 列表、`display: key/bubble/both`、`bubble: false`）与长按计时器
- [ ] 实现气泡列表项拖动选择/松开提交/取消清理，并与预览输出区联动
- [ ] 实现双击（`double_tap`）
- [ ] 实现四向滑动阈值与手势提示显示规则
- [ ] 实现 Shift 状态机（单击 / 双击锁定 / 状态展示）
- [ ] 实现中英切换 / ascii 状态预览
- [ ] 实现面板切换（`mode_change` 记忆 vs `mode_change_number` / `mode_change_common_symbol`）
- [ ] 实现删除预览命令（长按重复 / 上滑清空 / 下滑撤回 / 左右滑）
- [ ] 实现编辑态与模拟态切换语义（避免点击即编辑冲突）
- [ ] 实现动画参数输出（按压缩放 / 气泡淡入等，渲染器执行）
- [ ] 实现交互动作命令输出（仅预览反馈，不接真实 IME）

### 2.4 共享渲染器（`xime-keyboard-render`）与对齐测试

- [ ] 实现 `KeyboardScene` 光栅化到 RGBA 位图（`tiny-skia`：圆角、渐变、图片、裁剪、透明度、rim、阴影模糊）
- [ ] 实现共享文本栈（`cosmic-text`/`fontdb`/`rustybuzz`/`swash`：字体加载、整形、断行、省略、字形光栅化与缓存）
- [ ] 实现图标与资源图片绘制（内置矢量图标路径、`themes/` 背景图）
- [ ] 实现渐变绘制（线性/径向、多色标、角度、`colors_dark`、兜底色）
- [ ] 实现模糊效果（可分离高斯/多次 box blur：键帽阴影、气泡投影、背景 `blur_radius`）
- [ ] 实现玻璃/背景模糊分层合成（模拟 backdrop 内容 + 模糊层 + 半透明底板/键帽 + `rim` 高光边 + 透明度/混合模式）
- [ ] 实现图片背景绘制（cover / contain / fill / fit_width / fit_height / none、裁剪、遮罩）
- [ ] 实现层合成、裁剪、遮罩与混合模式
- [ ] 实现逻辑 dp → 设备像素 scale 渲染与输出约定
- [ ] 实现静态层缓存与交互层（按压/气泡）脏矩形重绘
- [ ] 建立 PNG 黄金快照流水线（版本化，变更需说明）
- [ ] 明确 SVG 不参与预览/黄金基线；如需可选调试输出仅通过 feature 开关（无滤镜场景）
- [ ] 验证所有纳入平台（桌面/Web；Android 视 spike 结论）不重复实现键盘绘制，仅显示共享渲染器输出
- [ ] 建立真机/模拟器参考截图对比流程（固定 AVD、固定候选内容、键盘区域对比）
- [ ] 对比指标与阈值/豁免文档化（几何/颜色断言 + 像素差异率 + 差异热图）
- [ ] 完成 P0 全部模板在手机竖屏 / 平板 / 明暗 / 中英 / 面板下的对比与评审
- [ ] 修复 P0 差异并回流黄金测试
- [ ] 性能基线：360dp 宽 26 键场景构建 < 2ms（开发机，debug 放宽）
- [ ] 实现 CLI `preview render/scene/hitmap`（设备/明暗/section/scale/交互状态参数、PNG + `--meta` JSON，不依赖 GPUI）

### 2.5 实时预览基础（增量与缓存）

- [ ] 实现配置路径 → 失效范围映射表（单键文案/手势、配色、布局/尺寸/字体、背景、交互 overlay）
- [ ] 实现渲染缓存 keyed by（节点哈希 + 尺寸 + scale + 字体集），未变层/节点直接复用
- [ ] 实现字形/文本 shaping 缓存与字形 atlas、纹理缓存 LRU 上限
- [ ] 实现 revision 单飞：只保留最新任务，过期结果丢弃/取消
- [ ] 实现 overlay 动画状态参数输出（按压/气泡/滑动时间曲线），不整帧重光栅化
- [ ] 编写实时预览性能基准（单键编辑/主题切换/布局修改/拖动取色）并达标（单键 ≤ 50ms、主题 ≤ 100ms、布局 ≤ 200ms）
- [ ] 阶段 2 验收通过

---

## 阶段 3：模板库、直接导入与布局包

### 3.1 模板库（`xime-layouts`）

- [ ] 内置 `Xime-layouts` 快照（15 个模板，记录来源 commit 与 GPL-3.0 归属）
- [ ] 模板模型（id / 标题描述 / 风格标签 / 主色 / 覆盖范围 / 来源 / 预览图 / 配置 / 资源目录 / 兼容版本 / 所需特性）
- [ ] 内置模板索引与离线加载
- [ ] 兼容现有 `index.ximei.me/layouts/index.yaml` 远端索引
- [ ] 支持 `Xime-layouts` GitHub Release 的 `.yaml` / `.xly` 附件
- [ ] 模板详情展示兼容 Xime 版本（需 ≥ x.y.z）与所需特性
- [ ] 按目标版本过滤/标记模板兼容性，支持「切换目标版本」/「按当前版本降级预览」
- [ ] 从模板派生「我的布局」工作副本（配置 + 资源）
- [ ] 重置为模板 / 另存为新模板

### 3.2 直接导入 `.yaml` / `.xly`

- [ ] 支持打开/拖入 `.yaml`（按自定义覆盖层与目标版本基座合并）进入编辑
- [ ] 支持打开/拖入 `.xly` 安全解包为工程目录（`xime.custom.yaml` + 资源）
- [ ] 统一到工作副本模型（配置 + 资源 + 目标版本）
- [ ] 导出 `.yaml` 单文件
- [ ] 导出 `.xly`（根级 `xime.custom.yaml` + 白名单 `sounds/ themes/ fonts/`，不含预览图）
- [ ] 含自定义资源的工程强制/提示导出 `.xly`
- [ ] 导出规范化（不保留注释）

### 3.3 资源管理与安全

- [ ] 资源模型与清单（`themes/` / `fonts/` / `sounds/` 等）
- [ ] 工程内资源管理：导入 / 替换 / 删除 / 预览即时生效
- [ ] 资源包导入（目录 / 压缩包）
- [ ] 资源引用校验（存在性 / 路径范围 / 类型 / 体积，缺失明确提示）
- [ ] `.xly` / 资源包安全校验：拒绝绝对路径、`..`、符号链接、超限大小、压缩炸弹
- [ ] 资源白名单目录与扩展名校验
- [ ] 另存为可分享的 `.xly` 布局包 / 模板

### 3.4 CLI 与测试

- [ ] CLI：`validate`
- [ ] CLI：`export`
- [ ] CLI：`snapshot`
- [ ] CLI：基座同步差异检查
- [ ] CLI：批量准备 fixtures
- [ ] CLI：`template list/show/use/sync`、`resource list/add/remove`（均支持 `--json`）
- [ ] CLI：`export/import/bundle`（yaml/xly、安全校验、`--force`、`--json`）
- [ ] CLI：无 GUI Linux CI 闭环测试（模板→apply 修改→validate→preview render PNG→export xly）
- [ ] CLI：release 附带各平台二进制与安装说明
- [ ] 15 个模板逐个导入 → 解析 → 导出 → 再导入语义等价测试
- [ ] piano `.xly` 往返测试（`sounds/piano/*.ogg` 完整保留且不混入 `.yaml`）
- [ ] 恶意 zip 用例全部拒绝
- [ ] 阶段 3 验收通过

---

## 阶段 4：桌面应用 MVP（GPUI Kit 1.1.0）

### 4.1 应用骨架与布局

- [ ] 搭建 `apps/desktop`（gpui-kit 1.1.0）与工作区结构
- [ ] 实现应用壳：三栏工作台（左栏页签/中栏预览舞台/右栏检查器）+ 顶栏 + 底部状态栏；面板可折叠/可拖宽并记忆状态
- [ ] 实现顶栏：项目名/未保存标记、新建/打开/保存/另存、导入/导出、目标版本选择器、撤销重做、命令面板、设置；macOS 原生菜单与 Windows/Linux 菜单/快捷键
- [ ] 实现左栏页签：模板库（搜索/风格/兼容过滤/卡片/详情）、我的工程（最近/来源/重命名/复制/删除/在文件夹显示）、资源（列表/导入/替换/删除/缺失提示）
- [ ] 实现右栏检查器页签框架：常规 / 主题配色 / 键盘外观 / 布局与手势 / 版本校验 / 原始 YAML（可拖宽、折叠、记忆）
- [ ] 实现底部状态栏：保存状态、校验问题数（点击跳转）、目标版本、预览设备/面板、dev 耗时
- [ ] 实现工程目录模型：`xime.custom.yaml` + 资源目录 + `project.json`；导出不包含工程元数据
- [ ] 设置：外观（跟随系统/浅/深）、语言、字体、模板源/更新、默认设备、快捷键说明、关于/诊断
- [ ] 基本 i18n（中文，预留英文）
- [ ] 最近文件与工程持久化（配置 + 资源 + 目标版本）；自动保存/崩溃恢复
- [ ] 拖放导入 `.yaml` / `.xly`（未保存提示、解析/安全报告）
- [ ] 未保存提醒 / 基本崩溃恢复
- [ ] 快捷键体系与命令面板（新建/打开/保存/导入/导出/切换模拟态/设备/明暗/页签/折叠栏）
- [ ] 弹窗/次级窗口：模板详情、导入结果、导出对话框、版本矩阵查看器、版本详情悬浮、设置/关于

### 4.2 GPUI 预览组件（`xime-keyboard-gpui::KeyboardPreview`）与预览舞台

- [ ] 设计并实现可复用 GPUI 组件 `KeyboardPreview`（props/事件 API：config/revision、设备/明暗/方案/section、模式 Interactive/Select/Static、selected key、输出区、on_key_selected/on_commit/on_action/on_panel_changed 等）
- [ ] 组件内部封装共享渲染器纹理显示、DPI/缩放适配、纹理缓存与脏矩形增量刷新
- [ ] 组件内部封装命中测试、指针捕获、交互状态机、长按计时/动画时钟与 overlay 合成（驱动 core）
- [ ] 实现三种模式：Interactive（模拟态完整交互）、Select（编辑态选键定位配置）、Static（模板卡片/缩略图）
- [ ] 实现语义树到 GPUI 无障碍属性/测试语义的映射；支持 GPUI driver 交互测试
- [ ] 实现后台任务管线（解析/resolve/布局/光栅化不阻塞 UI 线程）
- [ ] 实现防抖/帧合并/revision 单飞与取消（连续拖动取色器不堆积、不卡顿）
- [ ] 实现解析失败保留上次有效预览并显示诊断（不闪白）
- [ ] 实现 overlay 层 GPU 变换/透明度合成（按压缩放/气泡动画 60fps）
- [ ] 实现窗口缩放/DPI 变化的防抖与延迟全分辨率重绘
- [ ] 实现缓存 LRU 与内存上限、资源（图片/字体）异步加载与解码缓存
- [ ] 页面接入 `KeyboardPreview` 组件，不直接操作纹理/命中细节
- [ ] 预览舞台工具条：设备（竖/横/平板）、明暗、方案试看下拉、键盘页面切换、缩放（适应/100%）、编辑态/模拟态、输出区开关、玻璃 backdrop 选择
- [ ] 预览画框/键盘裁切模式；pan/zoom；缩放/DPI 防抖重绘
- [ ] 输出区 UI（模拟上屏文本、清空、候选示例）与状态行（目标版本/降级/错误横幅）
- [ ] 设计并实现独立预览窗口（可选/后续）：复用 `KeyboardPreview` 组件
- [ ] 设备切换：手机竖屏 / 手机横屏 / 平板
- [ ] 明暗 / 跟随系统、主题方案切换
- [ ] 键盘页面切换：中文 26 / 英文 26 / 九键 / 数字 / 常用符号 / 平板变体 / 笔画等
- [ ] 缩放/平移
- [ ] 编辑态 / 模拟态切换（编辑态单击选中键并定位配置；模拟态单击触发按键交互）
- [ ] 手势模拟：按压高亮/缩放、长按气泡与列表选择、双击、四向滑动与提示、Shift/中英/面板切换、删除预览命令
- [ ] 预览输出区：模拟上屏文本/候选示例与清空（不接真实 IME）
- [ ] 交互 overlay 脏区/精灵增量渲染与 60fps 动画合成
- [ ] 语义树/命中图暴露给自动化测试与平台无障碍层
- [ ] 点击按键高亮并定位右侧对应配置
- [ ] 预览标题显示当前目标版本与降级提示
- [ ] 可选开发模式：参考真机画质对比开关

### 4.3 编辑器与版本界面

- [ ] 常规分区（metadata / 显示模式 / 主题引用 / 索引端点）
- [ ] 主题配色分区（`color_schemes` 增删复制、13+ 组颜色、solid/gradient/image 背景、亮暗双套）
- [ ] 键盘外观分区（colors、key 圆角/间距/各键盘覆盖、shadow、glass、fonts、background）
- [ ] 布局与手势分区（键盘段选择、行布局可视化编辑：行列表/键 chips/增删排序/columns/row_align/行级 align+width/合并键组；按键检查器：width、tap/四向滑/长按/双击、动作/值/标签/display/bubble、功能键宽度/外观）
- [ ] 原始 YAML 编辑器 + 诊断（语法高亮、格式化、与表单双向同步、错误保留上次有效预览）
- [ ] 校验面板 + 版本兼容分组（点击定位字段/YAML/预览高亮）
- [ ] 目标 Xime 版本选择器（跟随最新 / 固定版本）
- [ ] 版本徽标（字段需 Xime ≥ x）与「仅显示当前版本支持的项」过滤
- [ ] 特性矩阵查看器（可搜索、按分类、两版本对比）
- [ ] 从矩阵/徽标跳转编辑器字段与预览高亮
- [ ] 导出对话框：格式选择、兼容报告、按目标版本清理、`metadata.app_version` 建议
- [ ] 模板库界面与模板兼容性展示
- [ ] 直接导入 `.yaml` / `.xly` 与资源管理界面

### 4.4 打包与发布准备

- [ ] 应用标识 / 版本 / 图标 / 许可文本
- [ ] macOS `.app` / `.dmg` 打包、签名与公证脚本
- [ ] Windows zip / Inno Setup 脚本与签名流程
- [ ] Linux tar.gz / `.deb` 打包
- [ ] CI 三端构建与产物上传
- [ ] 干净环境安装、启动、升级、卸载冒烟验证

### 4.5 阶段 4 测试与验收

- [ ] 现有 Web 核心编辑能力对照表逐项确认（Android 若纳入再对照）
- [ ] GPUI 显示管线与共享渲染器 PNG 基线一致（DPI/缩放/颜色）
- [ ] GPUI 无头/驱动测试关键交互流（模板/导入 → 编辑 → 预览变化 → 导出）
- [ ] `KeyboardPreview` 组件测试：props 更新/revision 增量、Interactive/Select/Static 三模式、指针捕获/滑动出界、语义树
- [ ] 交互预览测试：按压/长按气泡/双击/四向滑动/面板切换/Shift 状态/删除命令/输出区文本与预期一致（桌面 + Web 共用场景/交互用例）
- [ ] 三平台安装包可启动、打开/保存/导出、预览交互正常
- [ ] 交互帧率达标（60fps，目标兼顾 120Hz）
- [ ] 实时预览性能达标（§3.8.4 指标）、无闪烁、连续拖动不排队卡顿、内存有上限
- [ ] 配置解析/场景计算/光栅化不阻塞主线程（后台化、缓存、脏矩形增量）
- [ ] 阶段 4 验收通过

---

## 阶段 5：1.0 对齐硬化与发布

### 5.1 P1 对齐

- [ ] 手机横屏（拆分行、阶梯缩进、紧凑字号、2dp 行距、分体/两侧布局）
- [ ] 平板 `*_tablet` 全键盘与面板细节、各键盘覆盖规则
- [ ] 阴影（`shadow.enabled/elevation/shape_radius`、玻璃态禁用）
- [ ] `key.alpha/alpha_dark`、`rim`、玻璃效果配置与预览近似标注
- [ ] 字体配置查找与加载（绝对路径 / 相对 `rime/` / 工程资源）
- [ ] 轨道切换状态：中英、Shift/Caps、图标与文案、`mode_change` 长按菜单、emoji 路由
- [ ] 笔画 / 手写 / 语音键盘布局示意与配置
- [ ] 图片背景加载（工程 / `.xly` 内 `themes/`）
- [ ] 版本矩阵在 P1 新特性上的能力门控补齐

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

- [ ] 定义 `LayoutPayload`（`YamlFile` / `XlyPackage` + 资源清单 + 目标导入语义）
- [ ] 定义 `xime-device-link` 接口：`discover()` / `pair()` / `push()` / `status()`
- [ ] 完善 `docs/device-push.md` 错误码与流程
- [ ] 与 Xime 侧确认 P2P 布局/文件传输协议扩展需求

### 7.2 HTTP 兼容路径（首版实现）

- [ ] CLI：`device scan` / `device push <yaml|xly> --address <url> [--json]`
- [ ] 输入/粘贴地址或扫码获取 Xime 网页导入 URL
- [ ] 预检 `/config` 模式与 `/tree`
- [ ] 上传单个 `.yaml` / `.xly` 到 `/upload`
- [ ] 展示设备端导入结果回执
- [ ] 目标版本兼容检查与阻止/提示
- [ ] 推送 UI 入口与引导
- [ ] 失败场景提示：版本不兼容、包过大、资源非法、模式不匹配
- [ ] 测试：同网段推送单 `.yaml` 与含资源 `.xly` 成功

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

---

## 后续路线（1.x / 2.x，待启动）

- [ ] 1.1 Web 落地（统一 GPUI WASM 或 React 壳 + 位图；Android 视 spike 结果决定是否同批）
- [ ] 1.2 用户资源与模板工作流增强（资源包导入、分享、另存模板、缩略图生成、本地模板库管理）
- [ ] 1.3 设备推送 HTTP 兼容路径
- [ ] 1.4 版本数据包远程更新与自动更新
- [ ] 2.0 设备互联 P2P、远端模板/资源库、Android（若统一 GPUI）深化、更多自动化
