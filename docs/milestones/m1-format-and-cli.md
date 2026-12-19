# M1: Format and minimal CLI

**Priority:** highest. Everything else builds on this milestone.

## Goal

Freeze format v1 and ship a minimal `dc` CLI that you can run on real code: `dc show` to read comments for a line, and
`dc lint` to check anchors and sidecars.

## Why this order

The CLI is the reference implementation and the engine behind the editor (M2) and the agents (M4). Both consume its JSON
output, so the format and the output schema must be settled first. It is also the quickest thing you can use yourself.

## Scope

**Settle the format.** These open questions from the spec block everything else, and are decided at the start of this
milestone and written back into the spec (which then moves from Draft v0.1 to format v1):

- The final JSON schema for `dc show`.
- The exit codes of `dc lint`.
- Whether per-file sidecars need a `.dc` infix (`.main.go.dc.yaml`) so they cannot be confused with unrelated YAML.
- The defaults marked *(proposed)* in the spec: case-insensitive tag name, and the platform list (narrowed, see
  [milestones.md](../milestones.md#platforms)).

**Repository and tooling.**

- Cargo workspace for `dc`.
- `mise.toml` pinning the Rust toolchain (Node is added in M2). A fresh clone runs `mise install` and can build.
- The size-oriented release profile from the spec. Measure before adopting it.

**`dc show <file>:<line>`.**

- Anchor parsing: spans, point anchors, trailing and standalone placement, nesting and overlap.
- Sidecar resolution: per-file and per-directory sidecars, the parent-directory search, `root: true`, and `--git-root`.
- First-paragraph summary extraction.
- JSON output that contains only the comments covering the line.

**`dc lint [path...]`.**

- Every syntax error in [Syntax errors](../specification.md#syntax-errors).
- Sidecar consistency: sidecars with no source file, and entries whose id has no anchor.
- Warnings for unknown metadata attributes and shadowed entries.
- Non-zero exit when errors are found.

**Language support.**

- A first set of tree-sitter grammars: Go, Rust, TypeScript and Markdown (to be confirmed in the first week, based on
  the languages you work in).
- The data-driven fallback delimiter table, and the rule that tools report when they used it.
- Files with neither are reported as unsupported.

## Out of scope

- The remaining bundled grammars, binary size budget and `build-std` (M5).
- Project-level language mapping overrides (M5).
- Release automation (M3). Binaries are built locally.
- Staleness detection (M5).

## Spec sections covered

- [Concepts](../specification.md#concepts)
- [Anchor syntax](../specification.md#anchor-syntax), including [Syntax errors](../specification.md#syntax-errors)
- [Recognizing comments](../specification.md#recognizing-comments) (partial grammar set)
- [Sidecars](../specification.md#sidecars), including [Resolution](../specification.md#resolution) and
  [Moving and renaming files](../specification.md#moving-and-renaming-files)
- [Comment content](../specification.md#comment-content)
- [CLI](../specification.md#cli)
- Open questions: JSON schema, exit codes, sidecar naming.

## Deliverables

- `docs/specification.md` updated to format v1, with the open questions above resolved.
- `dc` binary with `show` and `lint`.
- `mise.toml` and a README section on building from a fresh checkout.
- A fixture-based test suite that includes every example in the spec.

## Acceptance criteria

1. Spec success criteria 2 and 4 hold for the supported languages: `dc show` returns exactly the comments covering a
   line as JSON, and `dc lint` detects every syntax error the spec lists.
2. The spec's Go, Python (fallback) and Markdown examples are fixtures and pass.
3. A fresh clone with only mise installed builds and tests `dc` on Linux and macOS (you can verify Windows locally, and
   it becomes a CI target in M3).
4. You use it on a real project and the output is good enough to build M2 on.

## Dependencies and risks

- No dependencies. It is the root of the milestone chain.
- **Tree-sitter integration cost.** Grammars add build time and binary size. Mitigation: start with four, make
  selection a build-time feature early, and record the sizes for M5.
- **Schema churn.** Changing the JSON after M2 starts costs the extension and skill work. Mitigation: freeze the schema
  at the end of this milestone and version it with a `schemaVersion` field.

## Outcome

Implemented in `cli/`. Decisions made while settling the format, all recorded in the spec:

- **`dc show` JSON:** `schemaVersion`, `file`, `line`, `comments[]` and `warnings[]`. Anchors with no comment are listed
  with `null` text, so an agent can tell them from no anchor. See
  [`dc show` output](../specification.md#dc-show-output-format-v1).
- **`dc lint` exit codes:** 0 clean (warnings allowed), 1 errors found, 2 usage or I/O error. Findings are available as
  text or JSON (`--format json`), which M2 uses for diagnostics.
- **Sidecar naming:** per-file sidecars are `.<name>.dc.yaml`. The infix stops the orphan check from flagging unrelated
  hidden YAML files, and it matches the per-directory `.dc.yaml`.
- **Grammars:** Go, Rust, TypeScript (`.ts`, `.mts`, `.cts`, `.tsx`) and Markdown. Everything else with an entry in
  `cli/data/fallback.txt` (which is data) uses the fallback and says so. *Later:* M5 moved every grammar into a language
  delegate and removed the fallback table; see [M5](m5-everything-else.md#outcome).

Known gaps, left for later milestones:

- No `--stdin` yet, so editors cannot check unsaved buffers. Decide in M2 and add it to the CLI there.
- The release binary is about 5.3 MB on Windows x86-64 with four grammars. The budget is an M5 item.
- Shell files with a `sh` shebang and no extension are not detected.
- Windows is built and tested locally only. Linux and macOS builds arrive with CI in M3.
