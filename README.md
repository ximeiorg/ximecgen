<p align="center">
  <img src="assets/icon/ximecgen-512.png" width="160" alt="ximecgen icon" />
</p>

<h1 align="center">Xime Config Generator</h1>

<p align="center">
  可视化编辑 <a href="https://github.com/ximeiorg/Xime">Xime 输入法</a> <code>xime.yaml</code> / <code>xime.custom.yaml</code> 的跨平台工具
</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg" alt="License" />
  <img src="https://img.shields.io/badge/Rust-stable-orange.svg" alt="Rust" />
  <img src="https://img.shields.io/badge/desktop-macOS%20%7C%20Linux%20%7C%20Windows-lightgrey.svg" alt="Desktop" />
  <img src="https://img.shields.io/badge/web-pnpm-ff69b4.svg" alt="Web" />
  <img src="https://img.shields.io/badge/CLI-xcg-2ea44f.svg" alt="CLI" />
</p>


## ✨ 功能特性

- **模板库与工程管理**：内置 Xime 模板快照，一键套用创建工程；支持导入 `.yaml` / `.xly` 布局包；最近工程与资源目录随工程管理（`.ximecgen/project.toml` 元数据不进入导出）。
- **可视化编辑器**：常规（metadata / 显示模式 / 主题 / 市场端点）、主题配色（`color_schemes` 与 13 组颜色、solid / gradient / image 背景）、键盘外观（后备色、圆角、间距、阴影、字体）、布局与手势（布局编辑、tap / 滑动 / 长按手势、九键快捷符号）、版本校验与原始 YAML。
- **交互式实时预览**：纯 Rust 共享渲染器（`tiny-skia` + `cosmic-text` / `swash`），对齐 Xime 真实渲染；按压、气泡、滑动、面板切换等交互可点可滑，后台增量管线 + 分层缓存驱动。
- **语义对齐与校验**：`schemas` 并集追加、`keyboard.actions` + `{use}`、section `type`、T9 / 笔画 / 手写等；保留字段顺序与未知字段，`y` / `n` 按 YAML 1.2 保持字符串；颜色 / 布局 / 手势动作 / URL 等结构校验。
- **AI 友好的 CLI（`xcg`）**：与桌面共享核心（`xime-workspace` 等），`--json` 统一信封、稳定退出码、stdin / stdout、`--dry-run`、原子写；覆盖工程生命周期、文档 `--key`/ops 编辑、设置、版本对比与特性矩阵、模板、资源、预览渲染与交互回放、导出、设备推送与自描述（`tools commands/parity/info/shortcuts`）。
- **多端桌面**：基于 GPUI Kit 的三栏工作台（模板库 / 我的工程 / 资源 + 预览舞台 + 检查器），支持 macOS / Linux / Windows。

## 🧱 架构

```
                      ┌──────────────────────────────┐
                      │        apps/desktop          │  GPUI 三栏工作台
                      ├──────────────────────────────┤
                      │         apps/cli (xcg)       │  AI / 脚本 / CI
                      └──────────────┬───────────────┘
                                     │
                 xime-keyboard-gpui ─┤  交互预览组件 KeyboardPreview
                 xime-keyboard-render┤  tiny-skia + cosmic-text 位图/PNG
                 xime-keyboard-core  ┤  布局 / 手势 / SceneIR
                 xime-config-core    ┤  YAML 解析 / 合并 / ops / 校验（WASM 可编译）
                 xime-versions       ┘  版本目录 / 特性矩阵
```

- **单向依赖**：`xime-versions` ← `xime-config-core` ← `xime-keyboard-core` ← `xime-keyboard-render` ← `xime-keyboard-gpui` ← `apps/desktop`；CLI 只依赖共享核心，不依赖 GPUI。
- **core / render 纯 Rust**：不依赖 GPUI / Compose / JS；共享渲染器输出 RGBA 位图 / PNG，SVG 不作为预览或黄金基线。
- **文档模型**：以 `serde_json::Value` 动态树保留字段顺序与未知字段，编辑统一走 `applyOps`（JSON Pointer），共享给桌面、CLI 与 Web WASM。
- **Web fallback**：React 壳 + `xime-config-core` WASM（`web/`），前端包管理统一使用 **pnpm**。

### 仓库结构

