# Releasing

Releases are automatic. Merging to `main` publishes a release when the merged commits call for one.

## How a release happens

1. A pull request is squash-merged. Its title becomes the commit message, so it must be a
   [Conventional Commit](https://www.conventionalcommits.org) (CI checks this with `cz check`; locally,
   `mise run hooks:install` also checks commit messages).
2. [`release.yml`](../.github/workflows/release.yml) runs `cz bump` ([commitizen](https://commitizen-tools.github.io/commitizen/))
   on `main`. It looks at the commits since the last tag:

   | Commit type | Effect |
   |---|---|
   | `fix` | patch release |
   | `feat` | minor release |
   | `feat!` | major release (minor while the version is below 1.0) |
   | `chore` | no release |

3. If a release is due, commitizen updates the version files and `CHANGELOG.md`, makes a `chore(release): X → Y [skip ci]`
   commit and the tag `vY`, and the workflow pushes both.
4. For each platform the workflow runs the tests, builds the size-optimized `dc` and the nine language delegates
   (`mise run build:release`, UPX-packed except on macOS), collects them in `dist/` (`mise run dist`), smoke tests every
   delegate through the packed `dc` (`scripts/smoke-delegates.sh dist`: `dc show` on a fixture in
   `cli/tests/fixtures/smoke/`, with only that delegate on `DC_DELEGATE_DIR`), and packs a VSIX with `dc` bundled in
   `bin/`. The VSIX does not bundle delegates. A GitHub release for the tag gets, for each target
   (`x86_64-unknown-linux-musl`, `aarch64-apple-darwin`, `x86_64-pc-windows-msvc`):

   | Asset | What |
   |---|---|
   | `dc-<target>[.exe]` | the `dc` CLI |
   | `dc-<language>-<target>[.exe]` | a delegate, for `go`, `rust`, `typescript`, `javascript`, `python`, `c`, `cpp`, `shell` and `markdown` |
   | `directors-comment-<platform>-<version>.vsix` | the extension with `dc` bundled (`linux-x64`, `darwin-arm64`, `win32-x64`) |

   `.exe` is for the Windows target only. One `SHA256SUMS` lists every binary. The notes are the changelog section, a
   paragraph on installing delegates and a size table of every binary, which is also kept as the `sizes` CI artifact.
   Sizes are only reported, not enforced. An installed delegate is named `dc-<language>[.exe]`, without the target.
   `dc` and the delegates share one version, and a missing-delegate finding names the asset of `dc`'s own version and
   target.

Publishing the VSIX to the Marketplace is manual. Automatic publishing to the Marketplace and Open VSX is the next part
of [M5](milestones/m5-everything-else.md#publishing-the-vsix).

## Versioning policy

[Semantic Versioning](https://semver.org). The version stays `0.x` until format v1 has been used in anger; until then a
breaking change bumps the minor version. `dc --version` prints the version and the format version (`dc 0.2.0 (format 1)`);
the format version changes only with the specification. The extension has the same version as the tag, and its
`dcVersion` field names the `dc` it bundles (always the same).

The version is stored in `.cz.toml` and copied into `cli/Cargo.toml` (`workspace.package.version`, which every crate
of the workspace, delegates included, inherits), `cli/Cargo.lock` and `extension/package.json` (`version` and
`dcVersion`). Never edit them by hand; `mise run version:check` verifies they agree.

## Commands

```sh
mise run release:dry-run      # what the next bump would do, changing nothing
mise run build:release        # size-optimized, UPX-packed dc and delegates (CARGO_BUILD_TARGET picks a target)
mise run dist                 # copy them to dist/ under their asset names, each with sha256 and size
bash scripts/smoke-delegates.sh dist  # dc show through each delegate in dist/, as the release workflow does
```

`mise run release:bump` does what CI does, locally. Normally you should not run it.

## One-time setup

The workflow pushes as a GitHub App, so it works with a protected `main`.

- The App needs *Contents: read and write* and must be installed on this repository.
- The ruleset "main requires passing CI" requires the `check` jobs (Linux, macOS, Windows) and `pr-title` to pass on `main`.
  It blocks direct pushes too, so the App (`commitizen-ci`) must be a bypass actor, next to the repository admin role,
  or the version-bump push fails.
- Repository variable `DC_RELEASE_APP_CLIENT_ID` holds the App's client ID; secret `DC_RELEASE_APP_PRIVATE_KEY` holds the
  PEM private key.

## Installing `dc`

```sh
curl -fsSL https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.sh | sh
```

```powershell
irm https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.ps1 | iex
```

Both fetch the latest release, check its SHA-256 and install to `~/.local/bin` (or `$DC_INSTALL_DIR`). Pass a tag to
install a specific version. Name delegates to install them instead of `dc`, as `dc-<language>`, from the release that
matches `dc --version`:

```sh
curl -fsSL https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.sh | sh -s -- v<version> rust go
```

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.ps1))) -Version v<version> -Delegate rust,go
```

`--dry-run` (before the version) and `-DryRun` print the assets and URLs without downloading. `dc` finds the delegates
in the directories of `DC_DELEGATE_DIR`, then on `PATH`.

The binaries are not code-signed. Downloading with curl does not set the macOS quarantine flag; a binary downloaded in a
browser may be blocked by Gatekeeper, so run `xattr -d com.apple.quarantine dc` (and likewise for each delegate).

The VSIX of the matching platform needs no separate `dc`: the extension uses `dc.path` if set, then its bundled binary,
then `dc` on `PATH`. It downloads a missing delegate on request into its global storage (`delegates/<version>/`),
after checking it against `SHA256SUMS`.
