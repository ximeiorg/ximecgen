# KeyboardScene 场景 IR（scene-ir）

> 状态：**v1 定稿**（阶段 2.1；IR 草案源自计划 §3.2 / §3.8）。类型落地于
> `crates/xime-keyboard-core`（`ir.rs` / `context.rs` / `interaction.rs` / `diff.rs`），
> `schema_version = 1`；字段变化时递增并重 bless 黄金快照。
> 原则：最小图元集合（非通用 UI 框架）、单位 dp、确定性（同输入字节级一致）、
> 分层 + 稳定 ID + 内容哈希。

## 1. 输入

- `ResolvedConfig`（+ 选中方案、明暗、当前 section、目标版本能力集）
- `PreviewContext`（`context.rs`，一次场景计算的完整输入）：

| 字段 | 说明 |
| --- | --- |
| `device` | 设备档：`phone_portrait` / `phone_landscape` / `tablet`（`smallestWidth ≥ 600dp`）/ `floating_window` |
| `width_dp` / `height_dp` | 可用区域宽高（dp） |
| `scale` | 设备缩放（渲染器按此输出整数像素） |
| `safe_area` | 安全区内边距 `{top,right,bottom,left}`（dp） |
| `dark` | `light` / `dark` / `follow_system` |
| `is_ascii` | 中英状态 |
| `shift` | `off` / `single` / `caps` |
| `section` | 当前键盘 section / 面板（`qwerty`、`number`、`t9` …） |
| `scheme` | 当前选中配色方案名（`color_schemes` 键） |
| `language` | 语言/方案名（空格键文案、候选栏示例等） |
| `candidate_bar` | 候选栏状态：`items`（静态示例内容）+ `selected` 下标；缺省不显示 |
| `fonts` | 字体资源表：字体族名 → 工程资源路径（查找规则 `docs/font-policy.md`） |
| `backdrop` | 玻璃态预览模拟 backdrop：`none`（缺省）/`warm`/`cool`/`night`；在背景层最底绘制全屏渐变+装饰色块（预览近似） |

- `KeyboardScene` 另带 `target_version`（目标 Xime 版本，黄金快照与兼容展示用）。

## 2. 单位与坐标系

- 逻辑 **dp**；渲染器按 `scale` 输出整数像素（RGBA）。
- 原点：键盘区域左上角；z-order 由场景数组顺序决定。
- 哈希/JSON 中的浮点为 f32 canonical 序列化（同输入字节级一致）。

## 3. 图元（最小集合）

| 图元 | 关键字段 |
| --- | --- |
| `Group` | children、`transform`（平移 offset + scale，动画用；缺省 = 单位变换，不序列化） |
| `Clip` | 矩形裁剪 + content |
| `RoundedRect` | 纯色 / 线性渐变（多色标 + angle，0=左→右、90=下→上）/ 图片填充、每角圆角 `[tl,tr,br,bl]`、opacity、rim、shadow、blur_radius |
| `Text` | 文本、字体族/字号/bold、颜色、`align`（center/left/right）+ `vertical`（top/center/bottom 基线锚点）、max_lines、ellipsize |
| `Icon` | 语义图标 id（见下） |
| `Image` | 背景图/模板资源 + fit（cover/contain/fill/fit_width/fit_height/none）+ overlay_alpha |
| `Bubble` | 长按气泡/滑动提示背板：rect、anchor_key、items（rect/label/icon）、selected、opacity（淡入动画，缺省 1） |
| `Overlay` | kind（按压高亮、滑动提示层等）+ content |

图标 id 清单（v1，渲染器内置矢量路径）：`shift` / `shift_caps` / `delete` /
`enter` / `space` / `earth` / `symbol` / `emoji` / `voice` / `cursor_left` /
`cursor_right` / `back` / `open_symbols`。新图标随 2.4 按需扩充并递增
`SCHEMA_VERSION`。

## 4. 分层（z-order 固定顺序）

1. `background`：键盘底板、背景图/渐变、玻璃 backdrop
2. `candidate_bar`：候选栏
3. `keys`：键帽 + 文案 + 手势提示 + 阴影
4. `overlays`：按压高亮、气泡、长按列表、滑动提示

- 每层带内容哈希 `KeyboardScene::layer_hashes()`（层节点 canonical JSON +
  blake3），空层哈希恒定可复现，供脏区/缓存（`docs/preview-pipeline.md`）。
- **稳定节点 ID** = 层名 + 索引路径（`NodePath::as_id()`，如 `keys/2/1`），
  由结构决定、跨构建稳定；`KeyboardScene::node_ids()` 按层序深度全列出。
  用途：渲染缓存 key、差值定位、测试断言。

