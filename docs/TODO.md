# Xime Config Generator 重构 TODO

> 对应规划：`docs/refactor-plan.md`（详细设计与背景见该文档）。  
> 用法：完成一项勾一项 `- [x]`；部分完成可拆子项，不要直接勾父项。  
> 图例：`[ ]` 未开始 · `[x]` 已完成。  
> 审计（2026-12-27）：逐项对照代码/测试/文档/黄金基线核定历史欠账——阶段 0/1/3、阶段 2 本体、
> 4.1–4.4 本体、5.1 P1 对齐、4.4 打包、7.1/7.2 LAN 首版 + 扫码配对、停工记录「仍未完成」清单等
> 实质早已完成但勾选未维护。**已完成项已删除**（证据存各规格文档、测试套件与 git 历史），本文件只
> 留未完成工作；停工记录旧「仍未完成」行收编进各阶段小节。  
> 二剪（2026-12-27，「不需要的去除」）：阶段 0 整节（调研冻结完成，截图属 parity 输入且已真机
> 验收）、Android spike 15 条（0.5.2 + 6.2-A，已废弃）、Web spike 12 条（收编为 6.1 前置决策门
> 1 条）、阶段 7 P2P 6 条（降级存档——地址获取 scan/扫码/手填已覆盖，需 Xime 侧扩协议）、
> SOP 复选框（改流程列表）、路线重复 2 条、5.2 截图矩阵 4 条并 1、阶段 6 去重归并（13→9）、
> 4.5 去重（7→3，测试条归 4.2）、5.2 去重（6→3）——105 → 49 条。

## 进度总览

0.1–0.5 验收全 ✅；余参考截图采集两条
未做；Android 已废弃（0.5.2 归条件项）
- [x] 阶段 1：版本管理 + 配置核心增强 —— 1.1–1.4 全 ✅（catalog 27 版 / 175 字段描述符 / 合并·门控·校验器 / 全量回归）
- [x] 阶段 2：键盘核心 MVP —— 2.1–2.5 本体 + 验收 ✅ + 旧 schema 对照 / 编辑器动作预览 ✅；parity 4 条归 5.2
- [x] 阶段 3：模板库、直接导入与布局包 —— 3.1–3.4 + 验收 ✅；余 2 条增强（降级预览、远端索引入库）
- [ ] 阶段 4：桌面应用 MVP —— 4.1–4.4 本体 + 打包 + CI 三端冒烟 ✅；余预览增强、编辑器细节与 4.5 验收（无头/组件测试归 4.2）
- [ ] 阶段 5：1.0 对齐硬化与发布 —— 5.1 P1 对齐 ✅（除横屏分体）；余 5.2 硬化 + 5.3 发布
- [ ] 阶段 6：Web / Android 落地 —— 6.2 Android 冻结 ✅ + 6.1 Web 方案 B 落地 ✅（`xime-preview-wasm` 位图预览 + 工作台复刻 W1 舞台/预览设置，2026-12-27；余 W2 检查器、W3 顶栏）
- [x] 阶段 7：设备推送 —— 7.1/7.2 LAN 首版 + 扫码配对 + 推送门禁 ✅（scan/push/pair/桌面对话框/回执/`push_gate`）（P2P 降级存档）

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
  - 注记：二进制名 **`xcg`**（`apps/cli` 包内 `[[bin]] name = "xcg"`）；阶段 1/2/3/7 与共享核心对齐（M0–M6）完成，缺口见 `docs/cli-spec.md` §8（余 `xcg mcp`、版本兼容门禁等零散项——scan/扫码配对 2026-12-27 已落）。
  - 注记（2026-12-27）：文档编辑子命令 **`xcg doc` → `xcg yaml`**（未发布期定名，命令面直白；WorkingDocument 概念名不变，内部 Rust 标识符 `doc_cmds`/`DocCommand` 保留）。selfdesc 树 / completions / help / parity / 测试 / 文档全量同步；顺带修正 selfdesc 对 `describe` 误报 `--key`/`--pointer` flags（实际为位置参数 `describe <target> <pointer>`）。
  - 注记（2026-12-27）：新增**用户手册 `docs/xcg.md`**（安装/上手/命令参考/ops 与事件脚本/配方/排错；cli-spec 回归纯规格）。修正 cli-spec §5 工作流的 `project init --template` 幻影 flag（实际形态：模板起步 `template use <id> <dir>`、空白起步 `project init <dir>`）；README CLI 示例同步（`--output`/设备档全名/地址带 scheme）。

