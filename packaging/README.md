# packaging/ — 打包与发布（TODO §4.4）

三端安装包 + CLI 随包。详见 `docs/packaging.md`（应用标识、无证书说明、冒烟清单）。

## 目录

```
packaging/
  version.sh              版本号单一来源（workspace Cargo.toml）
  icons/
    ximecgen.svg          源（键帽 + X + 雪花）
    ximecgen.icns         macOS（iconutil 生成，已提交）
    ximecgen.ico          Windows（16–256，已提交）
    hicolor/*.png         Linux/AppImage 16–512（已提交）
    generate-icons.sh     重生成（IM7 + iconutil）
  macos/make-app.sh       <bin-dir> <out-dir> → .app + .dmg（ad-hoc 签名）
  linux/make-linux.sh     <bin-dir> <out-dir> → tar.gz + deb + rpm + AppImage
  linux/ximecgen.desktop / ximecgen.appdata.xml
  windows/ximecgen.iss    Inno Setup（iscc /DMyAppVersion=<ver>）
```

## 本地构建（macOS 示例）

```bash
cargo build --release -p ximecgen-desktop -p ximecgen-cli
D=target/release
bash packaging/macos/make-app.sh "$D" dist        # → dist/ximecgen-<ver>-<arch>.dmg
bash packaging/linux/make-linux.sh "$D" dist      # Linux 上跑（或容器）
```

## CI

`.github/workflows/release.yml`：tag `v*` / dispatch → macos（arm64+x86_64）/
linux（x86_64+aarch64）/ windows 矩阵 → 各自打包 → release job 汇总 + SHA256SUMS。