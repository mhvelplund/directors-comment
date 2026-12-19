# directors-comment
Keep rich code commentary out of your source: tiny anchors in comments point to markdown notes in a YAML sidecar that humans and AI agents can read on demand.

See [the specification](docs/specification.md) and the [milestones](docs/milestones.md).

## Installing

Each release has `dc` binaries for Linux x86-64 (static), macOS Apple Silicon and Windows x86-64, and a VSIX per platform
that bundles `dc`. To fetch the right binary, verified against its checksum:

```sh
curl -fsSL https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.sh | sh
```

On Windows use [`scripts/install.ps1`](scripts/install.ps1). See [`docs/releasing.md`](docs/releasing.md) for releases,
versioning and the macOS quarantine note.

## Building

All tools are pinned in [`mise.toml`](mise.toml), using [mise](https://mise.jdx.dev). On a fresh clone:

```sh
mise install        # Rust toolchain
mise run check      # formatting, clippy and all tests
mise run build      # debug build of cli/target/debug/dc
```

Building the tree-sitter grammars needs a C compiler: MSVC build tools on Windows, Xcode command line tools on macOS,
and `gcc` or `clang` on Linux.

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
schemas. It uses the `dc` bundled in the release VSIX, or `dc` from the `dc.path` setting or `PATH`.

```sh
mise run ext:test       # unit tests; also runs against cli/target/debug/dc if built (mise run build)
mise run ext:package    # builds extension/directors-comment-<version>.vsix
code --install-extension extension/directors-comment-0.1.0.vsix
```

## Agent skill

[`.claude/skills/directors-comments/`](.claude/skills/directors-comments/SKILL.md) is a Claude Code skill that teaches
agents to read comments with `dc show`, keep anchors intact and update comments when they change code. For other agents
see [its notes](.claude/skills/directors-comments/references/other-agents.md). Scripted scenarios for it are in
[`docs/skill-scenarios/`](docs/skill-scenarios).

## Using `dc`

```sh
dc show src/main.go:13     # JSON: every comment covering that line
dc lint                    # check anchors and sidecars below the current directory
dc lint --format json src  # machine-readable findings
dc show f.go:3 --stdin < f.go                       # read the text from stdin, for unsaved editor buffers
dc lint --stdin-filename f.go < f.go                # likewise: check stdin as f.go
```

Exit codes: `0` success, `1` `dc lint` found errors, `2` usage error or unreadable file.
