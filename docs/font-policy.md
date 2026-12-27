# 字体策略（font-policy）

> 状态：阶段 0.2 完成：字段/路径/回退核对 + 首版捆绑字体清单与许可初稿。
> 源码依据：`ui/keyboard/Fonts.kt`（`AppFonts`）、`KeysConfigHelper`（`KeyboardFontConfig` / `mergeFontConfigs` / `parseKeyboardFontsYamlText`）、`KeyboardLayout.kt` 与 `KeyButton.kt` 使用字体处、`xime.yaml` 基座、`ui/keyboard/CandidateBar.kt`。
> 关键约束：**文本测量/排版规则在 core，整形/光栅化在共享渲染器（cosmic-text/swash），各端不调用平台文本系统**。

## 1. 配置字段与默认回退（Xime 行为）

| 字段 | 用途 | 默认/回退（`AppFonts`） | 合并语义 |
| --- | --- | --- | --- |
| `keyboard.fonts.key_font` | 键帽主文案、空格文案、功能键文本（`keyFontFamily`/`keyTypeface`） | 空/加载失败 → 系统默认（Typeface.DEFAULT / FontFamily.Default） | custom 值（含空串显式清空）?: builtIn 非空白 ?: `""` |
| `keyboard.fonts.key_label_font` | 手势提示/下滑提示/角标/气泡/字根标签（`keyLabelFontFamily`/`keyLabelTypeface`） | 空/加载失败 → **内置 `ChaiPUA-0.2.7-snow.ttf`**（支持 CJK 扩展区字根） | 同上 |
| `keyboard.fonts.candidate_font` | 候选文字（`candidateFontFamily`） | 空/加载失败 → 系统默认 | 同上 |
| `keyboard.fonts.comment_font` | 候选注释/拆分（`commentFontFamily`） | 空/加载失败 → 系统默认 | 同上 |

- `style.key_font` 等旧别名：`StyleConfig` 有字段但 `mergeStyle` 不合并、无读取点 → **无效**（quirk #3）。
- 字体配置加载时机：`KeysConfigHelper.loadConfig` → `AppFonts.loadCustomFonts(keyboardFontConfig)`；按配置 `hashCode` 跳过重复加载，配置重载时刷新并清粗体缓存。
- 字体用于气泡（`SwipeBubble` 的 `keyLabelTypeface`/`keyTypeface`）、KeyButton、空格键、笔画/手写/T9 文本等；候选栏用 `candidateFontFamily`/`commentFontFamily`。

## 2. 路径查找规则（`AppFonts.resolveFontPath`）

| 写法 | 示例 | 实际查找位置 |
| --- | --- | --- |
| 以 `/` 开头 | `/fonts/MyFont.ttf` | `filesDir/<去前导/>`（应用数据根目录，如 `files/fonts/...`） |
| 以 `rime/` 开头 | `rime/fonts/MyFont.ttf` | `filesDir/rime/fonts/MyFont.ttf` |
| 其他包含 `/` 的相对路径 | `fonts/MyFont.ttf` | `filesDir/rime/fonts/MyFont.ttf` |
| 仅文件名 | `MyFont.ttf` | `filesDir/rime/MyFont.ttf`（配置文件同目录） |

- 空/空白路径 → 未配置（用默认）；文件不存在或加载异常 → 记录日志警告，回退默认字体（不阻塞配置加载）。
- 导入：Xime 文档支持上传 `.ttf/.otf/.woff/.woff2` 到 `rime/fonts/`；但 Android 加载使用 `Typeface.createFromFile`（平台通常仅直接支持 ttf/otf/ttc）——**woff/woff2 实际兼容性待真机核对**；本项目共享渲染器 `fontdb` 默认也不直接解析 woff2，如要支持需先解码为 ttf/otf 或限制为 ttf/otf/ttc，并在校验中提示（记录为 Q-34 待核对）。
- 字体查找与背景图片路径规则一致（`src` 同四规则，不回退 `fonts/`）。

## 3. 字号/字体大小规则（预览渲染摘要）

完整字号与截断规则见 `docs/layout-geometry.md` §2.4/§4–§9；关键点：
- 键主文案长度兜底：`KeyButton` `>2 ? 14sp : 16sp`；`SwipeableKeyButton` 标准 `>2 ? 14sp : 18sp` / compact `>2 ? 13sp : 16sp`；图标 16/20dp；
- 上/下滑提示默认 8–9sp（视组件；`KeyboardLayout` 行默认 9sp），乘 `adaptiveHintScale × LocalHintExtraScale`；平板 1.35×；中文下滑提示额外 ×0.85；压缩/截断：标准 `KeyButton` 上滑提示 4 字符、滑动键上滑 2 字符、下滑 12 字符/3 行；compact 上滑 2 字符、下滑 12 字符/3 行；
- 面板值键：number 走默认（14/16sp）、common_symbols 20sp；ctrl 文本键 common_symbols 14sp；T9 数字 16sp/compact 13、候选 13/11、ctrl 未指定/11；笔画主字 16/13、符号 13/11、ctrl 未指定/11；手写 16sp×1.35 平板；
- 候选栏默认 19sp（用户偏好 `candidateTextSize`），注释字号 = `candidateSize * 11/19`；空格主文案 14sp，左下提示 10sp，空格图标 18dp。

## 4. 本项目字体策略

### 4.1 首版捆绑字体清单（初稿，已核对许可）

