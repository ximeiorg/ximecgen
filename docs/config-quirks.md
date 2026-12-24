# Xime 配置怪癖清单（config-quirks）

> 状态：骨架 + 首批条目（源自 `config-coverage.md` §0 与计划 §3.1.4）。
> 规则：每条怪癖必须带 **Xime 源码定位 + 配置路径 + 预览/校验/导出影响 + 测试用例编号**。

| # | 怪癖 | 配置路径 | 源码定位 | 影响 | 状态 |
| --- | --- | --- | --- | --- | --- |
| 1 | `common_symbols` 段名 vs 渲染层间距/圆角查找键名是 `symbol` | `keyboard.key.symbol` | TODO（ui/keyboard） | 外观查找 | 已确认 |
| 2 | `style.font_size` 疑似死字段（旧 gboard 注释称 Android 不生效） | `style.font_size` | TODO | 校验提示 | 待核对 |
| 3 | 字号按文案长度兜底：`>2` 字符与 2 字符不同档；面板功能键 14sp 写死 | 键 label 长度 | TODO | 渲染字号 | 已确认 |
| 4 | `mode_change` 目标记忆 vs `mode_change_number` / `mode_change_common_symbol` 显式目标 | 手势 command | TODO（KeyActionRegistry） | 交互 | 已确认 |
| 5 | `earth` 文案 `@language` | keys.earth.tap.label | TODO | 渲染 | 已确认 |
| 6 | Kaml / YAML 1.2 core schema：`y`/`n` 保持字符串 | 全局 | Kaml 解析 | 解析 | 已确认 |
| 7 | `keyboard.background` 源码内部类名 `KeyboardGlassConfig`，注释写 `keyboard.glass`，实际解析 `keyboard.background` | `keyboard.background.*` | TODO | 解析 | 已确认 |
| 8 | `schemas` 并集追加而非整段替换（易误归入列表替换） | `keyboard.<s>.schemas`、`correction.schemas`、`fuzzy_pinyin.schemas` | TODO（KeysConfigHelper） | 合并 | 已确认 |
| 9 | `long_press` 新版 `{display?, values}`，`display` 仅支持 `bubble`（写 key/both 按 bubble 处理并告警），但源码兼容直写单动作字段 | 手势槽 | TODO（KeysConfigHelper/KeyBinding） | 解析/合并 | 已确认 |
| 10 | `double_tap` 仅 `shift` 生效，其余键写了不生效 | `keys.<id>.double_tap` | TODO | 校验提示 | 已确认 |
| 11 | 仅外观覆盖（style-only merge）：`corner_radius/background(_dark)/text_color(_dark)` 覆盖保留原点按/长按/滑动 | `keys.<id>.*` | TODO（合并逻辑） | 合并 | 已确认 |
| 12 | 玻璃态（key alpha <100）阴影一律不画；暗色键帽透明度只压低不抬高 | `keyboard.key.alpha` | TODO | 渲染 | 已确认 |
| 13 | `shadow.elevation` 默认值：文档 1 / xime.yaml 0.5 / 源码 1 —— 核对 | `keyboard.shadow.elevation` | TODO | 渲染 | 待核对 |
| 14 | t9 `layout.rows` 与 26 键 `layout.rows` 结构不同（三列 left/rows/right） | `keyboard.t9.layout` | TODO | 布局 | 已确认 |
| 15 | 笔画键 id 为键面标签（`一丨丿丶乛* 分词 ， 英`），`分词`/`英` 随 locale 变化 | `keyboard.stroke.keys` | TODO | 布局/解析 | 已确认 |
| 16 | 九键 `candidates` 宽 3 / `space` 宽 1.8 / `enter` 宽 2 为默认覆盖 | `keyboard.t9.keys.*` | TODO | 布局 | 已确认 |
| 17 | v3.0 破坏性 schema：旧 `'` 逗号 → `comma`、旧长按数组、3 行 rows 等 | 全键盘段 | TODO（git 历史） | 版本门控/迁移 | 已确认 |
| 18 | 合并键 `[[q,w]]` → id `qw`：tap label=组字母、value=首字母；swipe_up 前 10 键输出 1–0；long_press 保留组内字母 | `layout.rows` 合并组 | TODO（v2.8.4） | 布局/默认手势 | 已确认 |
| 19 | 数字面板三列宽度比例固定 0.8/3.4/0.8，不受 keys.width 影响 | `keyboard.number.layout` | TODO（v3.2.0） | 布局 | 已确认 |
| 20 | 渐变 `angle`：0=左→右、90=下→上（非数学坐标） | background gradient | TODO | 渲染 | 已确认 |

## 追加格式

```md
| N | 一句话描述 | 配置路径 | 文件:类/函数 | 解析/合并/渲染/校验/导出 影响 | 已确认/待核对/已修复 |
```

> 阶段 0.2 通读 `KeysConfigHelper.kt` / `KeyBinding.kt` / `ui/keyboard/*` / `ui/theme/*` 时逐条补充。