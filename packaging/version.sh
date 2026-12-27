#!/usr/bin/env bash
# 版本号单一来源：workspace Cargo.toml [workspace.package] version。
# 用法：VER=$(bash packaging/version.sh)
set -euo pipefail
awk '
  /^\[workspace.package\]/ { inf = 1; next }
  /^\[/ { inf = 0 }
  inf && /^version[[:space:]]*=/ {
    sub(/^version[[:space:]]*=[[:space:]]*"/, "")
    sub(/".*$/, "")
    print
    exit
  }
' "$(dirname "$0")/../Cargo.toml"