| 用途 | 字体 | 来源/许可 | 备注 |
| --- | --- | --- | --- |
| 键标签/字根（`key_label_font` 默认） | `ChaiPUA-0.2.7-snow.ttf`（随 Xime assets，438,568 bytes） | https://github.com/tansongchen/input ，**GPL-3.0**（GitHub API 核对；与项目 GPL-3.0-or-later 兼容）；保留出处/许可说明 | 与 Xime 基座一致；Xime `assets/readme.md` 记录出处；CJK 扩展区字根覆盖需抽样验证（PUA 字体） |
| 键盘/候选默认 CJK + 拉丁（`key_font`/`candidate_font` 空时兜底） | **Noto Sans SC**（常规/中等/粗体按需）+ **Noto Sans**（拉丁/数字） | **SIL OFL-1.1** | 替代各平台系统字体实现确定性渲染；首版可只带 Regular/Medium/Bold 常用字重；WASM 可裁剪子集+按需加载 |
| 应用界面/WASM 空字体库兜底 | **Inter**（Regular/Medium/SemiBold） | **SIL OFL-1.1** | GPUI UI 与 Web 首帧必需（GPUI Web 字体库为空） |
| YAML/代码编辑器（可选） | **JetBrains Mono** 或使用系统等宽字体（首版可不捆绑） | **SIL OFL-1.1**（若捆绑） | 仅影响编辑区观感，不影响键盘预览像素一致性 |

- 许可合规：随应用 `LICENSES/` / About 页列出字体名称、版权与许可全文；`ChaiPUA` 额外标注来源仓库与 GPL-3.0；Xime 原始 assets 文件不修改。
- **不**默认依赖系统字体做键盘渲染（`fontdb` 可加载系统字体作为兜底但需显式启用并记录）；Web 加载同一份捆绑字体文件（WASM 内存/`add_fonts`），不走浏览器字体测量。
- 体积控制：Noto Sans SC 全字库较大；构建期做常用字符子集（GB2312/常用 3500 + 模板实际字符）并保留“缺字回退/按需下载完整字库”策略；具体子集大小在阶段 2 实测后确定。
- 自定义字体：`keyboard.fonts` 指向模板/工程 `fonts/` 或 `.xly` 内 `fonts/`（xly 解包到工程资源目录），映射规则与 Xime 一致（预览工程内 `fonts/xxx.ttf` 等价 `rime/fonts/xxx.ttf`）。

### 4.2 查找链（预览端）

1. 工程/模板 `fonts/` 资源（对应 Xime `rime/fonts/` 语义）→ 2. `.xly` 解包资源 `fonts/` → 3. 内置捆绑默认字体（§4.1）→ 4. 可选系统字体兜底（仅桌面，显式设置开启）。

- 路径解析兼容 Xime 四种写法（按 §2 映射到工程目录）；失败/缺失记录校验警告并回退默认，不阻塞渲染。
- 字体加载异步（不阻塞 UI）；就绪后触发受影响场景重光栅化（invalidate 字体集缓存）。
- **路径 → 族名**：配置 `key_font` 等值为路径，整形按族名匹配——共享渲染器
  `FontStore` 载入字体文件时按**文件名干**（小写）登记新增 family，渲染文本时
  `family_for` 反查（未命中回退原名，cosmic-text 内部再回退）；多字体库下
  模板字体确定性生效（回归 `corpus_render_test.rs::template_font_applies_over_multiple_faces`）。
- CLI `preview render --font <path>` 显式传字体**文件**（可重复，直接载入）；
  缺省扫工程根/文件同级/cwd 的 `fonts` 与 `assets/fonts` 目录。

### 4.3 文本规则（core 决定，渲染器执行）

- 字号选择规则：上述各组件规则 + 长度兜底 + 自适应缩放（按键高度 / 56dp clamp 1..1.5；提示缩放 = 1+(c-1)*1.5 clamp 1..1.7；平板 extra 1.35）由 core 计算输出（`Text` 图元含最终字号/字体角色/截断/行数/偏移）。
- 多行 label（数组 `join("\n")`）与截断：上滑/下滑提示、compact 多行等规则逐项映射；`@` 图标不显示文字只显示图标（icon 名映射到内置矢量图标/系统图标；预览用内置矢量图标集）。
- shaping/断行/字形光栅化：`cosmic-text` + `fontdb` + `rustybuzz` + `swash`，统一 atlasing/缓存；文本测量以同一套字体与参数执行，各端仅显示纹理。

### 4.4 黄金测试口径

- 共享渲染器输出 PNG 为基准；与 Xime 真机对比允许两套文本实现（Android Skia/Compose vs cosmic-text）的字形抗锯齿/微调差异，但字号、文本框、行数、对齐、截断位置与基线参数需对齐；字体文件不一致导致的差异需单独记录并校准测试字体清单。
- 字体缺失/回退路径必须有单测（含 ChaiPUA 回退、自定义字体存在/越界/失败）；WASM 字体加载 smoki 测试。

## 5. 剩余 TODO（阶段 2 落地）

- [ ] 生成 Noto Sans SC 子集与许可文件目录；实测包体/初始化耗时
- [ ] 验证 ChaiPUA 对常用五笔/仓颉字根的覆盖（抽样字表；缺字记录回退策略）
- [ ] 核对 Android `Typeface.createFromFile` 对 `.woff/.woff2` 的支持差异并决定校验提示
- [ ] WASM 端字体加载（fetch + fontdb 内存源）与首帧字体就绪策略
- [ ] 字体族角色（keyFont/keyLabelFont/candidateFont/commentFont/UI font）在 Scene IR `Text` 中的映射与缓存 key 设计
