# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

`dc` is the reference CLI for "Director's Comments": tiny anchors in source comments point to markdown notes stored in
YAML sidecars. `docs/specification.md` defines the behavior; `docs/milestones.md` slices the work (M1, the format and
CLI, M2, the VS Code extension, M3, CI/release, and M4, the agent skill, are done; extras follow).

## Commands

Tools are pinned in `mise.toml`; tasks run inside `cli/`. A C compiler is needed for the tree-sitter grammars.

```sh
mise install            # Rust toolchain (also gh, node)
mise run check          # what CI runs: lint (cargo fmt --check, clippy -D warnings) + test
mise run build          # debug build; mise puts cli/target/debug on PATH
mise run build:release  # size-optimized (opt-level z, LTO, panic=abort), then UPX-packed except on macOS
mise run release:dry-run  # what commitizen would release; mise run version:check verifies the version files agree
mise run fmt

cd cli && cargo test <name>        # single test
cd cli && cargo test --test cli    # end-to-end tests only (also: --test schema)
```

CLI: `dc show <file>:<line>` (JSON of comments covering that line) and `dc lint [--format json] [path...]`. Exit codes:
0 ok, 1 `dc lint` found errors, 2 usage error or unreadable file. `dc show --stdin` and `dc lint --stdin-filename <file>`
read the source text from stdin (unsaved editor buffers); sidecars still come from disk.

Extension (`extension/`, TypeScript, Node pinned in `mise.toml`): `mise run ext:test | ext:lint | ext:build |
ext:package` (the VSIX). `check` includes the extension. Tests run with Node's built-in runner and type stripping, so use
only erasable TypeScript syntax (no parameter properties or enums). Modules without a `vscode` import (`dc.ts`,
`anchors.ts`, `render.ts`, `cache.ts`, `binary.ts`) hold the logic and are tested directly; the rest wires them to VS Code.

Releases are automatic: a merge to `main` runs commitizen (`.cz.toml`, `.github/workflows/release.yml`), which bumps the
version, updates `CHANGELOG.md`, tags, and publishes binaries and VSIXs. Never edit the version in `cli/Cargo.toml`,
`cli/Cargo.lock` or `extension/package.json` by hand; see `docs/releasing.md`. PR titles must be Conventional Commits
because the squash commit takes them.

## Architecture

`cli/` is a library crate (`src/lib.rs`) with a thin `src/main.rs` doing argument handling. The pipeline for one source
file:

1. `anchor`: parses opening/closing/point tags (`dc` plus an id; tag name case-insensitive, ids case-sensitive).
2. `scan` + `lang`: find comments and code lines. Language detection order is bundled tree-sitter grammar (Go, Markdown,
   Rust, TypeScript), then the delimiter table in `cli/data/fallback.txt`, then unsupported; never guess. Fallback
   scanning is purely lexical and is reported in output.
3. `doc`: turns anchors into spans and points and reports syntax errors.
4. `sidecar` + `resolve`: sidecars are `.<name>.dc.yaml` (per file) or `.dc.yaml` (per directory, keyed by relative
   path, optionally starting with a `root: true` metadata document). Resolution checks the file sidecar, the file's own
   directory, then parents nearest first until a `root` (or a `.git` directory with `git_root`); the first hit for an id
   wins.
5. `show` / `lint`: the two commands built on the above.

JSON output carries `schemaVersion` (`FORMAT_VERSION` in `lib.rs`). `schema/*.json` are JSON Schemas for sidecars,
checked against fixtures in `cli/tests/schema.rs`.

## Conventions

- The format is frozen as of M1. A change to the JSON schemas, exit codes or sidecar naming must update the spec,
  `schema/`, and the tests together.
- End-to-end tests in `cli/tests/cli.rs` run the built binary inside `cli/tests/fixtures/<dir>`; the `spec` fixture
  mirrors examples from the specification. Add a fixture directory for each new scenario.
- The agent skill lives in `.claude/skills/directors-comments/` (keep `SKILL.md` under the budget in
  `cli/tests/skill.rs`; detail goes in `references/`). Each scenario in `docs/skill-scenarios/` has `before/`, `after/`
  and `expect.txt`; a change to the skill or to `dc` output must keep them passing.
- The VS Code extension runs `dc` as a subprocess and renders its JSON; rules live only in the CLI. Do not port rules
  into TypeScript.
- Tool and runtime versions live only in `mise.toml`; CI installs from it.
- Git commit messages (and PR titles) always follow [Conventional Commits](https://www.conventionalcommits.org):
  `type(scope): subject`. Only four types are used: `feat` (minor), `fix` (patch), `chore` (no release) and `feat!`
  (breaking, major). Everything else is a `chore` with a scope, for example `chore(docs)` for documentation, and
  `chore(test)` or `chore(ci)` likewise. Releases will derive semantic versions from these.
