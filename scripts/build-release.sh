#!/usr/bin/env bash
# Builds the size-optimized dc binary and compresses it with UPX (not on macOS). Run through `mise run build:release`.
# Set CARGO_BUILD_TARGET to cross-compile or to pick a target such as x86_64-unknown-linux-musl; cargo reads it itself.
set -euo pipefail
cd "$(dirname "$0")/../cli"

cargo build --release

dir=target/release
[ -n "${CARGO_BUILD_TARGET:-}" ] && dir="target/${CARGO_BUILD_TARGET}/release"
bin="$dir/dc"
[ -f "$bin.exe" ] && bin="$bin.exe"

case "$(uname -s)" in
  Darwin) echo "upx: skipped on macOS (no UPX build, and it breaks code signing)" ;;
  *)
    # `upx -t` fails on a binary that is not packed yet, so a rebuild that cargo skips is not packed twice.
    upx -t "$bin" >/dev/null 2>&1 || upx --best --lzma -q "$bin"
    ;;
esac
