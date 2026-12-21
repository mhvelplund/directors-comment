# Development

How to build, test and change Director's Comments. For using it, see the [README](../README.md). The behavior is defined
by the [specification](specification.md), and the work is sliced in the [milestones](milestones.md). Releases are
automatic; see [releasing](releasing.md).

## Building from source

All tools are pinned in [`mise.toml`](../mise.toml), using [mise](https://mise.jdx.dev). On a fresh clone:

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

Other tasks: `mise run build:release` (size-optimized `dc` and delegates), `mise run dist` (release assets in `dist/`),
`mise run fmt`. The repository uses its own anchors; `dc lint cli/src cli/crates cli/delegates` must stay clean.

## VS Code extension

[`extension/`](../extension) is a TypeScript extension that runs `dc` as a subprocess and renders its JSON; the rules
live only in the CLI. Its own README is the Marketplace page. The *Features* section of the root README is copied into
it by `extension/build.mjs`: edit it in the root README only (a test fails when they differ).

```sh
mise run ext:test       # builds dc first, then runs the extension tests against it
mise run ext:package    # builds extension/directors-comment-<version>.vsix, without a bundled dc
code --install-extension extension/directors-comment-<version>.vsix
```

A VSIX built this way needs `dc` on `PATH` (`mise run build` puts it there) or in the `dc.path` setting, and the
delegates in a directory on `DC_DELEGATE_DIR` or `PATH` (`mise run build` leaves them next to `dc` in
`cli/target/debug`). To bundle a `dc`, copy a release `dc` to `extension/bin/` (`dc.exe` on Windows) before packaging, as the
release workflow does.

Tests use Node's built-in runner with type stripping, so use only erasable TypeScript syntax (no parameter properties or
enums). Logic lives in modules without a `vscode` import so it can be tested directly.
