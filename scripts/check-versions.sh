#!/usr/bin/env bash
# Fails unless .cz.toml, cli/Cargo.toml, cli/Cargo.lock and extension/package.json (version and dcVersion) agree on one version.
# Optional argument: the version the tag expects (without the leading v).
set -euo pipefail
cd "$(dirname "$0")/.."

cz=$(sed -n 's/^version = "\(.*\)"/\1/p' .cz.toml | head -1)
cargo=$(sed -n 's/^version = "\(.*\)"/\1/p' cli/Cargo.toml | head -1)
lock=$(awk '/^name = "dc"$/ {getline; sub(/^version = "/, ""); sub(/"$/, ""); print; exit}' cli/Cargo.lock)
ext=$(sed -n 's/^ *"version": "\(.*\)",*/\1/p' extension/package.json | head -1)
dcv=$(sed -n 's/^ *"dcVersion": "\(.*\)",*/\1/p' extension/package.json | head -1)

status=0
for pair in "cli/Cargo.toml=$cargo" "cli/Cargo.lock=$lock" "extension/package.json=$ext" "extension/package.json dcVersion=$dcv"; do
  [ "${pair#*=}" = "$cz" ] || { echo "version mismatch: .cz.toml has $cz, ${pair%%=*} has ${pair#*=}" >&2; status=1; }
done
[ -z "${1:-}" ] || [ "$1" = "$cz" ] || { echo "version mismatch: tag says $1, .cz.toml has $cz" >&2; status=1; }
[ $status -eq 0 ] && echo "versions agree: $cz"
exit $status
