# directors-comment
Keep rich code commentary out of your source: tiny anchors in comments point to markdown notes in a YAML sidecar that humans and AI agents can read on demand.

See [the specification](docs/specification.md) and the [milestones](docs/milestones.md).

## Building

All tools are pinned in [`mise.toml`](mise.toml), using [mise](https://mise.jdx.dev). On a fresh clone:

```sh
mise install        # Rust toolchain
mise run check      # formatting, clippy and all tests
mise run build      # debug build of cli/target/debug/dc
```

Building the tree-sitter grammars needs a C compiler: MSVC build tools on Windows, Xcode command line tools on macOS,
and `gcc` or `clang` on Linux.

Sidecars have JSON Schemas in [`schema/`](schema), for editors with YAML schema support. To use them in VS Code with the
YAML extension, add to your settings:

```json
"yaml.schemas": {
  "schema/file-sidecar.schema.json": "**/.*.dc.yaml",
  "schema/dir-sidecar.schema.json": "**/.dc.yaml"
}
```

## Using `dc`

```sh
dc show src/main.go:13     # JSON: every comment covering that line
dc lint                    # check anchors and sidecars below the current directory
dc lint --format json src  # machine-readable findings
```

Exit codes: `0` success, `1` `dc lint` found errors, `2` usage error or unreadable file.
