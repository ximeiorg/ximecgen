# Parity 矩阵（parity-matrix）

> 状态：骨架 + P0/P1/P2 条目（源自计划 §3.2 覆盖清单）。
> 列：**ID / 条目 / Xime 源码定位 / 配置字段 / 优先级 / 测试用例 / 状态**。
> 状态值：`未开始` / `实现中` / `已实现` / `近似（标注）` / `不支持（标注）` / `豁免`。

## P0（首版必须）

| ID | 条目 | 源码定位 | 配置字段 | 测试 | 状态 |
| --- | --- | --- | --- | --- | --- |
| P0-01 | 26 键中文/英文手机竖屏（qwerty/qwerty_en） | TODO | `keyboard.qwerty*` | TODO | 未开始 |
| P0-02 | qwerty_14/17/18 合并键布局 + 自定义全键盘段（type: full） | TODO（v2.8.4） | `layout.rows` 合并组 | | 未开始 |
| P0-03 | 行布局：数组/对象行、≤5 行、缺行补齐、columns、row_align、行宽 width | TODO | `layout.*` | | 未开始 |
| P0-04 | 键宽权重、功能键默认宽度、合并键组、标量行 | TODO | `keys.<id>.width` | | 未开始 |
| P0-05 | 键间距 spacing_x/y 及各键盘覆盖 | TODO | `keyboard.key.*` | | 未开始 |
| P0-06 | 键圆角与各键盘覆盖、平板圆角规则 | TODO | `keyboard.key.*` | | 未开始 |
| P0-07 | 手势 7 槽位 + 字符串简写 + long_press 结构 + display/bubble 独立 | TODO | 手势字段 | | 未开始 |
| P0-08 | keyboard.actions 预设 + {use} + 动作/命令全集 + 未知降级 | TODO | `keyboard.actions` | | 未开始 |
| P0-09 | 按键样式：分类配色、按键级外观覆盖、button_layout、多文案/提示/图标、字号规则 | TODO | keys/style | | 未开始 |
| P0-10 | 配色：color_schemes 全字段 + 三种 Background + 派生 + dynamic_color 近似 | TODO | `color_schemes.*` | | 未开始 |
| P0-11 | keyboard.background 玻璃态（alpha/blur/corner、阴影禁用、暗色补偿） | TODO（v3.6.0） | `keyboard.background` | | 未开始 |
| P0-12 | 键盘底板 + 候选栏基础样式 | TODO | — | | 未开始 |
| P0-13 | number 面板（columns 三列、功能键、back 记忆、动作覆盖） | TODO（v3.2.0） | `keyboard.number` | | 未开始 |
| P0-14 | common_symbols 面板（full、中文形态、symbol 键名怪癖） | TODO（v3.2.0） | `keyboard.common_symbols` | | 未开始 |
| P0-15 | 平板变体 number_tablet / common_symbols_tablet | TODO | `keyboard.*_tablet` | | 未开始 |
| P0-16 | T9：三列 layout、keys、side_symbols、内置默认、外观限制、type: t9 多变体 | TODO | `keyboard.t9` | | 未开始 |
| P0-17 | 笔画 stroke（标签 id、locale、side_symbols、默认手势、配色） | TODO | `keyboard.stroke` | | 未开始 |
| P0-18 | 手写 handwriting（标点列/底栏 id、完整按键外观） | TODO | `keyboard.handwriting` | | 未开始 |
| P0-19 | 平板基础档 qwerty_tablet / qwerty_en_tablet（整段替换、内衬规则） | TODO | `keyboard.*_tablet` | | 未开始 |
| P0-20 | 气泡/长按列表/按压提示呈现规则 + overlay 锚点（夹取/换向） | TODO | display/bubble | | 未开始 |
| P0-21 | 交互状态机：点按/长按/双击/四向滑动/Shift/中英/面板切换/删除命令 | TODO | — | | 未开始 |
| P0-22 | 编辑态/模拟态区分 | — | — | | 未开始 |

## P1（1.0 前）

| ID | 条目 | 状态 |
| --- | --- | --- |
| P1-01 | 手机横屏（拆分行、阶梯缩进、紧凑字号、2dp 行距） | 未开始 |
| P1-02 | 平板 *_tablet 全键盘细节 + 覆盖键 | 未开始 |
| P1-03 | 阴影（elevation/shape_radius、玻璃禁用） | 未开始 |
| P1-04 | key.alpha/alpha_dark、rim、玻璃分层合成 | 未开始 |
| P1-05 | 字体配置四字体路径规则 + ChaiPUA 回退 | 未开始 |
| P1-06 | 轨道切换与状态全集（含 switch_route/cycle_schema/select_candidate 等） | 未开始 |
| P1-07 | 图片背景加载（themes/）与 key/candidate_bar 背景渲染 | 未开始 |
| P1-08 | 非视觉配置解析/校验/保留（correction/fuzzy/metadata/style PC） | 未开始 |
| P1-09 | 自定义 section / type 选择器、多 T9/笔画变体编辑 | 未开始 |

## P2

| ID | 条目 | 状态 |
| --- | --- | --- |
| P2-01 | 音效预览（piano ogg） | 未开始 |
| P2-02 | dynamic_color 预览近似标注增强 | 未开始 |
| P2-03 | 动画打磨、模板缩略图批量生成、导出预览图 | 未开始 |
| P2-04 | 真机截图大矩阵自动回归 | 未开始 |
| P2-05 | 旧版 schema（v2.x）迁移辅助 | 未开始 |

> 阶段 0.2 时逐项补「源码定位 / 配置字段 / 测试用例」列；阶段 2 起随实现更新状态。