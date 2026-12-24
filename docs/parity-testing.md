# Parity 测试（parity-testing）

> 状态：骨架（源自计划 §5）。目标：证明「同一份配置在 Xime 真机与本渲染器上表现一致」。

## 1. 层级

1. **配置层**：解析/合并/校验单测 + fixture 回归 + Resolved JSON golden（`cargo test`）。
2. **场景层**：`KeyboardScene` JSON 黄金快照（版本化，变更需说明）+ 确定性哈希。
3. **视觉层**：`xime-keyboard-render` 输出 PNG 黄金快照 + 真机参考图对比。
4. **跨端显示层**：GPUI 纹理 / Web Canvas 显示截图 vs 共享渲染器基线（验证显示管线无缩放/颜色偏差）。

## 2. 参考截图环境（固定条件）

- 模拟器/真机：分辨率 **1080×2412**、固定 density、locale（zh_CN）、关闭动画（`window_animation_scale=0` 等）、固定候选内容。
- 平板档 + 横屏各一套配置。
- 截图矩阵：模板 × 页面（中文 26/英文 26/九键/数字/常用符号/平板/笔画）× 明暗。
- 对比只取键盘区域（或固定候选栏），排除状态栏/导航栏。

## 3. 对比指标

- **几何/颜色断言优先**（键矩形、色值采样）。
- 像素差异率阈值 + 差异热图。
- 阈值与豁免清单：Android-only 效果（动态取色/窗口模糊近似）、抗锯齿差异、hinting。
- 工具：`tools/ximecgen-cli` 子命令（`snapshot` / `compare`，阶段 2 实现）。

## 4. 黄金快照流水线

- 渲染 PNG 由 CI 存档；review 工具查看差异热图。
- 允许显式更新基线（提交需说明）；SVG 不作为基线。
- 真机对比流程：固定 AVD → 批量截图 → 键盘区域裁剪 → 对比报告。

## 5. 性能基线

- 360dp 宽 26 键场景构建 < 2ms（开发机，debug 放宽）。
- 实时预览指标见 `docs/preview-pipeline.md` §性能。

## 6. TODO

- [ ] 固定 AVD 配置文档（阶段 0.4）
- [ ] 参考截图采集脚本（adb）
- [ ] CLI `snapshot` / `compare` 设计
- [ ] 阈值初稿与豁免清单