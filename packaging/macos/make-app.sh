#!/usr/bin/env bash
# macOS 打包：.app + .dmg（ad-hoc 签名，无开发者证书/公证）。
#
# 用法：make-app.sh <bin-dir> <out-dir>
#   bin-dir  含 ximecgen-desktop + xcg（cargo build --release 产物目录）
#   out-dir  产物输出（ximecgen-<ver>-<arch>.app.tar.gz? 不——直接 .dmg + .app 目录树保留）
#
# 无证书说明：
#   - codesign `--sign -`（ad-hoc）——同机运行无碍；分发到别的 Mac 会遇 Gatekeeper
#      quarantine，用户执行：xattr -dr com.apple.quarantine "Xime Config Generator.app"
#   - 有 Developer ID 后：把 SIGN_IDENTITY 环境变量设为 "Developer ID Application: ..."
#     即切真签名（公证另接 notarytool，见 docs/packaging.md）。
set -euo pipefail

BIN_DIR=${1:?用法: make-app.sh <bin-dir> <out-dir>}
OUT=${2:?用法: make-app.sh <bin-dir> <out-dir>}
# 相对路径先按调用方 cwd 解析（再 cd 脚本目录）
mkdir -p "$OUT"
BIN_DIR=$(cd "$BIN_DIR" && pwd)
OUT=$(cd "$OUT" && pwd)
cd "$(dirname "$0")"
ROOT=../..

VER=$(bash "$ROOT/packaging/version.sh")
SIGN_IDENTITY=${SIGN_IDENTITY:--}

for f in ximecgen-desktop xcg; do
  [ -f "$BIN_DIR/$f" ] || { echo "缺 $BIN_DIR/$f" >&2; exit 1; }
done
# 架构（dmg 命名用）
ARCH=$(lipo -archs "$BIN_DIR/ximecgen-desktop" | awk '{print $1}')

APP_NAME="Xime Config Generator"
APP="$APP_NAME.app"
STAGE="$OUT/stage-macos"
rm -rf "$STAGE"
APPDIR="$STAGE/$APP"
mkdir -p "$APPDIR/Contents/MacOS" "$APPDIR/Contents/Resources/fonts"

# --- 二进制 ---
install -m 755 "$BIN_DIR/ximecgen-desktop" "$APPDIR/Contents/MacOS/"
install -m 755 "$BIN_DIR/xcg" "$APPDIR/Contents/MacOS/"

# --- 图标 ---
cp "$ROOT/packaging/icons/ximecgen.icns" "$APPDIR/Contents/Resources/ximecgen.icns"

# --- 字体 + 许可 ---
cp "$ROOT"/assets/fonts/*.ttf "$APPDIR/Contents/Resources/fonts/" 2>/dev/null || true
cp "$ROOT/assets/fonts/OFL-NotoSansSC.txt" "$APPDIR/Contents/Resources/fonts/" 2>/dev/null || true
cp "$ROOT/LICENSE" "$APPDIR/Contents/Resources/LICENSE-GPL-3.0.txt"
[ -d "$ROOT/LICENSES" ] && cp -R "$ROOT/LICENSES" "$APPDIR/Contents/Resources/LICENSES"

# --- Info.plist ---
cat > "$APPDIR/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$APP_NAME</string>
  <key>CFBundleDisplayName</key><string>$APP_NAME</string>
  <key>CFBundleIdentifier</key><string>com.ximeiorg.ximecgen</string>
  <key>CFBundleExecutable</key><string>ximecgen-desktop</string>
  <key>CFBundleVersion</key><string>$VER</string>
  <key>CFBundleShortVersionString</key><string>$VER</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>ximecgen</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHumanReadableCopyright</key><string>GPL-3.0-or-later</string>
</dict>
</plist>
PLIST

# --- ad-hoc 签名（先二进制后 bundle；有证书时 SIGN_IDENTITY 切真签） ---
echo "codesign: $SIGN_IDENTITY"
codesign --force --sign "$SIGN_IDENTITY" "$APPDIR/Contents/MacOS/ximecgen-desktop"
codesign --force --sign "$SIGN_IDENTITY" "$APPDIR/Contents/MacOS/xcg"
codesign --force --sign "$SIGN_IDENTITY" "$APPDIR"

# --- .dmg（Applications 拖放布局） ---
ln -s /Applications "$STAGE/Applications"
DMG="$OUT/ximecgen-$VER-$ARCH.dmg"
rm -f "$DMG"
hdiutil create -volname "$APP_NAME" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
hdiutil verify "$DMG" >/dev/null

echo "完成：$DMG"
echo "      $APPDIR（.app 目录树保留在 stage 供检查/重签）"