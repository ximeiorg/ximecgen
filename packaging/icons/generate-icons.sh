#!/usr/bin/env bash
# 图标生成：ximecgen.svg → icns（macOS）+ ico（Windows）+ hicolor png（Linux/AppImage）。
#
# 依赖：ImageMagick 7（convert，SVG 走 librsvg delegate）+ macOS iconutil（仅 icns）。
# 产物提交进仓库（CI 不再重生成）；改 SVG 后本地重跑即可。
set -euo pipefail
cd "$(dirname "$0")"

SVG=ximecgen.svg
[ -f "$SVG" ] || { echo "缺 $SVG" >&2; exit 1; }

raster() { # raster <size> <out>
  convert -background none "$SVG" -resize "$1x$1" -depth 8 "$2"
}

# --- iconset → icns ---
ICONSET=$(mktemp -d)/ximecgen.iconset
mkdir -p "$ICONSET"
raster 16   "$ICONSET/icon_16x16.png"
raster 32   "$ICONSET/icon_16x16@2x.png"
raster 32   "$ICONSET/icon_32x32.png"
raster 64   "$ICONSET/icon_32x32@2x.png"
raster 128  "$ICONSET/icon_128x128.png"
raster 256  "$ICONSET/icon_128x128@2x.png"
raster 256  "$ICONSET/icon_256x256.png"
raster 512  "$ICONSET/icon_256x256@2x.png"
raster 512  "$ICONSET/icon_512x512.png"
raster 1024 "$ICONSET/icon_512x512@2x.png"
if command -v iconutil >/dev/null 2>&1; then
  iconutil -c icns "$ICONSET" -o ximecgen.icns
else
  echo "（无 iconutil：跳过 icns，需在 macOS 上重跑）" >&2
fi

# --- Windows .ico ---
TMP=$(mktemp -d)
for s in 16 24 32 48 64 128 256; do
  raster "$s" "$TMP/icon-$s.png"
done
convert "$TMP"/icon-*.png ximecgen.ico

# --- Linux hicolor / AppImage ---
mkdir -p hicolor
for s in 16 32 48 64 128 256 512; do
  raster "$s" "hicolor/ximecgen-$s.png"
done
rm -rf "$TMP"
echo "生成完毕：ximecgen.icns / ximecgen.ico / hicolor/"