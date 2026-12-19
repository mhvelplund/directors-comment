#!/usr/bin/env sh
# Installs the dc binary from a GitHub release (Linux x86-64, macOS Apple Silicon).
#   curl -fsSL https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.sh | sh
#   ... | sh -s -- v0.2.0        # a specific version
# DC_INSTALL_DIR chooses the directory (default ~/.local/bin). Fetching with curl does not set the macOS quarantine flag.
set -eu

repo="mhvelplund/directors-comment"
version="${1:-latest}"
dir="${DC_INSTALL_DIR:-$HOME/.local/bin}"

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) target="x86_64-unknown-linux-musl" ;;
  Darwin-arm64) target="aarch64-apple-darwin" ;;
  *) echo "install.sh: no dc build for $(uname -s) $(uname -m)" >&2; exit 1 ;;
esac

if [ "$version" = "latest" ]; then
  base="https://github.com/$repo/releases/latest/download"
else
  base="https://github.com/$repo/releases/download/$version"
fi
asset="dc-$target"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -fsSL -o "$tmp/$asset" "$base/$asset"
curl -fsSL -o "$tmp/SHA256SUMS" "$base/SHA256SUMS"

expected="$(grep " \*\{0,1\}$asset\$" "$tmp/SHA256SUMS" | cut -d' ' -f1)"
if command -v sha256sum >/dev/null 2>&1; then actual="$(sha256sum "$tmp/$asset" | cut -d' ' -f1)"
else actual="$(shasum -a 256 "$tmp/$asset" | cut -d' ' -f1)"; fi
if [ -z "$expected" ] || [ "$expected" != "$actual" ]; then
  echo "install.sh: checksum mismatch for $asset" >&2
  exit 1
fi

mkdir -p "$dir"
install -m 755 "$tmp/$asset" "$dir/dc"
echo "Installed $("$dir/dc" --version) to $dir/dc"
case ":$PATH:" in *":$dir:"*) ;; *) echo "Add $dir to your PATH." ;; esac