---

## 阶段 2：键盘核心 MVP（余 0 条）

> 实现落点：`xime-keyboard-core`（`ir` / `interaction` / `invalidation` / `layout`：mod 调度 / palette
> 配色 / geometry / rows / columns / t9 / stroke / handwriting / candidate）+ `xime-keyboard-render`
> （光栅化 / 文本 / 图标 / 模糊 / 缓存）。2.1–2.5 本体与「阶段 2 验收通过」✅（黄金基线 + 性能三档
> 预算）；2.4 的 parity 4 条已并入 5.2。

- [x] 支持旧版文档对照：`keyboard-config.html` 的旧 schema 字段识别/迁移提示（`'`→`comma`、长按数组、3 行 rows 等）—— `legacy.rs` hints 通道（Q-18/Q-22，CLI `data.hints` / 桌面校验面板「旧 schema 提示」）
- [x] 编辑器类动作预览（`select_all/copy/cut/paste/undo/redo/repeat`）在模拟态的输出效果 —— `machine` 剪贴板/撤回栈/`last_input`/`select_all` 帧标志；`preview interact` 31 事件 + 步骤 `selectAll`

---

## 阶段 3：模板库、直接导入与布局包（余 2 条）

> 3.1–3.4 全 ✅：27 模板全遍历往返等价（yaml+xly）/ piano 33 资源字节一致 / 恶意 zip 全拒 /
> template·resource·export·import·snapshot CLI 闭环 / 远端索引兼容 + Release 附件 sha256 / 发布 matrix。

- [ ] 模板套用的自动「按当前版本降级预览」（当前仅详情提示不兼容 + 目标版本 Select）
- [ ] 远端模板索引入模板库列表/下载套用（当前仅设置页同步缓存）

---

## 阶段 4：桌面应用 MVP（余）

> 4.1 骨架（顶栏/原生菜单/三栏/启动屏/命令面板/设置/弹窗/拖放/崩溃恢复）· 4.2 `KeyboardPreview`
> 组件本体 · 4.3 编辑器与版本界面 · 4.4 打包 + CI 三端冒烟均 ✅。

### 4.1 遗留

- [ ] Win/Linux 原生菜单壳（macOS `menu.rs` 已做；随打包批次）
- [x] 桌面「另存为本地模板 / 重置为模板」UI（CLI `template save-as` / `project reset-template` 已有）—— 菜单+面板双入口；`xime-workspace::templates::save_as_template / reset_from_template` 共享编排（CLI 同源改写）
- [x] 最近工程来源/时间显示与未打开工程右键菜单 —— `RecentEntry` 增 `template/opened`（serde default 向后兼容）；行右键菜单（打开/在文件夹显示/移除）；`now_iso` 收编 `xime-workspace::time`（CLI 同源委托）
- [x] 导入结果详情弹窗（现状态栏单行）—— `ImportReport`（格式/目标版本/校验计数/资源写入·拒绝/不支持字段）+ `Overlay::ImportResult`；yaml/xly 三条导入路径全触发
- [x] 设备/明暗/模式快捷键绑定 —— ⌘1/2/3 设备三向、⇧⌘D 舞台明暗循环、⇧⌘M 预览模式循环（选择→模拟→静态）；视图菜单 + `tools shortcuts` 20 条

### 4.2 遗留

- [ ] GPUI driver 无头交互测试 —— 需启用 `gpui-kit/test-support`（其 proptest→rand_xorshift ^0.5 镜像缺可用版本）；覆盖 4.5 无头交互流与组件测试两条
- [x] 窗口缩放/DPI 变化后的防抖与延迟全分辨率重绘 —— `KeyboardPreview::set_scale`（不变 no-op）；主窗 + 独立预览窗各接自身 `window.scale_factor()`（可跨屏异 DPI）；重建走 `view_changed` 16ms 防抖
- [ ] overlay 精灵级/单键独立缓存 —— 现每帧重绘整个 overlay 节点包围盒
- [ ] 逐键无障碍状态（pressed/selected/shift）与手势分区元数据
- [ ] 可选开发模式：参考真机画质对比开关

### 4.3 遗留

- [ ] 编辑态选键定位到表单字段高亮（现跳布局分区 + 指针行）
- [x] YAML 编辑器定位到文本（校验行/键路径 → 编辑器滚动选中）—— `yaml_key_range` 流式键走查
      （缩进栈/引号键/数字段透明跳过/注释与含冒号值不误判）+ `yaml_reveal` 开画板存
      `yaml_reveal_pending`，stage render 消费 `set_selected_range` 自带滚动
