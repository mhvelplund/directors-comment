# The `dc` command-line tool

The [VS Code extension](../README.md) bundles `dc`. Install it on its own to use it in a terminal, in CI, or with an
editor other than VS Code. For what `dc` accepts and prints, the specification is the reference:
[Tooling](specification.md#tooling-mvp).

## What a release contains

Everything is prebuilt on the [releases page](https://github.com/mhvelplund/directors-comment/releases/latest); you need
no toolchain. Each release has:

| Asset                                                                                      | For                                                                                     |
|--------------------------------------------------------------------------------------------|-----------------------------------------------------------------------------------------|
| `directors-comment-<platform>-<version>.vsix`                                              | VS Code extension with `dc` bundled; platforms `linux-x64`, `darwin-arm64`, `win32-x64` |
| `dc-x86_64-unknown-linux-musl`, `dc-aarch64-apple-darwin`, `dc-x86_64-pc-windows-msvc.exe` | the `dc` CLI alone                                                                      |
| `dc-<language>-<target>[.exe]`, for example `dc-rust-x86_64-pc-windows-msvc.exe`           | a language delegate, which `dc` needs to read that language's comments                  |
| `SHA256SUMS`                                                                               | checksums of the binaries                                                               |

`dc` itself knows no programming language. It reads comments through one delegate per language, a small `dc-<language>`
executable: `go`, `rust`, `typescript`, `javascript`, `python`, `c`, `cpp`, `shell` and `markdown` (see
[Supported languages](specification.md#supported-languages)). Delegates are released with `dc`, under the same
version, and are installed separately.

## Install

To fetch the right binary, verified against its checksum, into `~/.local/bin` (`DC_INSTALL_DIR` changes it):

```sh
curl -fsSL https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.sh | sh
# then the delegates you need, from the release that matches `dc --version`:
curl -fsSL https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.sh | sh -s -- v<version> rust go
```

On Windows use [`scripts/install.ps1`](../scripts/install.ps1), with `-Version v<version> -Delegate rust,go` for
delegates. Both scripts take a dry run (`--dry-run` before the version, or `-DryRun`) that prints the assets and URLs
without downloading. See [releasing](releasing.md) for versioning and the macOS quarantine note.

`dc` looks for `dc-<language>` (`.exe` on Windows) in the directories listed in `DC_DELEGATE_DIR`, then on `PATH`. A file
whose delegate is missing is reported as such (`missing-delegate`, exit code 2), with the asset to download; it is never
taken for a file without comments. (`dc lint` needs no delegate for a file that contains no `<dc` at all.)

## Use

```sh
dc show src/main.go:13     # JSON: every comment covering that line
dc lint                    # check anchors and sidecars below the current directory
dc lint --format json src  # machine-readable findings
dc show f.go:3 --stdin < f.go                       # read the text from stdin, for unsaved editor buffers
dc lint --stdin-filename f.go < f.go                # likewise: check stdin as f.go
dc show include/x.h:4 --lang c                      # read this file with dc-c (.h goes to dc-cpp by default)
```

Exit codes: `0` success, `1` `dc lint` found errors, `2` usage error or a file that could not be checked (unreadable,
or its delegate is missing or failed). A `.dc-languages.yaml` in a project directory maps more endings to languages and
chooses between languages that share one; see
[the specification](specification.md#choosing-the-language-and-the-delegates).

## Sidecar schemas without the extension

Sidecars have JSON Schemas in [`schema/`](../schema), for editors with YAML schema support. The VS Code extension
includes them for the Red Hat YAML extension (when a sidecar is in YAML language mode). To use them elsewhere, add to your
settings:

```json
"yaml.schemas": {
  "schema/file-sidecar.schema.json": "**/.*.dc.yaml",
  "schema/dir-sidecar.schema.json": "**/.dc.yaml"
}
```

## Agent skill

[`skills/directors-comments/`](../skills/directors-comments/SKILL.md) is an agent skill that teaches agents to read
comments with `dc show`, keep anchors intact and update comments when they change code. Install it with
[`npx skills`](https://github.com/vercel-labs/skills):

```sh
npx skills add mhvelplund/directors-comment --skill directors-comments
```

The VS Code extension offers to run this for you (`Director's Comments: Install Agent Skill`). For other agents see
[its notes](../skills/directors-comments/references/other-agents.md). Scripted scenarios for it are in
[`skill-scenarios/`](skill-scenarios).
