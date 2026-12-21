# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

`dc` is the reference CLI for "Director's Comments": tiny anchors in source comments point to markdown notes stored in
YAML sidecars. `docs/specification.md` defines the behavior; `docs/milestones.md` slices the work (M1, the format and
CLI, M2, the VS Code extension, M3, CI/release, and M4, the agent skill, are done; M5's language delegates are done, and
Marketplace publishing follows).

## Commands

Tools are pinned in `mise.toml`; tasks run inside `cli/`. A C compiler is needed for the tree-sitter grammars of the
delegates.

```sh
mise install            # Rust toolchain (also gh, node)
mise run check          # what CI runs: lint (cargo fmt --check, clippy -D warnings) + test + extension
mise run build          # debug build of the whole workspace (dc and every delegate); mise puts cli/target/debug on PATH
mise run build:release  # size-optimized (opt-level z, LTO, panic=abort) dc and delegates, UPX-packed except on macOS
mise run dist           # after build:release: dc-<target>, dc-<language>-<target> in dist/, with .sha256 and .size
bash scripts/smoke-delegates.sh dist  # dc show through each released delegate, as the release workflow does
mise run release:dry-run  # what commitizen would release; mise run version:check verifies the version files agree
mise run fmt

cd cli && cargo build --workspace  # the tests run the delegates, so build them first (mise run test does)
cd cli && cargo test <name>        # single test
cd cli && cargo test --test cli    # end-to-end tests only (also: --test schema, --test delegates, --test skill)
```

CLI: `dc show <file>:<line>` (JSON of comments covering that line) and `dc lint [--format json] [path...]`. Exit codes:
0 ok, 1 `dc lint` found errors, 2 usage error or a file that could not be checked (unreadable, not UTF-8, delegate
missing or failed, bad `.dc-languages.yaml`). `dc show --stdin` and `dc lint --stdin-filename <file>` read the source
text from stdin (unsaved editor buffers); sidecars still come from disk. `--lang <name>` and `--language-id <id>` pick
the language for one file. `dc` finds delegates in `--delegate-dir`, then `DC_DELEGATE_DIR` (a path list), then `PATH`;
the per-request timeout is 10 s unless `DC_DELEGATE_TIMEOUT_MS` says otherwise. Running `dc` from a checkout needs
`DC_DELEGATE_DIR=cli/target/debug` (or the delegates on `PATH`), after `mise run build`.

Extension (`extension/`, TypeScript, Node pinned in `mise.toml`): `mise run ext:test | ext:lint | ext:build |
ext:package` (the VSIX). `check` includes the extension. Tests run with Node's built-in runner and type stripping, so use
only erasable TypeScript syntax (no parameter properties or enums). Modules without a `vscode` import (`dc.ts`,
`anchors.ts`, `render.ts`, `cache.ts`, `binary.ts`, `delegates.ts`, `skill.ts`) hold the logic and are tested directly;
the rest wires them to VS Code. The VSIX bundles only `dc`; `delegates.ts` downloads a missing delegate from the GitHub
release on request and verifies it against `SHA256SUMS`.

Releases are automatic: a merge to `main` runs commitizen (`.cz.toml`, `.github/workflows/release.yml`), which bumps the
version, updates `CHANGELOG.md`, tags, and publishes `dc`, the nine delegates (`dc-<language>-<target>[.exe]`, one
version for all) and the VSIXs. Never edit the version in `cli/Cargo.toml`,
`cli/Cargo.lock` or `extension/package.json` by hand; see `docs/releasing.md`. PR titles must be Conventional Commits
because the squash commit takes them.

## Architecture

`cli/` is a Cargo workspace. Its root package is `dc`, a library crate (`src/lib.rs`) with a thin `src/main.rs` doing
argument handling; `dc` has no tree-sitter dependency and knows no language. Other members:

- `crates/dc-protocol`: the line-delimited JSON protocol (hello, request, scan reply) and the `run` loop every delegate
  uses. `dc` depends on it.
- `crates/dc-scan`: tree-sitter helpers shared by the delegates (comment visiting, columns, first code column).
- `crates/dc-fake-delegate`: a misbehaving delegate for the client tests; never released.
- `delegates/dc-<language>`: one small binary per language (go, rust, typescript, javascript, python, c, cpp, shell,
  markdown), each with its grammar. The package and binary are named after the directory.

The pipeline for one source file:

1. `anchor`: parses opening/closing/point tags (`dc` plus an id; tag name case-insensitive, ids case-sensitive).
2. `registry` + `scan` + `delegate`: pick the language (`--lang`, then `--language-id`, then the file ending in
   `cli/data/languages.yaml` layered with the nearest `.dc-languages.yaml`, with `prefer` for shared endings such as
   `.h`, then the shebang of a name without a `.`; otherwise unsupported, never guessed), then ask that language's
   delegate for the comments and code lines over one persistent process per language. A missing or failed delegate is a
   `missing-delegate` or `delegate-failed` finding (exit 2), never "no comments". `lang` only recognizes sidecar names.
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
- The agent skills live in `skills/directors-comments/` (mechanics) and `skills/directors-commentary/` (working style:
  record and respect decisions). Keep each `SKILL.md` under the budget in `cli/tests/skill.rs`; detail goes in
  `references/`. Each scenario in `docs/skill-scenarios/` has `before/`, `after/`
  and `expect.txt`; a change to the skill or to `dc` output must keep them passing.
- The repository dogfoods its anchors: `dc lint cli/src cli/crates cli/delegates` stays clean (the pre-commit hook runs
  `dc lint cli/src` with `DC_DELEGATE_DIR=cli/target/debug`). When code with `<dc id>` anchors moves, move its sidecar
  entries in the same commit.
- A new language is a new `cli/delegates/dc-<name>` crate plus an entry in `cli/data/languages.yaml`; the release
  scripts pick up every directory there, but `scripts/smoke-delegates.sh` lists the delegates and needs a fixture in
  `cli/tests/fixtures/smoke/`.
- The VS Code extension runs `dc` as a subprocess and renders its JSON; rules live only in the CLI. Do not port rules
  into TypeScript.
- Tool and runtime versions live only in `mise.toml`; CI installs from it.
- Git commit messages (and PR titles) always follow [Conventional Commits](https://www.conventionalcommits.org):
  `type(scope): subject`. Only four types are used: `feat` (minor), `fix` (patch), `chore` (no release) and `feat!`
  (breaking, major). Everything else is a `chore` with a scope, for example `chore(docs)` for documentation, and
  `chore(test)` or `chore(ci)` likewise. Releases will derive semantic versions from these.
