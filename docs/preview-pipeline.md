# 实时预览管线（preview-pipeline）

> 状态：核心侧落地（阶段 2.5）。失效映射 `xime-keyboard-core::invalidation`、
> 渲染/整形缓存与单飞 `xime-keyboard-render::{render_cache, text}`、
> 性能基准 `tests/preview_perf_test.rs`；宿主线程接线（§5）随阶段 3/4。

## 1. 数据流

```
编辑事件（表单/取色/手势/YAML/资源）
  → 文档变更集（JSON Pointer 路径列表）
  → [后台] merge + resolve + validate（受影响部分优先）
  → [后台] keyboard-core 布局 → KeyboardScene（分层 + 稳定 ID + 内容哈希）
  → [后台] keyboard-render 光栅化（按层/节点哈希增量）→ RGBA 纹理
  → [UI] 贴最新纹理 + overlay 动画
```

## 2. 单飞与防抖

- 每次变更单调递增 `revision`；后台只保留最新任务，过期结果丢弃/取消（single-flight）。
- YAML 输入防抖 120–250ms（可配置）；表单/拖拽帧合并。
- 解析失败保留上次有效预览 + 诊断（不闪白）。
- 资源异步加载/解码缓存；字体就绪触发重光栅化。

## 3. 失效范围表（配置路径 → 重算范围）

| 编辑 | 失效范围 |
| --- | --- |
| `keys.<id>` 文案/手势 | 该键节点 + overlay（不重排） |
| 主题颜色/按键样式 | 配色层 + 受影响键（不重算几何） |
| `layout.rows` / spacing / 设备尺寸 / 字体 | 几何重排 + 全键重绘 |
| 背景图/渐变 | 仅背景层 |
| 交互状态（按下/气泡） | 仅 overlay 层（静态底层复用） |

## 4. 缓存

- 渲染缓存 key：`(节点哈希, 宽高, scale, 字体集)`；未变层直接合成。
- 字形 shaping 缓存 + 字形 atlas；纹理缓存 LRU 上限。
- 动画：core 给时间曲线参数，overlay 精灵合成/变换，不整帧重光栅化。
- 窗口缩放/DPI 变化：拖动期间降倍率或延迟重绘，停止后全分辨率输出。

## 5. 线程

- 桌面：GPUI `background_spawn` 或独立线程 + channel；UI 只收纹理/交互帧补丁；同时最多一个渲染任务。
- Web（统一 GPUI）：重活进 Worker（OffscreenCanvas 或回位图）。
- Web（React fallback）：~~Worker 内 core+render WASM，主线程 `ImageBitmap`~~ 已落地
  （2026-12-27，方案 B）：`xime-preview-wasm` 主线程编排（配置编辑场景构建百 ms 级，
  Worker 收益不抵序列化/往返成本，留待实测超标再迁）；双 canvas `putImageData` 直贴
  （base 帧缓存 + overlay 透明层；tick 30ms 只重绘 overlay 层）；工作台复刻后引擎
  生命周期归 `StagePanel`（画布在几何条件分支下延迟挂载，`status`/几何变化补画）。
- 交互状态与文档解耦：编辑不重置设备/明暗/面板/输入缓冲。

## 6. 性能目标（验收）

| 指标 | 目标 |
| --- | --- |
| 单键文案/手势/颜色编辑 | ≤ 50ms（目标 16–33ms） |
| 主题/明暗切换 | ≤ 100ms（1080×700 量级，含纹理上传） |
| 布局行修改/设备切换 | ≤ 200ms |
| 交互模拟稳态 | 60fps（预算兼顾 120Hz） |
| 内存 | 纹理/字形缓存有上限 + LRU |
| 解析失败 | 保留旧预览 |

## 7. TODO

- ~~场景差值输出~~ 已实现（阶段 2.1）：`KeyboardScene::diff()` / `layer_hashes()` / `Node::content_hash()`（`xime-keyboard-core` `diff.rs`）
- ~~失效范围映射表实现（配置路径 → diff 消费，阶段 2.5）~~ 已实现：`xime-keyboard-core::invalidation`（`scopes_for_pointers`，InvalidScope 六档 + Full 吸收）
- ~~性能基准：单键编辑 / 主题切换 / 布局修改~~ 已实现（阶段 2.5）：`xime-keyboard-render` `tests/preview_perf_test.rs`（debug 放宽 5×防回归；拖动取色随宿主阶段）
- ~~revision 单飞与取消测试~~ 已实现：`render_cache::RevisionGate`（过期 revision 丢弃）
- 缓存粒度说明：渲染缓存当前为**层**粒度（`RenderCache`，4 键有界）；节点级/脏矩形细化留阶段 3 GPUI 接线后按实测决定
- shaping 缓存正确性前提：文本原点整数对齐（缓存相对坐标 blit）+ `CacheKey` 子像素分箱 + 字体纪元整体失效（`ShapeCache`）