- [ ] 特性矩阵分类筛选/通配路径跳转
- [ ] 按键级外观/音效表单、侧列新建、数组行 align、多行 label/compact 细节
- [ ] T9/笔画提示与 locale；平板 number_tablet/qwerty_en_tablet 选择；手写 corner_radius
- [x] validator 错误/警告分级与警告路径定位 —— 三通道同构 `ValidationError{path,message,severity}`（error/warning/hint）；桌面面板警告/提示行点击定位
- [x] `PreviewContext.fonts` 族名映射 —— 配置 `key_font: "fonts/X.ttf"` 为**路径**，`FontStore` 载入时按文件名干登记族名、渲染时 `family_for` 反查（多字体库不再靠回退碰运气）；连带修 CLI `--font` 文件参数被目录扫描静默丢弃

### 4.5 验收（余）

> 三剪去重（2026-12-27）：无头交互流/组件测试两条归 4.2 driver 首条（该条已声明覆盖）；Web 能力
> 对照表归阶段 6 验收；帧率/性能两条测量合并。

- [ ] 交互预览测试：按压/长按气泡/双击/四向滑动/面板切换/Shift 状态/删除命令/输出区文本与预期一致（桌面 + Web 共用场景/交互用例）
- [ ] 性能与帧率测量达标：交互 60fps（兼顾 120Hz）、实时预览 §3.8.4 指标（无闪烁/连续拖动不排队/内存上限），桌面端纳入回归门禁
- [ ] 阶段 4 验收通过

---

## 阶段 5：1.0 对齐硬化与发布

### 5.1 P1 对齐（余 1 条）

> 余 8 条 ✅（2026-12-27 审计：平板整段替换 / 阴影硬边投影 / rim+玻璃判定 / 字体运行时解析 / 轨道
> 状态机 / 笔画·手写·语音 builder / 图片背景 / 矩阵门控——证据在各 builder 与 `theme-color-rules.md` §4）。

- [ ] 手机横屏（拆分行、阶梯缩进、紧凑字号、2dp 行距、分体/两侧布局）—— 横屏档/hint 钳位已做，分体/两侧布局未做

### 5.2 硬化与评审

> 三剪去重（2026-12-27）：无障碍基础 = 4.2「逐键无障碍状态」条（同活）；性能回归并入 4.5 测量条；
> 稳定性并入日志/诊断。

- [ ] （可选 QA 扫尾）全模板矩阵截图评审：固定条件采集 → 按 `parity-testing.md` 指标对比 → 差异回流黄金测试（真机验收已经夏日主题两轮 + 黄金基线；首批已修：键面/滑动提示只取显式 label、delete「cl」泄漏、mode_change「?123」）
- [ ] 日志 / 诊断包与稳定性记录（桌面诊断已有目录完整性/目标解析；`recovery.json` 恢复已做 4.1g）
- [ ] 更新 `docs/parity-matrix.md` 状态与已知差异（动态取色 / 窗口模糊近似等）

### 5.3 发布

- [ ] 用户指南（`xcg.md` 覆盖 CLI 侧；桌面用户指南缺）
- [ ] 模板制作指南
- [ ] 格式说明（`.yaml` / `.xly`）（config-spec 覆盖 yaml 语义；xly 包结构需另述）
- [ ] 版本管理 / 特性矩阵使用说明
- [ ] 发布检查清单（`packaging.md` §7 手动清单为底，需扩成完整发布流程）
- [ ] 发布 1.0 桌面三端
- [ ] 阶段 5 验收通过

---

## 阶段 6：Web / Android 落地

> 6.2 Android：**冻结** ✅（2026-12-27 审计：方案 B 两条收口——`app/` 已删除并注明废弃、推送目标
> 确认仍为手机 Xime（阶段 7）；方案 A 仅重新引入 Android 时适用）。

### 6.1 Web

