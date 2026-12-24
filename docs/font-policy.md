# 字体策略（font-policy）

> 状态：骨架（源自计划 §3.2 文本与字体策略、`config-coverage.md` §0.13）。
> 关键约束：**文本测量/排版规则在 core，整形/光栅化在共享渲染器（cosmic-text/swash），各端不调用平台文本系统**。

## 1. 配置字段

| 字段 | 用途 | 默认 |
| --- | --- | --- |
| `keyboard.fonts.key_font` | 键帽文案 | TODO |
| `keyboard.fonts.key_label_font` | 键标签 | 回退内置 **ChaiPUA**（支持 CJK 扩展区字根；基座内 `ChaiPUA-0.2.7-snow.ttf`） |
| `keyboard.fonts.candidate_font` | 候选栏 | TODO |
| `keyboard.fonts.comment_font` | 注释/编码 | TODO |
| `style.key_font` 等旧别名 | 兼容 | 与 `keyboard.fonts` 优先级 TODO 核对 |

## 2. 路径规则（Xime 行为）

源码定位：`ui/keyboard/Fonts.kt`（AppFonts，头部注释即规则）。

- `/` 开头（绝对路径）→ 从根目录找起（如 `/fonts/myfont.ttf`）
- 含 `/` 但不以 `/` 开头 → 相对 `rime/` 目录（如 `fonts/myfont.ttf`）
- 仅文件名 → 相对 `rime/` 目录查找（如 `myfont.ttf`）
- 扩展名：`.ttf` / `.otf` / `.woff` / `.woff2`（导入到 `rime/fonts/`）
- 加载失败 → 回退默认字体；键标签 CJK 扩展区字根回退内置 `ChaiPUA-0.2.7-snow.ttf`（assets 内）

## 3. 本项目策略

### 3.1 捆绑字体

- 首版捆绑：界面字体 + 键盘默认 CJK/拉丁（候选：Noto Sans SC / ChaiPUA 随 Xime 基座 + 开源拉丁）。TODO 阶段 0 定稿清单与许可。
- 同一份字体文件被桌面与 WASM 加载（Web 不走浏览器系统字体测量）。

### 3.2 查找链（预览端）

1. 工程/模板 `fonts/` 资源 → 2. `.xly` 内 `fonts/` → 3. 基座 `rime/fonts/` 语义 → 4. 内置捆绑默认。

### 3.3 文本规则（core 决定，渲染器执行）

- 字号选择规则（长度兜底、面板功能键 14sp 写死等，见 quirks #3）。
- 多行 label / 截断 / 省略 / 基线锚点。
- shaping、断行、字形光栅化：`cosmic-text` + `fontdb` + `rustybuzz` + `swash`；字形缓存（atlas）。

### 3.4 黄金测试口径

- 共享渲染器输出为基准；与 Xime 真机对比允许字体实现差异，几何/字号/文本框按约定对齐。

## 4. TODO

- [ ] 首版捆绑字体清单 + 许可核对
- [ ] `keyboard.fonts` vs `style.*` 优先级源码核对
- [ ] WASM 端字体加载方案（fetch + fontdb insert）
- [ ] ChaiPUA 覆盖范围验证（CANGJIE 字根区）