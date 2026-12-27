#!/usr/bin/env bash
# Linux 统一打包：tar.gz + .deb + .rpm + AppImage（一个入口，CI 与本地共用）。
#
# 用法：make-linux.sh <bin-dir> <out-dir>
#   bin-dir  含 ximecgen-desktop + xcg（cargo build --release 产物目录）
#
# 安装布局（deb/rpm/AppImage 同构）：
#   usr/bin/{ximecgen-desktop,xcg}
#   usr/share/ximecgen/fonts/*          随包字体（exe 相对 ../share/ximecgen/fonts）
#   usr/share/icons/hicolor/<size>/apps/ximecgen.png（freedesktop 规范）+ scalable/*.svg
#   usr/share/applications/ximecgen.desktop
#   usr/share/metainfo/com.ximeiorg.ximecgen.appdata.xml
#   usr/share/doc/ximecgen/{LICENSE*,THIRD-PARTY.md}
#
# 依赖工具：dpkg-deb（deb）、fpm（rpm，缺则跳过并提示）、linuxdeploy（AppImage，
# 缺则只产 AppDir 并提示）。tar.gz 无额外依赖。
set -euo pipefail

BIN_DIR=${1:?用法: make-linux.sh <bin-dir> <out-dir>}
OUT=${2:?用法: make-linux.sh <bin-dir> <out-dir>}
# 相对路径先按调用方 cwd 解析（再 cd 脚本目录）
mkdir -p "$OUT"
BIN_DIR=$(cd "$BIN_DIR" && pwd)
OUT=$(cd "$OUT" && pwd)
cd "$(dirname "$0")"
ROOT=../..

VER=$(bash "$ROOT/packaging/version.sh")
ARCH=$(uname -m)                       # x86_64 / aarch64
DEB_ARCH=$ARCH
[ "$ARCH" = x86_64 ] && DEB_ARCH=amd64
[ "$ARCH" = aarch64 ] && DEB_ARCH=arm64
APP="XimeConfigGenerator"

for f in ximecgen-desktop xcg; do
  [ -f "$BIN_DIR/$f" ] || { echo "缺 $BIN_DIR/$f" >&2; exit 1; }
done

# ---------- usr 树（deb/rpm/AppImage 共用） ----------
STAGE="$OUT/stage-linux/$APP"
rm -rf "$STAGE"
mkdir -p "$STAGE/usr/bin" \
         "$STAGE/usr/share/ximecgen/fonts" \
         "$STAGE/usr/share/applications" \
         "$STAGE/usr/share/metainfo" \
         "$STAGE/usr/share/doc/ximecgen"

