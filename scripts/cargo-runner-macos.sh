#!/usr/bin/env bash
# macOS 上的 cargo runner（.cargo/config.toml 配置）：
# - ximecgen-desktop：先封装成 <target>/<profile>/Xime Config Generator.app 再执行，
#   让 `cargo run` 的 Dock / ⌘Tab 图标使用 packaging/icons/ximecgen.icns；
# - 其他二进制（xcg、测试等）：原样直接执行。
set -euo pipefail

BIN="$1"
shift

case "$(basename "$BIN")" in
  ximecgen-desktop) ;;
  *) exec "$BIN" "$@" ;;
esac

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
OUT_DIR="$(cd "$(dirname "$BIN")" && pwd)"
APP="$OUT_DIR/Xime Config Generator.app"
CONTENTS="$APP/Contents"
EXE="$CONTENTS/MacOS/ximecgen-desktop"

mkdir -p "$CONTENTS/MacOS" "$CONTENTS/Resources"
cp "$ROOT/packaging/icons/ximecgen.icns" "$CONTENTS/Resources/ximecgen.icns"

cat > "$CONTENTS/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Xime Config Generator</string>
  <key>CFBundleDisplayName</key><string>Xime Config Generator</string>
  <key>CFBundleIdentifier</key><string>com.ximeiorg.ximecgen.dev</string>
  <key>CFBundleExecutable</key><string>ximecgen-desktop</string>
  <key>CFBundleVersion</key><string>0.1.0-dev</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>ximecgen</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# 同步最新二进制（APFS 上优先 clonefile，秒级完成）
if [ ! -f "$EXE" ] || ! cmp -s "$BIN" "$EXE"; then
  rm -f "$EXE"
  cp -c "$BIN" "$EXE" 2>/dev/null || cp "$BIN" "$EXE"
fi

exec "$EXE" "$@"
