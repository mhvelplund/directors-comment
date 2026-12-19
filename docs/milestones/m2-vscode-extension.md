# M2: Basic VS Code extension

## Goal

Make director's comments visible and navigable in VS Code, built on the `dc` CLI from M1.

## Why this order

Once the CLI exists, the editor is the next thing you will use daily. Because the extension shells out to `dc`, it needs
only M1's JSON schema, not any other infrastructure.

## Scope

**Integration approach.** The extension runs `dc show` and `dc lint` as subprocesses and renders their JSON. There is one
implementation of the rules, so the editor and CLI cannot disagree. Spawn cost is handled with debouncing and caching of
results per file and line. WASM and a TypeScript port were considered and are not used in the MVP (WASM stays a
possible M5 item).

**Features** (from [VS Code extension](../specification.md#vs-code-extension)):

- A side panel synced to the cursor, shown when the cursor is inside a commented block.
- Hover text over annotated code.
- Diagnostics from `dc lint`, such as a `<dc x>` with no matching `</dc x>`.
- A command to jump from the cursor to the associated comment or comments.
- A command to insert a new anchor at the cursor, or a span around the selection, with a generated or typed id.
- Markdown rendering of comment text. Mermaid support is optional.
- Association of the sidecar JSON Schemas in `schema/` with `.dc.yaml` files, so sidecars get completion and validation.

**Locating `dc`.** A setting for the path, defaulting to `dc` on PATH. Bundling the binary in the extension arrives in
M3.

**Tooling.** TypeScript project, with the Node version pinned in `mise.toml`, and tests runnable through mise tasks.

## Out of scope

- Bundling `dc` in the extension and publishing (M3).
- Editors other than VS Code (M5).
- Editing sidecars from the panel. The extension reads and navigates, and inserting anchors is the only write.

## Spec sections covered

- [VS Code extension](../specification.md#vs-code-extension)
- [Success criteria](../specification.md#success-criteria), item 1.

## Deliverables

- `extension/` TypeScript project that builds a VSIX.
- Extension settings (`dc.path`, debounce delay, and a toggle for the panel).
- Tests for the subprocess wrapper, using recorded `dc` output.

## Acceptance criteria

1. Spec success criterion 1: you can see and navigate the comments for any annotated code, in the side panel and on
   hover.
2. Syntax errors appear as diagnostics within about a second of an edit.
3. Insert-anchor produces anchors that `dc lint` accepts.
4. The extension works against the M1 `dc` on Linux, macOS and Windows.

## Dependencies and risks

- Depends on M1 (JSON schema and `dc` binary).
- **Outcome:** `dc show --stdin` and `dc lint --stdin-filename <file>` were added for unsaved buffers (additive, no
  schema or exit-code change). The panel and hover run `dc show` per cursor line, cached per document version and line;
  a whole-file mode was not needed. Rendering and the VS Code wiring were checked by unit tests and the VSIX build,
  not in a live editor.
- **Latency of spawning a process** on every cursor move. Mitigation: debounce, cache, and ask `dc` for the whole file's
  anchors once rather than per line if needed (this may add a mode to the CLI, to be agreed with M1's schema).
- **Unsaved buffers.** `dc` reads from disk, so the extension must handle edits not yet saved, for example by piping the
  buffer on stdin. Decide whether `dc` needs a `--stdin` option before M1 freezes.
