# KeyboardScene 场景 IR（scene-ir）

> 状态：骨架（IR 草案源自计划 §3.2 / §3.8）。阶段 2.1 定稿为版本化 schema + Rust 类型。
> 原则：最小图元集合（非通用 UI 框架）、单位 dp、确定性（同输入字节级一致）、分层 + 稳定 ID + 内容哈希。

## 1. 输入

- `ResolvedConfig`（+ 选中方案、明暗、当前 section、目标版本能力集）
- `PreviewContext`：设备档（手机竖/横、平板 ≥600dp、浮窗）、可用宽高 dp、安全区、密度、`dark`（浅/深/跟随）、`is_ascii`、Shift（off/single/caps）、当前面板、候选栏状态、字体资源表、语言/方案名。

## 2. 单位与坐标系

- 逻辑 **dp**；渲染器按设备 scale 输出整数像素（RGBA）。
- 原点：键盘区域左上角；z-order 由场景数组顺序决定。

## 3. 图元（最小集合）

| 图元 | 关键字段 |
| --- | --- |
| `Group` | children、transform（平移/缩放，动画用） |
| `Clip` | 矩形裁剪 |
| `RoundedRect` | 纯色 / 线性/径向渐变（多色标+角度）/ 图片填充、每角圆角、透明度、rim、阴影参数 |
| `Text` | 文本、字体族/字号/字重、颜色、对齐、最大宽/行数/省略、基线锚点 |
| `Icon` | 语义图标 id（shift/delete/enter/space/earth/symbol/emoji/voice/cursor…） |
| `Image` | 背景图/模板资源 + fit |
| `Bubble` | 长按气泡/滑动提示背板 + 列表项 |
| `Overlay` | 按压高亮等状态层 |

## 4. 分层（z-order 固定顺序）

1. `background`：键盘底板、背景图/渐变、玻璃 backdrop
2. `candidateBar`：候选栏
3. `keys`：键帽 + 文案 + 手势提示 + 阴影
4. `overlays`：按压高亮、气泡、长按列表、滑动提示

每层带稳定 ID 与内容哈希，供脏区/缓存（§3.8、`docs/preview-pipeline.md`）。

## 5. 语义元数据

每个键节点：

```text
key_id, section, hit_rect(dp),
gesture_regions { tap, double_tap, long_press, swipe_up, swipe_down, swipe_left, swipe_right },
config_pointer (JSON Pointer → 配置树),
state: pressed / active / shift / caps
```

用途：渲染器命中测试、编辑器点键定位配置、测试与无障碍标号、语义树暴露。

## 6. 交互帧（InteractionFrame）

- 输入：`PointerDown/Move/Up/Cancel` + 时间推进。
- 输出：key 状态变化 + overlay 场景（气泡内容/锚点/选中项）+ 预览命令（`SetPanel/ToggleAscii/ShiftSingle|Caps/PressKey/ShowBubble/CommitText`）+ 动画参数（时长/曲线/缩放比）。

## 6.1 编辑态 / 模拟态（已定稿）

预览组件 `KeyboardPreview` 三种模式（props 声明，见 `docs/refactor-plan.md` §3.9）：

| 模式 | 点击行为 | 输出事件 | 用途 |
| --- | --- | --- | --- |
| `Static` | 无交互（仅纹理展示） | — | 模板卡片/缩略图/文档 |
| `Select`（编辑态） | 单击选中键 → 高亮 + 抛出 `key_selected(key_id, config_pointer)`，驱动右侧检查器/表单定位 | `key_selected` | 编辑配置、点键定位 |
| `Interactive`（模拟态） | 单击触发按键反馈（按压态、气泡、面板切换、上屏文本） | `action_previewed / commit_text / panel_changed` | 手势演示与测试 |

- 工具条提供模式切换；`Alt` 临时切换（编辑↔模拟）可选。
- 交互状态与文档解耦：编辑配置不重置设备/明暗/面板/输入缓冲；交互不写入 YAML。
- 语义树同时暴露给自动化测试与无障碍层（命中矩形/标签/手势分区/状态）。

## 7. 文本排版契约

- 字号选择规则、多行/截断/省略、label 首行/多行、面板写死字号 —— **core 决定**；shaping/光栅化由共享渲染器（cosmic-text/swash）统一执行（`docs/font-policy.md`）。

## 8. 确定性与测试

- 序列化（serde_json, preserve_order）+ 内容哈希；同一 `(文档, 基座, 上下文)` 输出字节级一致。
- 场景差值输出：编辑路径 → 受影响层/节点。

## 9. Rust 类型草案（阶段 2.1 落 `crates/xime-keyboard-core`）

```rust
pub enum Node { Group, Clip, RoundedRect, Text, Icon, Image, Bubble, Overlay }
pub struct KeyboardScene { layers: [Layer; 4], meta: SceneMeta }
pub struct InteractionFrame { keys: KeyStates, overlays: Vec<Node>, commands: Vec<Command>, anim: AnimParams }
```

TODO：完整字段定义、版本字段（`schema_version`）、图标 id 清单。