| 路径 | 说明 |
| --- | --- |
| `crates/xime-config-core` | 配置解析 / 合并 / ops / 校验核心（支持 `wasm32`） |
| `crates/xime-versions` | Xime 版本目录、基座与特性矩阵 |
| `crates/xime-keyboard-core` | 键盘布局、手势与 Scene IR |
| `crates/xime-keyboard-render` | 共享位图 / PNG 渲染器 |
| `crates/xime-keyboard-gpui` | GPUI 交互预览组件 `KeyboardPreview` |
| `crates/xime-layouts` | `.xly` 布局包（白名单 + 防路径穿越） |
| `crates/xime-device-link` | 设备发现与推送扩展点 |
| `apps/desktop` | GPUI 桌面应用（macOS / Linux / Windows） |
| `apps/cli` | `xcg` 命令行工具 |
| `web` | Web fallback（React + WASM） |
| `packaging` | 三端打包脚本与图标产物 |
| `docs` | 规格、调研与进度文档 |

## 🚀 快速开始

环境要求：Rust stable；Web 端需要 Node.js 22+ 与 pnpm。

### 桌面应用

```bash
cargo run -p ximecgen-desktop
```

> macOS 下 `.cargo/config.toml` 已配置 runner：`cargo run` 会自动把桌面二进制封装进
> `<target>/debug/Xime Config Generator.app` 再启动，Dock / ⌘Tab 显示
> `packaging/icons/ximecgen.icns` 图标（直接执行裸二进制不会带应用图标）。

### CLI（`xcg`）

> 使用手册：**[`docs/xcg.md`](docs/xcg.md)**（安装/上手/命令参考/事件脚本/配方/排错）；实现规格见 [`docs/cli-spec.md`](docs/cli-spec.md)。

```bash
cargo run -p ximecgen-cli -- --help

# 模板 → 修改 → 校验 → 渲染预览 → 导出 → 推送到手机
xcg template list --json --query piano
xcg yaml set <project> --key keyboard.qwerty.style.width --value 1.05
xcg preview render <project> --output preview.png --device phone-portrait --dark light
xcg export <project> --format xly --output out.xly --prune
xcg device scan --json
xcg device push <project> --address http://192.168.1.23:5000

# 自描述（命令树 / parity / 环境 / 快捷键）
xcg tools commands --json
```

### Web fallback

```bash
cd web
pnpm install
pnpm run wasm   # wasm-pack build（需要 wasm-pack）
pnpm run dev    # 或 pnpm run build
```

### 测试与检查

```bash
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check -p xime-config-core --target wasm32-unknown-unknown

cd web && pnpm test && pnpm run build
```

## 📦 打包与发布

- 打包脚本位于 `packaging/`（macOS `.dmg`、Linux `.tar.gz` / `.deb` / `.rpm` / `.AppImage`、Windows 便携 zip + Inno 安装器），细节见 [`docs/packaging.md`](docs/packaging.md)。
- 推送 `v*` 标签或手动触发 `.github/workflows/release.yml` 自动构建三端产物与 `SHA256SUMS`。
- 当前无开发者证书：macOS 为 ad-hoc 签名，Windows 未签名，首次运行的 Gatekeeper / SmartScreen 说明见打包文档。
- 图标由 `packaging/icons/generate-icons.sh` 从 `ximecgen.svg` 生成 icns / ico / hicolor PNG（改 SVG 后本地重跑）。

## 📚 文档

| 文档 | 内容 |
| --- | --- |
| [`docs/refactor-plan.md`](docs/refactor-plan.md) | 重构总体设计与路线 |
| [`docs/TODO.md`](docs/TODO.md) | 分阶段任务与进度 |
| [`docs/config-spec.md`](docs/config-spec.md) | Xime 配置字段、默认值与合并规则 |
| [`docs/parity-matrix.md`](docs/parity-matrix.md) | 配置语义对齐矩阵 |
| [`docs/preview-pipeline.md`](docs/preview-pipeline.md) | 实时预览增量管线 |
| [`docs/cli-spec.md`](docs/cli-spec.md) | `xcg` 命令树、JSON 信封与退出码 |
| [`docs/xcg-gui-parity-plan.md`](docs/xcg-gui-parity-plan.md) | `xcg` 共享核心与领域能力对齐开发计划 |
| [`docs/packaging.md`](docs/packaging.md) | 三端打包、签名与发布 |

## 📄 许可

[GPL-3.0-or-later](LICENSE)。第三方字体与模板语料许可见 [`LICENSES/THIRD-PARTY.md`](LICENSES/THIRD-PARTY.md)。
