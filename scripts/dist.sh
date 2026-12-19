#!/usr/bin/env bash
# Copies the release binaries (dc and every delegate under cli/delegates) to dist/ under their release asset names and
# writes the sha256 and size of each next to it: dc-<target>[.exe] and dc-<language>-<target>[.exe].
# Run through `mise run dist` after `mise run build:release`. TARGET is the Rust target triple (default: the host's).
set -euo pipefail
cd "$(dirname "$0")/.."

target="${TARGET:-${CARGO_BUILD_TARGET:-$(rustc -vV | sed -n 's/^host: //p')}}"
rel="cli/target/${CARGO_BUILD_TARGET:+$CARGO_BUILD_TARGET/}release"

names="dc"
for d in cli/delegates/*/; do names="$names $(basename "$d")"; done

mkdir -p dist
for name in $names; do
  src="$rel/$name"
  ext=""
  [ -f "$src.exe" ] && { src="$src.exe"; ext=".exe"; }
  [ -f "$src" ] || { echo "dist: $src not found; run mise run build:release first" >&2; exit 1; }

  # dc-go is the binary of the go delegate; its asset is dc-go-<target>, and dc itself is dc-<target>.
  asset="${name}-${target}${ext}"
  cp "$src" "dist/$asset"
  (cd dist && if command -v sha256sum >/dev/null; then sha256sum "$asset"; else shasum -a 256 "$asset"; fi > "$asset.sha256")
  size=$(wc -c < "dist/$asset" | tr -d ' ')
  printf '%s\t%s\n' "$asset" "$size" > "dist/$asset.size"
  echo "dist/$asset: $size bytes"
done
