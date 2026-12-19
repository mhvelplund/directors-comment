#!/usr/bin/env bash
# Runs the release binaries of dist/ end to end: `dc show` on a small fixture for each delegate, with the delegate
# found through DC_DELEGATE_DIR under its plain name dc-<name>[.exe], as an installed one would be.
#   bash scripts/smoke-delegates.sh <dist-dir>      (after `mise run dist`; wired into the release workflow)
# TARGET is the Rust target triple of the assets (default: the host's).
set -euo pipefail
cd "$(dirname "$0")/.."

dist="${1:?usage: smoke-delegates.sh <dist-dir>}"
[ -d "$dist" ] || { echo "smoke: $dist is not a directory" >&2; exit 1; }
dist="$(cd "$dist" && pwd)"
target="${TARGET:-${CARGO_BUILD_TARGET:-$(rustc -vV | sed -n 's/^host: //p')}}"

ext=""
case "$target" in *windows*) ext=".exe" ;; esac
dc="$dist/dc-${target}${ext}"
[ -f "$dc" ] || { echo "smoke: $dc not found" >&2; exit 1; }

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# name:fixture extension; the delegate list is fixed here so a missing asset is a failure, not a skipped check.
status=0
for pair in go:go rust:rs typescript:ts javascript:js python:py c:c cpp:cpp shell:sh markdown:md; do
  name="${pair%%:*}"
  fixture="cli/tests/fixtures/smoke/smoke.${pair##*:}"
  asset="$dist/dc-${name}-${target}${ext}"
  if [ ! -f "$asset" ]; then
    echo "FAIL $name: $asset not found"
    status=1
    continue
  fi
  cp "$asset" "$tmp/dc-${name}${ext}"
  chmod +x "$tmp/dc-${name}${ext}"
  # Only this delegate is in the directory, so the answer can only come from it (PATH is searched last).
  if out="$(DC_DELEGATE_DIR="$tmp" "$dc" show "$fixture:2" 2>&1)" && printf '%s' "$out" | grep -q 'Smoke comment for'; then
    echo "ok   $name: $fixture:2"
  else
    echo "FAIL $name: no comment returned for $fixture:2"
    printf '%s\n' "$out" >&2
    status=1
  fi
  rm -f "$tmp/dc-${name}${ext}"
done
exit "$status"
