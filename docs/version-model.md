# Xime 版本与特性模型（version-model）

> 状态：骨架 + 首批锚点（源自计划 §3.7、`config-coverage.md` §0.14）。
> 落地：`crates/xime-versions`（`catalog/versions.toml` + `catalog/features.toml` + `bases/` 快照）。

## 1. 数据模型

- **XimeVersion**：版本号/tag、commit、发布日期、`config_version`、基座快照引用与哈希、变更摘要、最新/停止维护标记。
- **Feature**：稳定 id、展示名、分类（主题/背景/按键外观/布局/手势/动作/面板/T9/笔画/手写/平板/玻璃/字体/音效/包格式…）、说明、**引入版本**、变更/废弃记录、配置路径模式（JSON Pointer 前缀/通配）、影响 section、平台（android/pc）、导出/包要求、预览状态（已复刻/近似/未支持）、源码定位。
- **Schema 代际**：v3.0+ 破坏性变更（`'`→`comma`、7 手势槽、`long_press` 统一、display/bubble 分离、功能键可配）。
- **CapabilitySet**：`TargetVersion` → 支持特性集合 / 支持路径集合 / 忽略降级列表 / 可用预览行为。
- **CI 检查**：每个基座快照字段至少映射到一个 Feature 或显式 `always`。

## 2. 首批版本锚点（已核验 git tag，详见 `docs/research/03-version-feature-matrix.md`）

> 核验方法：基座差分 `scripts/research/version_diff.py`（`version-diffs.{md,json}`）；Kotlin 特性用 `git tag --contains <commit> --sort=creatordate` 取首次进入稳定 tag。

| 版本 | 特性锚点 | 依据 |
| --- | --- | --- |
| v2.5.0 | 配置文件/手势基础（段化 keyboard） | 基座差分 |
| v2.5.2 | `layout.rows` | 基座差分 |
| v2.6.0 | `keyboard_background`（solid/gradient/image） | 基座差分 |
| v2.8.0 | `keyboard.fonts`、`t9.side_symbols`、spacing 覆盖 | fbd3d9a6 / c2f230d7 / 76a3e275 |
| v2.8.2 | 合并键布局（qwerty_14/17/18） | 31f875cb |
| v3.0.0 | 新版键盘 schema（破坏性）+ 手势/动作系统重构 | 1c37d462 等 |
| v3.1.0 | section `type` 声明 | 1d32a825 |
| v3.2.0 | `number` / `common_symbols` 面板配置 | 8bcfd014 |
| v3.2.1 | `long_press` 直写单动作 + 气泡控制 | 9a8b196b |
| v3.3.0 | `row_align` / `columns` | c499ddb4 |
| v3.4.1 | **合并规则定型：整块替换 → 逐字段回退** | 578ac4f0 |
| v3.5.0 | 按键级外观（圆角/背景/主题记号）+ 候选选中背景 + 模糊拼音 schemas | abda05ac / f08fcf28 / 6fa218fe / 166b377e |
| v3.6.0 | `keyboard.key.alpha/rim`（玻璃）、`numbers_pad`、内置布局预设 | 269433dc / 987884a8 / 0900e53a |
| v3.7.0 | 按键级文字色 `text_color(_dark)` + 面板/T9/笔画/手写配色 | 4283cfb6 |
| v3.7.1 / v3.7.2 | 当前最新（基座无变化；fixtures b9e7b678 = v3.7.1-1） | git tag |

> 版本号、发布日期与提交锚点明细见 `docs/research/03-version-feature-matrix.md`；非 tag 版本（v3.6.1 等）解析规则见其 §5。

## 3. 版本解析与选择

- 两种模式：**跟随最新**（默认）/ **固定版本**。
- 未知版本回退：取不高于目标的最近快照 + 「近似」提示。
- 更新通道：随应用发布（离线可用）+ 预留版本数据包远程更新（签名/哈希校验）。

## 4. 各环节使用目标版本

| 环节 | 行为（摘要，全文见计划 §3.7.3） |
| --- | --- |
| 模板选择 | 兼容性标记 / 切换目标版本 / 降级预览 |
| 解析合并 | 目标版本基座 + CapabilitySet 门控；不支持字段保留不丢 |
| 编辑器 | 版本徽标「需 Xime ≥ x」，可过滤 |
| 预览 | 旧版本行为渲染 + 顶部提示 |
| 校验 | 错误/警告/提示 + 版本兼容分组 |
| 导出 | 兼容报告 + 按版本清理 + `metadata.app_version` 建议 |
| 推送 | 目标版本兼容检查 |

## 5. 特性矩阵 UI

时间线（新增/变更/废弃）+ 矩阵视图（行=特性、列=版本）+ 字段级跳转 + 双版本对比。

## 6. 维护流程（SOP）

监测（新 tag / xime.yaml / 关键 Kotlin diff）→ 分类（Feature 条目）→ 入库（快照 + fixtures）→ 实现（parity 流程）→ 发布（应用/版本数据包）。对应 TODO「持续事项」。

## 7. 验收

- 任意受支持版本：基座合并、门控、预览、导出报告一致且确定。
- 15 模板 × 各目标版本兼容提示正确。
- CI 字段全覆盖；基座更新后全量回归通过。
- 矩阵数据被桌面 / Web / CLI 一致使用。