install -m 755 "$BIN_DIR/ximecgen-desktop" "$STAGE/usr/bin/"
install -m 755 "$BIN_DIR/xcg" "$STAGE/usr/bin/"
cp "$ROOT"/assets/fonts/*.ttf "$STAGE/usr/share/ximecgen/fonts/"
cp "$ROOT"/assets/fonts/*.txt "$STAGE/usr/share/ximecgen/fonts/" 2>/dev/null || true
# hicolor 图标：freedesktop 规范目录（<size>x<size>/apps + scalable）
for s in 16 32 48 64 128 256 512; do
  mkdir -p "$STAGE/usr/share/icons/hicolor/${s}x${s}/apps"
  cp "$ROOT/packaging/icons/hicolor/ximecgen-$s.png" \
     "$STAGE/usr/share/icons/hicolor/${s}x${s}/apps/ximecgen.png"
done
mkdir -p "$STAGE/usr/share/icons/hicolor/scalable/apps"
cp "$ROOT/packaging/icons/ximecgen.svg" \
   "$STAGE/usr/share/icons/hicolor/scalable/apps/ximecgen.svg"
cp "$ROOT/packaging/linux/ximecgen.desktop" "$STAGE/usr/share/applications/"
sed -e "s/__VERSION__/$VER/" -e "s/__DATE__/$(date -u +%F)/" \
    "$ROOT/packaging/linux/ximecgen.appdata.xml" \
    > "$STAGE/usr/share/metainfo/com.ximeiorg.ximecgen.appdata.xml"
cp "$ROOT/LICENSE" "$STAGE/usr/share/doc/ximecgen/LICENSE-GPL-3.0.txt"
[ -d "$ROOT/LICENSES" ] && cp -R "$ROOT/LICENSES" "$STAGE/usr/share/doc/ximecgen/LICENSES"

# ---------- tar.gz ----------
TAR="$OUT/ximecgen-$VER-linux-$ARCH.tar.gz"
tar -C "$STAGE" -czf "$TAR" usr
echo "tar: $TAR"

# ---------- .deb（dpkg-deb；缺则跳过，mac 上可部分验证） ----------
if ! command -v dpkg-deb >/dev/null 2>&1; then
  echo "deb: 跳过（无 dpkg-deb）" >&2
  exit 0
fi
DEB="$OUT/ximecgen-${VER}_$DEB_ARCH.deb"
cp -R "$STAGE" "$OUT/stage-linux/deb-root"
DEBIAN="$OUT/stage-linux/deb-root/DEBIAN"
mkdir -p "$DEBIAN"
INSTALLED=$(du -sk "$OUT/stage-linux/deb-root/usr" | awk '{print $1}')
cat > "$DEBIAN/control" <<CTL
Package: ximecgen
Version: $VER
Architecture: $DEB_ARCH
Maintainer: Xime Org <kingzcheung@users.noreply.github.com>
Installed-Size: $INSTALLED
Depends: libc6, libfontconfig1, libx11-6, libxcb1, libxkbcommon0, libxkbcommon-x11-0
Section: utils
Priority: optional
Homepage: https://github.com/ximeiorg/ximecgen
Description: Xime input-method config editor with live keyboard preview
 Form-based inspector, raw YAML editor with diagnostics, version
 compatibility reporting and an interactive keyboard preview driven by a
 shared software renderer. Ships ximecgen-desktop + xcg CLI + bundled
 fonts (NotoSansSC OFL-1.1, ChaiPUA GPL-3.0) + 27 GPL-3.0 templates.
CTL
dpkg-deb --build --root-owner-group "$OUT/stage-linux/deb-root" "$DEB"
echo "deb: $DEB"

# ---------- .rpm（fpm；缺则跳过） ----------
if command -v fpm >/dev/null 2>&1; then
  RPM="$OUT/ximecgen-$VER.$RPM_ARCH.rpm"
  ( cd "$STAGE" && fpm -s dir -t rpm -n ximecgen -v "$VER" \
      --architecture "$ARCH" \
      --depends libc6 --depends libfontconfig1 --depends libx11-6 \
      --depends libxcb1 --depends libxkbcommon0 --depends libxkbcommon-x11-0 \
      --url https://github.com/ximeiorg/ximecgen \
      --description "Xime input-method config editor with live keyboard preview" \
      usr )
  echo "rpm: $RPM"
else
  echo "rpm: 跳过（无 fpm）" >&2
fi

# ---------- AppImage（linuxdeploy；缺则留 AppDir） ----------
APPI="${LINUXDEPLOY:-}"
if [ -z "$APPI" ]; then
  for cand in linuxdeploy-x86_64.AppImage linuxdeploy-aarch64.AppImage; do
    [ -x "./$cand" ] || [ -f "./$cand" ] && APPI="./$cand" && break
  done
fi
APPDIR="$OUT/stage-linux/appdir"
rm -rf "$APPDIR"
mkdir -p "$APPDIR"
cp -R "$STAGE/usr" "$APPDIR/"
cp "$ROOT/packaging/linux/ximecgen.desktop" "$APPDIR/"
cp "$ROOT/packaging/icons/hicolor/ximecgen-256.png" "$APPDIR/ximecgen.png"
cp "$ROOT/packaging/icons/ximecgen.svg" "$APPDIR/ximecgen.svg"
cat > "$APPDIR/AppRun" <<'APPRUN'
#!/usr/bin/env bash
SELF=$(readlink -f "${0}")
HERE=$(dirname "${SELF}")
export PATH="${HERE}/usr/bin:${PATH}"
exec "${HERE}/usr/bin/ximecgen-desktop" "$@"
APPRUN
chmod 755 "$APPDIR/AppRun"
if [ -n "$APPI" ]; then
  chmod +x "$APPI"
  AI="$OUT/ximecgen-$VER-$ARCH.AppImage"
  rm -f "$OUT"/*.AppImage
  "$APPI" --appdir "$APPDIR" --output appimage --custom-apprun "$APPDIR/AppRun" 2>&1 | tail -2
  # linuxdeploy/appimagetool 输出名不定 → 取最新 .AppImage 统一改名
  found=$(ls -t "$OUT"/*.AppImage 2>/dev/null | head -1 || true)
  if [ -n "$found" ] && [ "$found" != "$AI" ]; then
    mv "$found" "$AI"
  fi
  echo "AppImage: $AI"
else
  echo "AppImage: 跳过（无 linuxdeploy，AppDir 保留在 $APPDIR）" >&2
fi

echo "完成：ximecgen $VER ($ARCH)"