#!/usr/bin/env sh
# Installs dc, or only the named language delegates, from a GitHub release (Linux x86-64, macOS Apple Silicon).
#   curl -fsSL https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.sh | sh
#   ... | sh -s -- v0.2.0                  # a specific version
#   ... | sh -s -- v0.3.0 rust go         # only the rust and go delegates (not dc), as dc-rust and dc-go
#   ... | sh -s -- --dry-run v0.3.0 rust  # print the assets and URLs without downloading
# Delegates: go rust typescript javascript python c cpp shell markdown. dc finds them in DC_DELEGATE_DIR or on PATH.
# DC_INSTALL_DIR chooses the directory (default ~/.local/bin). Fetching with curl does not set the macOS quarantine flag.
set -eu

repo="mhvelplund/directors-comment"
known="go rust typescript javascript python c cpp shell markdown"
dir="${DC_INSTALL_DIR:-$HOME/.local/bin}"

dry=0
if [ "${1:-}" = "--dry-run" ]; then dry=1; shift; fi
version="${1:-latest}"
[ $# -gt 0 ] && shift
# What is left are delegate names; none means dc itself.
for name in "$@"; do
  case " $known " in
    *" $name "*) ;;
    *) echo "install.sh: unknown delegate '$name' (known: $known)" >&2; exit 1 ;;
  esac
done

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

# One "<asset>:<installed name>" pair per binary to install.
if [ $# -eq 0 ]; then items="dc-$target:dc"
else
  items=""
  for name in "$@"; do items="$items dc-$name-$target:dc-$name"; done
fi

if [ "$dry" -eq 1 ]; then
  for item in $items; do echo "${item%%:*} $base/${item%%:*} -> $dir/${item##*:}"; done
  echo "SHA256SUMS $base/SHA256SUMS"
  exit 0
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -fsSL -o "$tmp/SHA256SUMS" "$base/SHA256SUMS"
mkdir -p "$dir"

for item in $items; do
  asset="${item%%:*}"
  installed="${item##*:}"
  curl -fsSL -o "$tmp/$asset" "$base/$asset"
  expected="$(grep " \*\{0,1\}$asset\$" "$tmp/SHA256SUMS" | cut -d' ' -f1)"
  if command -v sha256sum >/dev/null 2>&1; then actual="$(sha256sum "$tmp/$asset" | cut -d' ' -f1)"
  else actual="$(shasum -a 256 "$tmp/$asset" | cut -d' ' -f1)"; fi
  if [ -z "$expected" ] || [ "$expected" != "$actual" ]; then
    echo "install.sh: checksum mismatch for $asset" >&2
    exit 1
  fi
  install -m 755 "$tmp/$asset" "$dir/$installed"
  if [ "$installed" = "dc" ]; then echo "Installed $("$dir/dc" --version) to $dir/dc"
  else echo "Installed $installed to $dir/$installed"; fi
done
case ":$PATH:" in *":$dir:"*) ;; *) echo "Add $dir to your PATH." ;; esac