## 5. 语义元数据

每个键节点（`KeyMeta`，随场景输出）：

```text
key_id, section, hit_rect(dp),
gesture_regions { tap, double_tap, long_press, swipe_up, swipe_down, swipe_left, swipe_right }（未配置槽位不出现）,
config_pointer (JSON Pointer → 配置树，如 /keyboard/qwerty/keys/q)
```

用途：渲染器命中测试、编辑器点键定位配置、测试与无障碍标号、语义树暴露。

## 6. 交互帧（InteractionFrame）

- 输入：`InputEvent`（`PointerDown/Move/Up/Cancel` + `Tick` 时间推进）。
- 输出（`interaction.rs`）：
  - `key_states`：key_id + 视觉状态（idle / pressed / active）；
  - `overlays`：overlay 图元（气泡内容/锚点/选中项、按压高亮、滑动提示）；
  - `commands`：预览反馈命令（`set_panel` / `toggle_ascii` / `shift_single` /
    `shift_caps` / `press_key` / `show_bubble` / `dismiss_bubble` / `commit_text`，
    不接真实 IME）；
  - `animation`：`AnimSpec`（时长 ms + 缩放比等参数，渲染器/平台执行）。
- 状态机本体与事件处理在阶段 2.3 实现（契约已定）。

### 6.1 编辑态 / 模拟态（已定稿）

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

- 字号选择规则、多行/截断/省略、label 首行/多行、面板写死字号 —— **core 决定**
  （写入 `TextNode`：font_family / font_size / bold / align / vertical /
  max_lines / ellipsize）；shaping/断行/光栅化由共享渲染器统一执行
  （cosmic-text，`docs/font-policy.md`）。
- `vertical` 为文本框内纵向锚点（基线定位约定）；`max_lines: 0` = 不限行数。

## 8. 渲染器依赖（2.1 确认，wasm 随 CI 验证）

| crate | 版本 | 用途 |
| --- | --- | --- |
| `tiny-skia` | 0.11 | 图元光栅化（圆角/渐变/裁剪/混合） |
| `cosmic-text` | 0.19 | 整形 / 断行 / 布局；内部使用 harfrust（rustybuzz 分支），**无需直依赖 rustybuzz** |
| `fontdb` | 0.23 | 字体数据库（与 cosmic-text 依赖同版本，避免双份） |
| `swash` | 0.2 | 字形位图（2.4 字形 atlas） |
| `image` | 0.25 | 背景/资源图解码 |

验证：`cargo check -p xime-keyboard-render --target wasm32-unknown-unknown`。
SVG 不参与预览/黄金基线（决策见计划 §3.2）。

## 9. 确定性与测试

- 序列化（serde_json, preserve_order）+ blake3 内容哈希：
  - `KeyboardScene::content_hash()`：整场景；同 `(文档, 基座, 上下文)` 字节级一致。
  - `KeyboardScene::layer_hashes()`：四层分量。
  - `Node::content_hash()`：单节点（渲染缓存 key 的节点分量）。
- 黄金快照：`crates/xime-keyboard-core/tests/golden/scene_v1.json`；
  变更黄金 `XIMECGEN_BLESS=1 cargo test -p xime-keyboard-core --test scene_test`。
- **场景差值**（`diff.rs`，`KeyboardScene::diff()`）输出 `SceneDiff`：
  - `context_changed` / `target_version_changed`；
  - `changed_layers`：内容有变化的层（固定 z-order 序）；
  - `changed_nodes`：变化的节点稳定 ID（下降到最深层；Group 自身字段变化
    记 Group 路径；容器增删记位置路径）；
  - `changed_keys`：语义变化的键（按 key_id 对齐，新增/删除/命中或元数据变化）。
- 配置路径 → 编辑动作的失效映射表在阶段 2.5（`docs/preview-pipeline.md` §3）。

## 10. Rust 类型（已落地 `crates/xime-keyboard-core`）

```rust
pub enum Node { Group, Clip, RoundedRect, Text, Icon, Image, Bubble, Overlay }
pub struct KeyboardScene { schema_version, context, target_version, layers: Layers, keys: Vec<KeyMeta> }
pub struct Layers { background, candidate_bar, keys, overlays: Vec<Node> }
pub struct InteractionFrame { key_states, overlays, commands, animation }
```

导出见 `lib.rs`；遗留项：旧版文档对照（`keyboard-config.html` 旧 schema 字段
识别/迁移提示）随 2.2 布局实现时补。