#!/usr/bin/env bash
# Builds the size-optimized dc binary and every language delegate, and compresses them with UPX (not on macOS).
# Run through `mise run build:release`. dc-fake-delegate is a test-only binary and is never built here.
# Set CARGO_BUILD_TARGET to cross-compile or to pick a target such as x86_64-unknown-linux-musl; cargo reads it itself.
set -euo pipefail
cd "$(dirname "$0")/../cli"

cargo build --release --workspace --exclude dc-fake-delegate

dir=target/release
[ -n "${CARGO_BUILD_TARGET:-}" ] && dir="target/${CARGO_BUILD_TARGET}/release"

# dc, then one binary per directory under cli/delegates (each package and binary is named after its directory).
names="dc"
for d in delegates/*/; do names="$names $(basename "$d")"; done

for name in $names; do
  bin="$dir/$name"
  [ -f "$bin.exe" ] && bin="$bin.exe"
  [ -f "$bin" ] || { echo "build-release: $bin not found" >&2; exit 1; }
  case "$(uname -s)" in
    Darwin) echo "upx: skipped on macOS for $name (no UPX build, and it breaks code signing)" ;;
    *)
      # `upx -t` fails on a binary that is not packed yet, so a rebuild that cargo skips is not packed twice.
      upx -t "$bin" >/dev/null 2>&1 || upx --best --lzma -q "$bin"
      ;;
  esac
done