> 2026-12-27 方案 B 落地 ✅：新 crate `xime-preview-wasm`（wasm-bindgen，native 可单测）
> 封装 resolve → build_scene → render → InteractionMachine 编排；`pnpm wasm:preview` 出包
> `web/src/pkg-preview`；字体 JS fetch → `loadFont`（随包 NotoSansSC/ChaiPUA `?url` 资产
> + 模板 jsDelivr 字体增量）。vitest 40 测试（引擎黄金/交互流 + 组件）+ build ✓。
> 方案 A（统一 GPUI）不重启，维持 fallback 定案。
>
> 2026-12-27 第二批 · **工作台复刻**（桌面 1:1）：`StagePanel`（桌面 `render_stage` +
> `KeyboardPreview` 复刻——舞台顶栏〔预览舞台 › 段 + 基座徽章/明暗快捷 seg/模式·设备
> chip/布局下拉/键盘｜YAML 开关〕+ 画布〔Figma 画框标签/圆角画板/缩放条 适应·100%·重置/
> ⌘滚轮缩放 0.25–4×/滚动平移/取景裁切〕+ 输出区〔清空〕+ YAML 视图〔桌面式标题/错警/
> 双向同步〕）；右栏 `PreviewSettings`（`render_preview_controls` 全控件：输出开关/设备/
> 明暗三态/配色方案/候选栏示例·空闲/缩放/取景/玻璃背景/重置）；App 三栏工作台
> （左表单 288｜舞台｜右设置 360，`StageViewState` 同桌面 Workspace 归属）+ 快捷键
> ⌘1/2/3、⌘⇧D、⌘⇧M。WASM 补口：`keyboardRect`/`clearOutput`/backdrop 选项
> （`keyboard_crop_rect` 下沉 `xime-keyboard-core::KeyboardScene`，桌面/Web 共用）。
> 余 W2 检查器六页签（按键/常规/配色/外观/布局/校验 + 源码定位）、W3 顶栏 chrome
> （折叠/⌘K 命令面板/版本能力 chip/左栏文件·资源）。

现状：React 壳 + `xime-config-core` WASM（YAML/校验/描述符）+ `xime-preview-wasm`
（键盘位图预览，与 CLI/桌面同管线同哈希）。

#### 方案 B：React 壳 + core/render WASM（现行路线）

- [x] 将 `xime-keyboard-core` + `xime-keyboard-render` 编译 WASM，导出 `KeyboardScene` 与 RGBA 位图（含字体子集/按需加载，不依赖浏览器测量）——经 `xime-preview-wasm` 编排宿主：`base_rgba`/`overlay_rgba`/`hit_regions`/`step`；字体随包资产 + 模板字体按需 fetch（wasm 无 fs，JS 侧 `loadFont` 注字节）
- [x] 现有 React 编辑器壳接入 Canvas 位图显示（不按图元重画；保留现有编辑器 UI 与测试）——`PreviewPanel` 重写：双 canvas 叠层 + 三模式/设备工具行 + 输出区；tick 长按动画；编辑器 UI/Monaco 不动
- [x] 统一场景哈希与像素测试：WASM 输出与桌面共享渲染器一致——三端黄金 `05b4cbf6…`（CLI `xcg preview render` 实测 = Rust `golden` 测试 = vitest `previewWasm.test.ts` 常量；CLI 侧同步修 `latest` 请求记号不进场景）
- [x] 版本能力/目标版本在 Web 端可用（与桌面共用数据）——`versionsJson`/`latestVersion` 出口 + App 头部目标版本选择器（resolve 按目标走）

#### 方案 A：统一 GPUI（spike 决策门通过后）

- [ ] spike 决策门（原阶段 0.5 收编；`refactor-plan.md` §3.5）：最小 WASM 入口/加载器 → 原型页（三栏壳/模板/表单/YAML 编辑器/位图预览/弹窗）→ 字体 CJK、中英 IME 组合输入、平台能力（文件打开保存下载/拖放/剪贴板/本地存储/URL 恢复）、浏览器矩阵（Chrome/Edge/Safari/Firefox 近两版）、性能分发指标（首屏/gzip/内存/帧率/DPI）、无障碍底线 → 通过执行以下，否则停在方案 B
- [ ] 桌面与 Web 共用同一套 GPUI 视图与组件（含 `KeyboardPreview` 源码直接复用），抽 `PlatformServices` 浏览器实现（文件/剪贴板/本地存储/字体资源/通知）与资源端点、URL/刷新恢复
- [ ] 接入共享渲染器位图预览（Canvas/纹理），验证 DPI/缩放
- [ ] 浏览器兼容、输入法、无障碍、首屏/体积/内存与帧率回归纳入 CI/发布检查（统一场景哈希与像素测试同方案 B）

### 6.2 Android：冻结 ✅

