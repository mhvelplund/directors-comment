#!/usr/bin/env bash
# Copies the release binary to dist/ under its release asset name and writes its sha256 and size next to it.
# Run through `mise run dist` after `mise run build:release`. TARGET is the Rust target triple (default: the host's).
set -euo pipefail
cd "$(dirname "$0")/.."

target="${TARGET:-${CARGO_BUILD_TARGET:-$(rustc -vV | sed -n 's/^host: //p')}}"
src="cli/target/${CARGO_BUILD_TARGET:+$CARGO_BUILD_TARGET/}release/dc"
ext=""
[ -f "$src.exe" ] && { src="$src.exe"; ext=".exe"; }
[ -f "$src" ] || { echo "dist: $src not found; run mise run build:release first" >&2; exit 1; }

mkdir -p dist
asset="dc-${target}${ext}"
cp "$src" "dist/$asset"
(cd dist && if command -v sha256sum >/dev/null; then sha256sum "$asset"; else shasum -a 256 "$asset"; fi > "$asset.sha256")
size=$(wc -c < "dist/$asset" | tr -d ' ')
printf '%s\t%s\n' "$asset" "$size" > "dist/$asset.size"
echo "dist/$asset: $size bytes"
