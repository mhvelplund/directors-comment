# directors-comment
Keep rich code commentary out of your source: tiny anchors in comments point to markdown notes in a YAML sidecar that
humans and AI agents can read on demand.

See [the specification](docs/specification.md) and the [milestones](docs/milestones.md).

## Trying it out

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
[Supported languages](docs/specification.md#supported-languages)). Delegates are released with `dc`, under the same
version, and are installed separately.

**VS Code:** download the VSIX for your platform, then install it with

```sh
code --install-extension directors-comment-<platform>-<version>.vsix
```

(or *Extensions: Install from VSIX...* in the command palette). The VSIX bundles `dc` but no delegates: the first time
you open a file whose delegate is missing, the panel offers a link to download it from the matching release, checks it
against `SHA256SUMS` and keeps it in its own storage. See [the extension's notes](extension/README.md).

**CLI:** to fetch the right binary, verified against its checksum, into `~/.local/bin` (`DC_INSTALL_DIR` changes it):

```sh
curl -fsSL https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.sh | sh
# then the delegates you need, from the release that matches `dc --version`:
curl -fsSL https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.sh | sh -s -- v<version> rust go
```

On Windows use [`scripts/install.ps1`](scripts/install.ps1), with `-Version v<version> -Delegate rust,go` for delegates.
Both scripts take a dry run (`--dry-run` before the version, or `-DryRun`) that prints the assets and URLs without
downloading. `dc` looks for `dc-<language>` (`.exe` on Windows) in the directories listed in `DC_DELEGATE_DIR`, then on
`PATH`. A file whose delegate is missing is reported as such (`missing-delegate`, exit code 2), with the asset to
download; it is never taken for a file without comments. (`dc lint` needs no delegate for a file that contains no `<dc`
at all.) See [`docs/releasing.md`](docs/releasing.md) for releases,
versioning and the macOS quarantine note.

## Building from source

All tools are pinned in [`mise.toml`](mise.toml), using [mise](https://mise.jdx.dev). On a fresh clone:

```sh
mise install        # Rust toolchain, Node and the other pinned tools
mise run check      # formatting, clippy and all tests
mise run build      # debug build of dc and every delegate in cli/target/debug
```

`cli/` is a Cargo workspace: `dc` at its root, the shared crates in `cli/crates/` and one delegate per language in
`cli/delegates/`. To run a debug `dc` against the debug delegates, point `DC_DELEGATE_DIR` at them:
`DC_DELEGATE_DIR=cli/target/debug dc lint cli/src`.

Building the delegates' tree-sitter grammars needs a C compiler: MSVC build tools on Windows, Xcode command line tools
on macOS, and `gcc` or `clang` on Linux.

Sidecars have JSON Schemas in [`schema/`](schema), for editors with YAML schema support. The VS Code extension below
registers them itself. To use them without it, with the YAML extension, add to your settings:

```json
"yaml.schemas": {
  "schema/file-sidecar.schema.json": "**/.*.dc.yaml",
  "schema/dir-sidecar.schema.json": "**/.dc.yaml"
}
```

## VS Code extension

[`extension/`](extension) is a TypeScript extension that runs `dc` and shows its output: a side panel that follows the
cursor, hovers, diagnostics (also for unsaved edits), *Go to Comment* and *Insert Anchor* commands, and the sidecar
schemas. It uses the `dc` bundled in the release VSIX, or `dc` from the `dc.path` setting or `PATH`, and offers to
download missing language delegates.

To build and install it yourself, you need the pinned tools (`mise install`):

```sh
mise run ext:test       # builds dc first, then runs the extension tests against it
mise run ext:package    # builds extension/directors-comment-<version>.vsix, without a bundled dc
code --install-extension extension/directors-comment-<version>.vsix
```

A VSIX built this way needs `dc` on `PATH` (`mise run build` puts it there) or in the `dc.path` setting, and the
delegates in a directory on `DC_DELEGATE_DIR` or `PATH` (`mise run build` leaves them next to `dc` in
`cli/target/debug`).

## Agent skill

[`skills/directors-comments/`](skills/directors-comments/SKILL.md) is an agent skill that teaches
agents to read comments with `dc show`, keep anchors intact and update comments when they change code. Install it with
[`npx skills`](https://github.com/vercel-labs/skills):

```sh
npx skills add mhvelplund/directors-comment --skill directors-comments
```

The VS Code extension offers to run this for you (`Director's Comments: Install Agent Skill`). For other agents see [its notes](skills/directors-comments/references/other-agents.md). Scripted scenarios for it are in
[`docs/skill-scenarios/`](docs/skill-scenarios).

## Using `dc`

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
[the specification](docs/specification.md#choosing-the-language-and-the-delegates).