> 2026-12-27 收口（二剪）：`app/` 已删除并注明废弃、推送目标确认仍为手机 Xime（阶段 7）；
> GPUI 宿主 spike 随 0.5 决策门一并作废——重新引入 Android 时再议。

- [ ] 阶段 6 验收/结论记录（含 Web 核心编辑能力对照表逐项确认——原 4.5 条归并）

---

## 阶段 7：设备推送（余 0 条）

> 7.1 抽象/调研与 7.2 HTTP 首版 ✅：CLI `device scan/push/pair` + 桌面「导出到手机」对话框（自动
> 扫描/手填/拖入二维码）+ `xime_device_link::qr` 解码 + mock HTTP 全链路测试；载荷统一 `.xly` + 回执。
> 7.3 P2P 常驻直连**降级存档**（2026-12-27 二剪）：地址获取已被 scan + 扫码 + 手填三路覆盖，P2P
> 还需 Xime 侧扩消息类型/配对流程（`libximep2p` 调研记录见 `device-push.md` §2.2）——场景真出现再议。

### 7.2 HTTP 兼容路径（余 0 条）

- [x] 目标版本兼容检查与阻止/提示（`yaml compat` 可先行手动核查）—— `device::push_gate` 软告警 `data.gate`（目标版本不支持字段清单，双端同源）
- [x] 失败场景提示：版本不兼容、包过大、资源非法、模式不匹配（现覆盖不可达/推送失败/来源缺失/二维码解码失败）—— 硬门 `push-gate`(1)：yaml 超 2MiB / xly 条目越 Xime 白名单；非 Xime 指纹告警原有

---

## 持续事项：Xime 版本跟进 SOP

流程（非待办，2026-12-25/26 已两轮实跑）——每次 Xime 上游更新时执行：

1. 检查上游新标签与 `xime.yaml` / 关键渲染代码变化，产出字段级差异报告
2. 为新增/变化字段建立或更新 Feature 条目（引入版本 / 配置路径 / 优先级 / 影响范围）
3. 更新基座快照、版本目录与 fixtures
4. 更新参考截图并跑全量配置 / 场景 / 视觉回归
5. 补齐引擎支持；未支持字段在 UI/校验/导出中显式标记
6. 更新特性矩阵与发布说明，发布应用或版本数据包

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

- [x] **2026-12-27 收口轮（非上游同步 · M0–M6 parity + 夏日主题 + yaml 改名 + 手册 + 扫码配对 + TODO 审计）**：
  - GUI↔CLI parity 收口：`tools parity` 44 条（43 DONE + DESKTOP/UI 刻意不纳入）；selfdesc/completions/命令树同步，缺口归 `cli-spec.md` §8
  - 夏日主题真机验收两轮：数字行 5×4 section、piano 音效 33×2、JellyPop 字体、自绘底板/9-patch/全套 SVG 图标、actions 预设 + `{use}`、interact 17 事件回放、resource 65 项、`device scan/push` 240 KB 回执 ok
  - `xcg doc` → **`xcg yaml`** 改名（代码/selfdesc/completions/测试 30 处/文档 6 份）
  - 用户手册 `docs/xcg.md` 9 章（安装/上手/命令参考/ops 与事件/配方/排错）；cli-spec 回归纯规格
  - **扫码配对**：`xime_device_link::qr`（rqrr 解码 + 导入 URL 规范化）→ `device pair` / `push --qr` / 桌面拖入 PNG `device_qr_drop`；测试 +8
  - 本 TODO 审计：已完成项删除、停工记录遗留收编各阶段
  - 验证：443 passed / fmt / clippy 0 / wasm / web 33+build

---

## 后续路线（1.x / 2.x，待启动）

- [ ] 1.2 用户资源与模板工作流增强（资源包导入、分享、另存模板、缩略图生成、本地模板库管理）
- [ ] 1.4 版本数据包远程更新与自动更新

---

## 其它遗留

- [ ] `xcg mcp` 包装（refactor-plan §3.11 规划、未承诺；`docs/cli-spec.md` §8 缺口清单余此一条——scan/扫码配对已落、版本兼容门禁归阶段 7.2）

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

### 仍未完成

> 2026-12-27 审计：旧清单五行收口/收编——「验证」行（四连 443 passed + 多批 E2E 点检）与阶段 7 行完结删除；
> 预览 / 4.1 / 4.2·4.3 / 3.1 遗留四行并入阶段 3/4 对应小节；`xcg mcp` 移「其它遗留」。本节仅存指针。
