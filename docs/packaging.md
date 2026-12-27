# 打包与发布（packaging）

> 对应 TODO §4.4（该节 2026-12-27 审计随完成归档，TODO 只留未完成项）。脚本在 `packaging/`，CI 在 `.github/workflows/release.yml`。
> 现状：**无开发者证书**（macOS 无 Developer ID/公证、Windows 无代码签名）——
> 全文以 ad-hoc/未签名口径为准，证书到位后的切换点单独标注。

## 1. 应用标识

| 项 | 值 | 来源 |
| --- | --- | --- |
| 产品名 | Xime Config Generator | Info.plist / desktop / iss |
| 桌面二进制 | `ximecgen-desktop` | `apps/desktop` `[[bin]]` |
| CLI 二进制 | `xcg`（随包附带） | `apps/cli` |
| Bundle / 反向域名 | `com.ximeiorg.ximecgen` | Info.plist / appdata |
| 版本 | workspace `Cargo.toml [workspace.package] version` | `packaging/version.sh` 单一来源 |
| 许可 | GPL-3.0-or-later（根 `LICENSE`）+ `LICENSES/THIRD-PARTY.md` | 随包 `LICENSES/` |
| 图标 | 黑色圆角底 + 像素 XG（`packaging/icons/ximecgen.svg`） | 生成产物已提交（icns/ico/hicolor） |

## 2. 产物矩阵

| 平台 | 产物 | 工具 |
| --- | --- | --- |
| macOS arm64/x86_64 | `.dmg`（内含 `.app`，Applications 拖放布局） | `make-app.sh`（hdiutil + iconutil 产物） |
| Linux x86_64/aarch64 | `.tar.gz` / `.deb` / `.rpm` / `.AppImage` | `make-linux.sh`（dpkg-deb / fpm / linuxdeploy） |
| Windows x86_64 | zip（便携）+ Inno Setup 安装器 | `ximecgen.iss`（iscc） |

所有包都含 `xcg` CLI 与随包字体（NotoSansSC + ChaiPUA，见 §5）。

## 3. 本地构建

```bash
cargo build --release -p ximecgen-desktop -p ximecgen-cli
D=target/release

# macOS（任意 mac；x86_64 包可在 arm mac 上 --target 交叉后同脚本打包）
bash packaging/macos/make-app.sh "$D" dist
#   → dist/ximecgen-<ver>-<arch>.dmg + dist/stage-macos/（.app 树，供检查/重签）

# Linux（原生或容器；需 dpkg-deb，可选 fpm/linuxdeploy）
bash packaging/linux/make-linux.sh "$D" dist
#   → tar.gz + deb + rpm + AppImage（fpm/linuxdeploy 缺失则跳过对应项并提示）
```

## 4. 无证书说明

### macOS（ad-hoc）

- `make-app.sh` 以 `codesign --sign -`（ad-hoc）签二进制与 bundle。同机构建同机运行无碍。
- 分发后首次打开会被 Gatekeeper quarantine 拦截，用户执行：
  ```bash
  xattr -dr com.apple.quarantine "/Applications/Xime Config Generator.app"
  ```
- **证书到位后**：`SIGN_IDENTITY="Developer ID Application: …" bash packaging/macos/make-app.sh …`
  即切真签；公证另接 `xcrun notarytool submit` + `staple`（脚本已留 `SIGN_IDENTITY` 钩子）。

### Windows（未签名）

- Inno 安装器不签名；SmartScreen 提示「未知发布者 / 仍要运行」属预期，点「更多信息 → 运行」。
- **证书到位后**：iss 编译前/后 `signtool sign /fd sha256 /tr http://timestamp… /td sha256`
  分别签 `ximecgen-desktop.exe`、`xcg.exe` 与 `ximecgen-<ver>-setup.exe`（iss 头部注释已留流程）。

## 5. 字体与许可

- 随包字体 `assets/fonts/`：`ChaiPUA-0.2.7-snow.ttf`（GPL-3.0，tansongchen/input）+
  `NotoSansSC.ttf`（OFL-1.1）；许可全文进包（macOS `Resources/fonts/`、Linux
  `share/ximecgen/fonts/`、Windows `{app}/fonts`）。
- 第三方清单：`LICENSES/THIRD-PARTY.md`（字体来源 + 模板语料/基座快照 commit 与 GPL-3.0）。
- **运行时字体解析**（`apps/desktop/src/app.rs preview_fonts`）：工程 `fonts/` 优先 →
  exe 相对安装布局（`../fonts`、`../share/ximecgen/fonts`、`../Resources/fonts`）→ dev 仓库根。

## 6. CI（release.yml）

- 触发：tag `v*`（自动建 GitHub Release + SHA256SUMS）/ `workflow_dispatch`（仅产物）。
- 矩阵：macos-latest（aarch64 原生 + x86_64 同机交叉）/ ubuntu-latest + ubuntu-24.04-arm /
  windows-latest（choco innosetup）。
- 冒烟（内嵌）：macOS 挂载 dmg + `codesign --verify --deep --strict`；Linux deb 安装 +
  `xcg --version` + 字体存在 + `xvfb-run` 启动 12s 存活；Windows iss 编译即打包验证。

## 7. 干净环境冒烟清单（发版前手动）

- [ ] macOS：全新用户/未 quarantine 路径安装 → Gatekeeper 提示 → xattr 后启动 → 模板库/预览/导出
- [ ] Linux deb：`apt install ./ximecgen_*.deb`（拉依赖）→ 菜单启动 → 字体渲染 CJK → `xcg --version`
- [ ] AppImage：`./ximecgen-*.AppImage`（或 `--appimage-extract` 无 fuse 环境）→ 启动
- [ ] Windows：安装器 per-user → 开始菜单/桌面图标 → 启动 → SmartScreen 放行
- [ ] 升级：新版本覆盖安装 → 工程/导出仍可读；卸载：残留仅用户工程目录