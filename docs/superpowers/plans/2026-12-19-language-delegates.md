# Language Delegates Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Move all language-specific comment scanning out of `dc` into per-language `dc-<name>` delegate executables (nine of them), published as GitHub release assets and offered for download by the VS Code extension and the agent skill.

**Architecture:** The `cli/` crate becomes the root of a Cargo workspace. `dc` keeps anchors, sidecars, `show` and `lint`. It finds a language through an embedded YAML registry, then starts one persistent `dc-<name> serve` process per language per run and exchanges newline-delimited JSON with it. Delegates are tiny binaries over a shared `dc-scan` helper crate and the shared `dc-protocol` types.

**Tech Stack:** Rust 1.100.1 (edition 2024), tree-sitter 0.27 grammars, serde, serde_json, serde_yaml_ng; TypeScript (Node's built-in test runner, type stripping) for the extension; bash release scripts; GitHub Actions; mise.

**Spec:** `docs/superpowers/specs/2026-12-19-language-delegates-design.md`. The milestone doc is `docs/milestones/m5-everything-else.md`.

## Global Constraints

- Branch `feat/language-delegates`. Commit messages are Conventional Commits (`feat`, `fix`, `chore`, `feat!`); the cutover commit (Task 6) is `feat!`. End every commit message with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`. Never edit versions by hand; never push to `main`; do not merge (a merge to `main` releases automatically).
- Protocol version is `1`. Hello line: `{"hello":{"protocol":1,"name":"rust","version":"0.3.0"}}`. Request: `{"id":7,"filename":"src/main.rs","text":"..."}`. Reply: `{"id":7,"scan":{"comments":[...],"firstCodeCol":[...],"parseErrors":false}}` or `{"id":7,"error":"message"}`. One JSON object per line, UTF-8; stdout carries nothing else.
- Comment JSON fields (camelCase): `startLine` (1-based), `startCol` (0-based byte), `startCharCol` (0-based Unicode scalar), `endLine` (1-based), `text` (delimiters and surrounding whitespace removed). `firstCodeCol` has one entry per line, `null` or the byte column of the first code token.
- Delegate names and endings: `go` `.go`; `rust` `.rs`; `typescript` `.ts .mts .cts .tsx` (TSX grammar for `.tsx`); `javascript` `.js .mjs .cjs .jsx`; `python` `.py`; `c` `.c .h`; `cpp` `.cc .cpp .cxx .hh .hpp .hxx .h`; `shell` `.sh .bash` plus shebangs `sh`, `bash` for extensionless files; `markdown` `.md .markdown`. `prefer: {.h: cpp}`. VS Code ids: `go`, `rust`, `typescript`, `typescriptreact`, `javascript`, `javascriptreact`, `python`, `c`, `cpp`, `shellscript`, `markdown`.
- Discovery order: `--delegate-dir <dir>`, then each directory in `DC_DELEGATE_DIR` (platform path-list separator), then `PATH`. Executable name `dc-<name>`, plus `.exe` on Windows. Per-request timeout 10 s, overridable by `DC_DELEGATE_TIMEOUT_MS`.
- Finding codes: `missing-delegate`, `delegate-failed` (crash, hang, error reply, bad hello, protocol mismatch). Both are errors that make `dc lint` exit 2 (add to `OPERATIONAL` in `cli/src/lint.rs`) and never mean "no comments". Existing code `unsupported` (warning, explicit files only) stays, and its message keeps the phrase `unsupported file type` (the extension matches it).
- Missing-delegate details object: `{"name":"dc-rust","language":"rust","version":"<dc version>","asset":"dc-rust-<target>[.exe]","url":"https://github.com/mhvelplund/directors-comment/releases/download/v<version>/<asset>"}`. `<target>` is the Rust target triple `dc` was built for, captured by `cli/build.rs` as `DC_TARGET`; `.exe` when the triple contains `windows`.
- Release assets: `dc-<name>-<target>[.exe]` for `dc` and all nine delegates on `x86_64-unknown-linux-musl`, `aarch64-apple-darwin`, `x86_64-pc-windows-msvc`; checksums in the existing combined `SHA256SUMS`. UPX exactly where `dc` is packed today (not on macOS).
- `cli/tests/skill.rs` caps `SKILL.md` at 6,000 bytes (now 5,101). Reference files are uncapped.
- The repo dogfoods its own anchors: `dc lint cli` must stay clean. When code carrying `<dc id>` anchors moves, move its sidecar entries with it in the same commit. Pre-commit and CI run `dc lint cli/src`, which now needs delegates on `DC_DELEGATE_DIR`.
- `FORMAT_VERSION` stays 1. Sidecar format and sidecar schemas do not change. Rules live only in the CLI; do not port them into TypeScript.
- The VSIX bundles only `dc`. Extension code stays free of `vscode` imports wherever it is testable (`dc.ts`, `binary.ts`, new `delegates.ts`). Use erasable TypeScript only.
- All tool versions stay in `mise.toml`. Tests run through mise tasks.

## Review Focus

Failure modes the spec implies but no obvious task exercises. Each has a test in the task named in brackets.

1. A multi-megabyte source file sent through the pipe must not deadlock (writer and reader on separate threads) [Task 5].
2. A delegate that prints garbage, hangs, exits early or answers `error` must produce `delegate-failed`, and the file must never be treated as comment-free [Task 5, Task 6].
3. `dc lint` over many files of one language spawns exactly one delegate process for that language [Task 5].
4. A UTF-8 byte order mark, CRLF line endings and non-ASCII text before a comment give the same columns as before the change [Task 3, Task 6].
5. Windows: `.exe` lookup, and a delegate directory path with spaces and non-ASCII characters [Task 5].
6. Registry edge cases: uppercase `.H`, a name like `Makefile` with no ending and no shebang, an ending claimed by two languages without a `prefer` entry (unsupported, never guessed) [Task 4].
7. Extension: a checksum mismatch deletes the download and does not install; a declined prompt is not repeated in the session [Task 10].

## File Structure

| Path | Responsibility |
|---|---|
| `cli/Cargo.toml` | Workspace root and the `dc` package. `[workspace.package] version`, shared release profile, members `crates/*` and `delegates/*` |
| `cli/crates/dc-protocol/` | Protocol types (`Hello`, `Request`, `Response`, `Comment`, `Scan`), line framing, the `serve` loop |
| `cli/crates/dc-scan/` | tree-sitter helpers moved out of `scan.rs`: `LineIndex`, `Delims`, `strip_comment`, `make_comment`, `scan_tree` |
| `cli/crates/dc-fake-delegate/` | Test-only delegate whose behaviour is chosen by `FAKE_MODE`; never released |
| `cli/delegates/dc-<name>/` | One tiny binary per language (nine) |
| `cli/src/registry.rs` | `languages.yaml` parsing, override file, language choice |
| `cli/data/languages.yaml` | The embedded registry. Replaces `cli/data/fallback.txt` |
| `cli/src/delegate.rs` | Finding, spawning and talking to a delegate |
| `cli/src/lang.rs` | Slimmed to `is_sidecar_name` and shebang helpers |
| `cli/src/scan.rs` | A thin client: registry, then delegate. Re-exports `Scan` and `Comment` |
| `cli/build.rs` | Exports `DC_TARGET` |
| `cli/tests/delegates.rs` | Per-delegate fixture table, run against each built delegate over the protocol |
| `extension/src/delegates.ts` | Pure logic: asset URL, checksum verify, storage paths, prompt state |
| `extension/src/delegateUi.ts` | `vscode` wiring: notification, download, progress |

---

### Task 1: Workspace and the protocol crate

**Files:**
- Modify: `cli/Cargo.toml`, `.cz.toml`, `mise.toml`, `scripts/check-versions.sh`
- Create: `cli/crates/dc-protocol/Cargo.toml`, `cli/crates/dc-protocol/src/lib.rs`

**Interfaces:**
- Produces, in `dc_protocol`: `pub const PROTOCOL: u32 = 1;` `pub struct Hello { pub protocol: u32, pub name: String, pub version: String }`; `pub struct Request { pub id: u64, pub filename: String, pub text: String }`; `pub struct Comment { pub start_line: usize, pub start_col: usize, pub start_char_col: usize, pub end_line: usize, pub text: String }`; `pub struct Scan { pub comments: Vec<Comment>, pub first_code_col: Vec<Option<usize>>, pub parse_errors: bool }` with `Scan::is_code_line(&self, line: usize) -> bool` and `Scan::code_col(&self, line: usize) -> Option<usize>` (moved unchanged from `scan.rs`); `pub enum Response { Scan { id: u64, scan: Scan }, Error { id: u64, error: String } }`. All serde, camelCase, `Hello` wrapped as `{"hello": ...}` by `pub fn hello_line(name: &str, version: &str) -> String`. `pub fn serve(name: &str, version: &str, scan: impl FnMut(&str, &str) -> Result<Scan, String>) -> std::process::ExitCode` reads requests from stdin until EOF, writes the hello first, then one reply per request. `--protocol` as the first argument prints the hello line and exits 0 (`pub fn run(name, version, scan)` wraps both, so a delegate's `main` is one call).

- [ ] **Step 1: Tests in `dc-protocol`** (`#[cfg(test)]`): `hello_line_matches_spec` (equals `{"hello":{"protocol":1,"name":"rust","version":"0.3.0"}}`); `request_round_trip`; `scan_serializes_camel_case` (keys `startLine`, `startCol`, `startCharCol`, `endLine`, `firstCodeCol`, `parseErrors`); `is_code_line_and_code_col` (copy the two methods' behaviour from `cli/src/scan.rs`); `serve_answers_in_order` (in-memory reader and writer variant `serve_io<R: BufRead, W: Write>`); `serve_reports_scan_error_as_error_reply`; `serve_ignores_blank_lines_and_stops_at_eof`.
- [ ] **Step 2:** `cd cli && cargo test -p dc-protocol` fails (crate missing).
- [ ] **Step 3: Convert `cli/Cargo.toml`** to `[workspace]` plus the existing `[package]`: `members = ["crates/*", "delegates/*"]`, `[workspace.package] version = "0.3.0"` (the package uses `version.workspace = true`), release profile unchanged. Create the crate. `serve_io` is the testable core.
- [ ] **Step 4: Plumbing.** `.cz.toml` `version_files` stays `cli/Cargo.toml:^version`; confirm commitizen's dry run (`mise run release:dry-run`) would rewrite the `[workspace.package]` line. Update `scripts/check-versions.sh` to also require every workspace crate in `cli/Cargo.lock` to carry the same version (loop over `name = "dc*"` entries). `mise.toml`: `test` becomes `cargo build --workspace` then `cargo test --workspace`; `lint` uses `--workspace` for clippy; `build` becomes `cargo build --workspace`.
- [ ] **Step 5:** `mise run check` passes. Commit `chore(build): turn cli into a workspace and add dc-protocol`.

### Task 2: The shared scanning crate

**Files:**
- Create: `cli/crates/dc-scan/Cargo.toml`, `cli/crates/dc-scan/src/lib.rs`
- Modify: `cli/src/scan.rs` (nothing yet; copy, do not delete, so `dc` keeps building until Task 6), the sidecar `cli/src/.scan.rs.dc.yaml` (copy the entries for moved anchors; Task 6 removes the originals)

**Interfaces:**
- Consumes: `dc_protocol::{Scan, Comment}`.
- Produces: `pub struct Delims { pub line: Vec<String>, pub block: Vec<(String, String)> }` (with `Delims::slashes()` for `//` and `/* */`, and `Delims::hash()` for `#`); `pub struct LineIndex` with `new(&str)`, `pos(usize) -> (usize, usize)`, `lines() -> usize`; `pub fn strip_comment(raw: &str, d: &Delims) -> String`; `pub fn make_comment(src: &str, idx: &LineIndex, start_byte: usize, end_line0: usize, raw: &str, d: &Delims) -> Comment`; `pub fn scan_tree(language: &tree_sitter::Language, d: &Delims, src: &str) -> Result<Scan, String>` (the body of `scan_grammar` and `visit`; node kinds `comment`, `line_comment`, `block_comment`). `strip_comment` keeps the doc-comment rule for `//` followed by `/` or `!`.

- [ ] **Step 1: Tests** in `dc-scan`, moved or adapted from `scan.rs`: `strips_delimiters` (the four assertions there, plus `# x` with `Delims::hash()`); `scan_tree_ignores_strings` (Rust grammar as a dev-dependency: `let s = "// not";` yields no comment); `scan_tree_code_lines_and_trailing` (comment at line 4 after code has `start_col` 10, `code_col(4) == Some(0)`); `byte_order_mark_is_the_callers_job` (documents that the helper does not strip a BOM; `dc` does).
- [ ] **Step 2:** `cargo test -p dc-scan` fails, then implement by moving the code. Add `tree-sitter` as a dependency; `tree-sitter-rust` as dev-dependency.
- [ ] **Step 3:** `cargo test -p dc-scan` passes; `dc lint cli` is clean. Commit `chore(build): add the dc-scan helper crate`.

### Task 3: The four extracted delegates and the fixture harness

**Files:**
- Create: `cli/delegates/dc-go/`, `dc-rust/`, `dc-typescript/`, `dc-markdown/` (each `Cargo.toml`, `src/main.rs`); `cli/tests/delegates.rs`
- Modify: `cli/crates/dc-scan/src/lib.rs` is not changed; Markdown's own scanner lives in `dc-markdown/src/main.rs` (moved from `scan_markdown`, `collect_html`)

**Interfaces:**
- Consumes: `dc_protocol::run`, `dc_scan::{scan_tree, Delims}`.
- Produces: binaries `dc-go`, `dc-rust`, `dc-typescript`, `dc-markdown`, each a one-call `main` (`dc_protocol::run("rust", env!("CARGO_PKG_VERSION"), |_file, text| dc_scan::scan_tree(&tree_sitter_rust::LANGUAGE.into(), &Delims::slashes(), text))`). TypeScript picks `LANGUAGE_TSX` when the filename ends in `.tsx` (case-insensitive). Markdown uses `Delims { line: vec![], block: vec![("<!--","-->")] }`. In `cli/tests/delegates.rs`: `fn delegate_bin(name: &str) -> PathBuf` (the directory of `env!("CARGO_BIN_EXE_dc")` joined with `dc-<name>[.exe]`; panics with "run `cargo build --workspace` first" if absent) and `fn ask(name: &str, filename: &str, text: &str) -> Scan` (spawns `serve`, reads the hello, sends one request, closes stdin).

- [ ] **Step 1: Tests** (`cli/tests/delegates.rs`, table-driven: `(delegate, filename, source, expected comment texts, expected code lines)`): the moved `scan.rs` cases: Go string ignored (`package main\nvar s = "// <dc 1/>"\n// <dc 2/>\n` gives `["<dc 2/>"]`); Go code lines and trailing comment (`start_col == 10`); Rust `// <dc 1>`, `/* <dc 2/> */`, `/// <dc 3/>`; TypeScript `.ts`, and a `.tsx` case with JSX that only the TSX grammar parses (`parseErrors == false`); Markdown comments, fenced code ignored, inline trailing comment at `start_col == 10`. Add `crlf_matches_lf` (CRLF input gives the same `startLine` and `startCol` as LF input, for every delegate). Add `hello_and_protocol_flag` for every delegate (`--protocol` prints the hello line).
- [ ] **Step 2:** `cd cli && cargo build --workspace && cargo test --test delegates` fails (no delegates), then implement the four crates.
- [ ] **Step 3:** Passes. Commit `feat(cli): add the go, rust, typescript and markdown delegates`.

### Task 4: The language registry

**Files:**
- Create: `cli/data/languages.yaml`, `cli/src/registry.rs`
- Modify: `cli/src/lib.rs` (`pub mod registry;`), `cli/src/lang.rs` (keep only `is_sidecar_name` here; leave the rest until Task 6)

**Interfaces:**
- Produces: `pub struct Registry`; `Registry::embedded() -> Registry` (parses `languages.yaml` via `include_str!`); `Registry::layered(&self, over: Registry) -> Registry` (override replaces same-named languages and replaces `prefer` entries); `Registry::detect(&self, file_name: &str, first_line: impl FnOnce() -> Option<String>) -> Detect`; `pub enum Detect { Language(String), Ambiguous(Vec<String>), Unknown }`; `Registry::by_language_id(&self, id: &str) -> Option<String>`; `Registry::has_language(&self, name: &str) -> bool`; `Registry::names(&self) -> Vec<String>`; `pub fn load_override(from_dir: &Path) -> Result<Option<Registry>, String>` which looks for `.dc-languages.yaml` in `from_dir` and then each parent, stopping at the first file found or at a directory containing `.git`. Endings match case-insensitively against the end of the file name; a file name that is only an extension, like `.h`, matches. The shebang rule applies only to names with no `.`: first line `#!` then the last path component of the interpreter, or the token after `env`, equal to a listed shebang.

- [ ] **Step 1: Tests** (`#[cfg(test)]` in `registry.rs`): `detects_every_default_ending` (each ending in Global Constraints resolves to its language); `h_prefers_cpp`; `override_prefers_c_for_h`; `uppercase_ending_matches` (`FOO.RS`, `X.H`); `uppercase_h_with_two_claimants_and_no_prefer_is_ambiguous` (override removes `prefer`); `makefile_without_shebang_is_unknown`; `extensionless_bash_shebang_is_shell` (`#!/usr/bin/env bash`, `#!/bin/sh`); `extensionless_python_shebang_is_unknown` (python is not in shell's list); `by_language_id` for every id in Global Constraints and `None` for `plaintext`; `override_replaces_same_named_language`; `bad_yaml_is_an_error_naming_the_file`; `load_override_walks_up_and_stops_at_git`.
- [ ] **Step 2:** Fail, then implement with `serde_yaml_ng`.
- [ ] **Step 3:** Pass. Commit `feat(cli): add the language registry`.

### Task 5: The delegate client

**Files:**
- Create: `cli/src/delegate.rs`, `cli/crates/dc-fake-delegate/` (`Cargo.toml`, `src/main.rs`), `cli/tests/delegate_client.rs`
- Modify: `cli/src/lib.rs` (`pub mod delegate;`)

**Interfaces:**
- Consumes: `dc_protocol::{Hello, Request, Response, Scan, PROTOCOL}`.
- Produces: `pub struct DelegateConfig { pub dirs: Vec<PathBuf>, pub timeout: Duration }` with `DelegateConfig::from_env(flag_dir: Option<PathBuf>) -> DelegateConfig` (order: flag, `DC_DELEGATE_DIR`, then none; PATH is searched when `dirs` is exhausted); `pub struct Delegates` (a pool: one live session per language for the lifetime of the value) with `Delegates::new(cfg: DelegateConfig) -> Delegates` and `fn scan(&mut self, language: &str, filename: &str, text: &str) -> Result<Scan, DelegateError>`; `pub enum DelegateError { Missing { language: String }, Failed { language: String, why: String } }`; `pub fn find(name: &str, cfg: &DelegateConfig) -> Option<PathBuf>`. The pool starts the process on first use, reads and checks the hello (protocol must equal `PROTOCOL`, else `Failed`; a differing `version` is allowed), writes requests from the calling thread while a reader thread forwards reply lines through a channel read with `recv_timeout`; on timeout, EOF, bad JSON, wrong id or an `error` reply it kills the child, marks the language failed for the rest of the run and returns `Failed`. Dropping the pool closes stdin and waits.
- The fake delegate reads `FAKE_MODE`: `ok` (answers every request with one comment `ok` on line 1), `garbage`, `hang`, `exit-early` (exits after the hello), `error-reply`, `bad-protocol` (hello protocol 99), `count` (appends a line to the file named by `FAKE_COUNT_FILE` on start, then behaves as `ok`).

- [ ] **Step 1: Tests** in `cli/tests/delegate_client.rs`, each building a `DelegateConfig` that points `dirs` at the target directory and renaming or copying `dc-fake-delegate` to `dc-fake` in a temp directory: `ok_round_trip`; `missing_delegate_is_missing` (empty dirs, empty PATH); `bad_protocol_is_failed_and_names_both_numbers`; `garbage_is_failed`; `hang_times_out` (`timeout` 300 ms, returns within 2 s, child killed); `exit_early_is_failed`; `error_reply_is_failed_with_the_message`; `one_process_for_many_files` (200 scans, `FAKE_COUNT_FILE` has one line); `large_input_does_not_deadlock` (a 3 MB text); `failed_language_stays_failed_without_respawn`; `directory_with_spaces_and_non_ascii` (`dirs` = `tmp/dé lé gates`); on Windows `exe_suffix_is_found` (`cfg(windows)`).
- [ ] **Step 2:** Fail, implement, pass. `cargo clippy --workspace --all-targets -- -D warnings` clean.
- [ ] **Step 3:** Commit `feat(cli): add the delegate client and a fake delegate for tests`.

### Task 6: Cutover: scanning through delegates

**Files:**
- Modify: `cli/src/scan.rs`, `cli/src/lint.rs`, `cli/src/show.rs`, `cli/src/doc.rs` (tests only), `cli/src/lang.rs`, `cli/src/main.rs` (usage text only here), `cli/Cargo.toml` (remove every `tree-sitter*` dependency), `cli/tests/cli.rs`, `cli/tests/fixtures/**`, `.pre-commit-config.yaml`, `docs/specification.md` (exit codes table and CLI section)
- Create: `cli/build.rs`, fixtures under `cli/tests/fixtures/delegates/` (see below)
- Delete: `cli/data/fallback.txt`; the moved code from `scan.rs` and its sidecar entries (they now live in `dc-scan`)

**Interfaces:**
- Consumes: `Registry` (Task 4), `Delegates` and `DelegateError` (Task 5).
- Produces: `pub use dc_protocol::{Comment, Scan};` in `scan.rs`; `pub fn scan(ctx: &mut Ctx, path: &Path, src: &str, lang: Option<&str>) -> Result<Scan, ScanError>`, where `pub struct Ctx { pub registry: Registry, pub delegates: Delegates }` and `ScanError::{ Unsupported, Ambiguous(Vec<String>), Delegate(DelegateError) }` (the old `Grammar` variant goes). `scan` strips the BOM, picks the language (`lang` first, otherwise `registry.detect`, giving `first_line` from `src`), then calls `delegates.scan`. `pub struct DelegateInfo { pub name: String, pub language: String, pub version: String, pub asset: String, pub url: String }` and `fn missing_info(language: &str) -> DelegateInfo` use `env!("DC_TARGET")` and `env!("CARGO_PKG_VERSION")`. `Finding` gains `pub delegate: Option<DelegateInfo>`; `render_json` adds a `delegate` object to a diagnostic when present; the text renderer prints the message and, for `missing-delegate`, a line `install: <url>`. `show` returns an error value that carries the same info; `main` prints it as stdout JSON `{"schemaVersion":1,"error":{"code":"missing-delegate","message":"...","delegate":{...}}}` (or `delegate-failed` without the `delegate` object) and the message to stderr, exit 2.

- [ ] **Step 1: Tests**, in `cli/tests/cli.rs` unless noted. Harness: a `dc()` helper sets `DC_DELEGATE_DIR` to the directory of `CARGO_BIN_EXE_dc`. Keep every existing end-to-end test passing unchanged. Add: `lint_without_delegate_reports_missing_per_file_and_exits_2` (fixture `delegates/two-rust-files`, `DC_DELEGATE_DIR` pointing at an empty directory and `PATH` cleared; JSON has two `missing-delegate` diagnostics, each with a `delegate.asset` ending in the `DC_TARGET` triple, summary errors 2, exit 2, and other files still checked); `show_without_delegate_exits_2_with_json_error`; `show_with_a_crashing_delegate_is_delegate_failed` (uses the fake delegate renamed to `dc-rust`, `FAKE_MODE=exit-early`); `bom_and_crlf_give_the_same_columns` (a Rust file with BOM and CRLF versus plain: identical `show` and `lint` output); `unsupported_extension_keeps_phrase` (`show a.json:1` stderr contains `unsupported file type`); `tree_walk_skips_unknown_endings_silently`; `explicit_unknown_ending_warns_unsupported`. Unit tests in `scan.rs` for `missing_info` (asset `dc-rust-<target>` and `.exe` iff the triple contains `windows`). Remove the fallback tests (`fallback_python`, any `fallback-scan` expectation) and the `Lang`-based unit tests, now covered in Task 3.
- [ ] **Step 2:** `cd cli && cargo build --workspace && cargo test --workspace` fails (compile errors first), then implement. `OPERATIONAL` gains `"missing-delegate"` and `"delegate-failed"`. `lint` skips non-explicit files whose `detect` is `Unknown` without reading them (as the old `is_supported` check did); `Ambiguous` files get an `unsupported` warning only when explicit.
- [ ] **Step 3: Dogfood.** `.pre-commit-config.yaml` dc-lint entry becomes a shell command that runs `cargo build --workspace --manifest-path cli/Cargo.toml` then `DC_DELEGATE_DIR=cli/target/debug cargo run -q --manifest-path cli/Cargo.toml -- lint cli`. `ci.yml`: confirm the same via `mise run check`; fix any path that assumed one crate. Move sidecar entries so `dc lint cli` is clean.
- [ ] **Step 4: Spec.** Update the exit-code line (2 now also covers delegate problems) and the CLI usage text; Tasks 11 to 12 rewrite the rest of the spec.
- [ ] **Step 5:** `mise run check` passes (the extension tests will still pass because they only need delegates for the file types they use; if one does not, set `DC_DELEGATE_DIR` in `mise.toml` `[env]` to `cli/target/debug`). Commit `feat!: scan comments through language delegates, drop the fallback table`.

### Task 7: CLI options and the project override

**Files:**
- Modify: `cli/src/main.rs`, `cli/src/lint.rs`, `cli/src/show.rs`, `cli/tests/cli.rs`

**Interfaces:**
- Consumes: `load_override`, `Registry::layered`, `by_language_id`, `has_language`, `DelegateConfig::from_env`.
- Produces: options `--lang <name>`, `--language-id <id>` (show and `lint --stdin-filename` only) and `--delegate-dir <dir>` (show and lint). `--lang` names a registry language; an unknown name is a usage error listing `Registry::names()`. `--language-id` maps through `by_language_id` and silently falls back to the ending when the id is unknown; `--lang` wins over `--language-id`. Either combined with lint paths is a usage error (`--lang cannot be combined with paths`). The override file is loaded from the directory of the target file (`show`) or of each linted file, cached per directory. USAGE text lists the options and the exit-code change.

- [ ] **Step 1: Tests:** `lang_flag_forces_the_delegate` (`show --lang rust x.txt:1` scans `x.txt` with `dc-rust`); `unknown_lang_is_a_usage_error_listing_names`; `lang_with_paths_is_a_usage_error`; `language_id_cpp_for_h` and `language_id_unknown_falls_back_to_ending`; `override_file_moves_h_to_c` (fixture dir with `.dc-languages.yaml` of `prefer: {.h: c}`; with only the C delegate present, `show a.h:1` works); `delegate_dir_flag_beats_env`; `ambiguous_ending_without_prefer_is_unsupported_not_guessed`.
- [ ] **Step 2:** Fail, implement, pass; `mise run check`. Commit `feat(cli): add --lang, --language-id, --delegate-dir and the project language override`.

### Task 8: The five new delegates

**Files:**
- Create: `cli/delegates/dc-javascript/`, `dc-python/`, `dc-c/`, `dc-cpp/`, `dc-shell/`
- Modify: `cli/data/languages.yaml` (already lists them from Task 4; verify), `cli/tests/delegates.rs`, `cli/crates/dc-scan` only if a grammar needs a new node kind name

**Interfaces:**
- Same shape as Task 3. Grammars: `tree-sitter-javascript` (also `.jsx`), `tree-sitter-python` (`Delims::hash()`), `tree-sitter-c` and `tree-sitter-cpp` (`Delims::slashes()`), `tree-sitter-bash` (`Delims::hash()`). Pin crate versions compatible with `tree-sitter` 0.27. `dc-shell` ignores shebang detection (that is `dc`'s job); a shebang line itself is a comment node and is reported as a comment.

- [ ] **Step 1: Tests** (rows in the `delegates.rs` table, each with a comment, trailing comment, a string that looks like a comment, and one syntax-error file expecting `parseErrors == true` with comments still read): JavaScript `.js` and `.jsx`; Python (`# <dc a>` anchors, a docstring containing `# <dc b/>` that must not be a comment); C `.c` and `.h`; C++ `.cpp` and `.h` containing `class` used as a C++ keyword; Shell (`#` in a quoted string and in `$#` are not comments; a shebang first line).
- [ ] **Step 2:** Fail, implement, pass. `mise run check`. Commit `feat(cli): add the javascript, python, c, cpp and shell delegates`.

### Task 9: Release pipeline and install scripts

**Files:**
- Modify: `scripts/build-release.sh`, `scripts/dist.sh`, `.github/workflows/release.yml`, `.github/workflows/ci.yml`, `scripts/install.sh`, `scripts/install.ps1`, `mise.toml`
- Create: `scripts/smoke-delegates.sh`

**Interfaces:**
- Produces: `build-release.sh` builds the whole workspace release (`cargo build --release --workspace --exclude dc-fake-delegate`) and UPX-packs `dc` plus every `cli/delegates/*` binary under the same rules as today. `dist.sh` copies each to `dist/<name>-<target>[.exe]` (names: `dc` and `dc-<language>`) with its `.sha256` and `.size`, as it does for `dc`. `install.sh [version] [delegate...]` and `install.ps1 -Version <v> -Delegate <names>` install the named delegates (and not `dc`) into the same directory, checking each against `SHA256SUMS` as the script already does for `dc`. `smoke-delegates.sh <dist-dir>` runs `dc show` on a fixture for every delegate using `DC_DELEGATE_DIR=<dist-dir copy>` renamed to plain `dc-<name>`.

- [ ] **Step 1: Tests:** a bash test in `scripts/` run by `mise run check`'s `test` step is not available, so verify by running: `mise run build:release && mise run dist` locally lists `dc` and nine delegates in `dist/`; `bash scripts/smoke-delegates.sh dist` exits 0 and prints one line per delegate. `scripts/check-versions.sh` passes. For the install scripts, add a `--dry-run` printing the asset names it would fetch, and check the nine names and the `.exe` form (PowerShell).
- [ ] **Step 2:** Update `release.yml`: the `Collect` step already covers `dist/*`; add a `Smoke test the delegates` step after `mise run dist` (run `scripts/smoke-delegates.sh dist`); extend the size table notes (it already reads every `.size`). Update `ci.yml` for the workspace build if it names paths.
- [ ] **Step 3:** Run the release workflow's `build` job logic on this branch via `workflow_dispatch` if the workflow supports it; otherwise run the three scripts on the host and say plainly that CI was not run. Commit `chore(ci): build, pack and publish the delegates with the release`.

### Task 10: VS Code extension

**Files:**
- Modify: `extension/src/dc.ts`, `extension/src/service.ts`, `extension/src/extension.ts`, `extension/src/diagnostics.ts`, `extension/package.json`, `extension/test/dc.test.ts`
- Create: `extension/src/delegates.ts`, `extension/src/delegateUi.ts`, `extension/test/delegates.test.ts`

**Interfaces:**
- `dc.ts`: `export interface DelegateInfo { name: string; language: string; version: string; asset: string; url: string }`; `Diagnostic` gains `delegate?: DelegateInfo`; `export class MissingDelegateError extends DcError` with `info: DelegateInfo`; `RunOptions` gains `env?: Record<string, string>`; `Options` gains `env?`, `languageId?: string`, `lang?: string`. `show` and `lintBuffer` add `--lang <lang>` or `--language-id <id>` to the arguments and treat exit 2 with a JSON `error.code === "missing-delegate"` on stdout (show) or a `missing-delegate` diagnostic (lint) as `MissingDelegateError`; `delegate-failed` becomes a `DcError("failed", ...)` carrying dc's message.
- `delegates.ts` (no `vscode` import): `assetUrls(info: DelegateInfo): { asset: string; sums: string }` (`sums` is the release's `SHA256SUMS`, same directory as `info.url`); `expectedSha256(sums: string, asset: string): string | undefined` (accepts a leading `*` before the name); `verify(bytes: Uint8Array, expected: string): boolean`; `storageDir(globalStorage: string, version: string): string`; `class PromptState { shouldOffer(language: string): boolean; declined(language: string): void; never(language: string): void; neverList(): string[] }` (session decline plus a persisted never-list injected through `get/set` callbacks); `async function download(info: DelegateInfo, dir: string, fetcher: typeof fetch, fs: Pick<typeof import("node:fs/promises"), "mkdir"|"writeFile"|"rm"|"chmod">): Promise<string>` that fetches both files, verifies, writes `dir/dc-<name>[.exe]`, sets mode 0o755, and on mismatch deletes the file and throws `DcError("failed", "checksum mismatch for <asset>")`. A development build (`info.version` contains `-` or the fetch answers 404) rejects with a `DcError("failed", ...)` that `delegateUi.ts` turns into manual instructions.
- `delegateUi.ts`: `offer(info, ctx)` shows `Comments in <language> files need <name>. Download it from release v<version>?` with `Download`, `Not now`, `Don't ask again`; on Download runs `download` under `vscode.window.withProgress`, then calls `service.invalidate()` and refreshes diagnostics. `Service.options()` adds `env: { DC_DELEGATE_DIR: storageDir(...) }`, `languageId` from the document (except `.h` files, which pass `lang: dc.headerLanguage`), and a `timeoutMs` of 15000 for calls (the default 5000 stays for nothing else). New setting `dc.headerLanguage` (`"cpp"` default, enum `["cpp","c"]`).

- [ ] **Step 1: Tests** (`delegates.test.ts` and `dc.test.ts`, Node runner, recorded `dc` output in `extension/test/recorded/`): `assetUrls_derives_sums_beside_the_asset`; `expectedSha256_finds_the_line_and_handles_a_star`; `verify_rejects_a_flipped_byte`; `download_writes_and_chmods_on_a_match` (fake fetcher and fs); `download_deletes_and_throws_on_a_mismatch`; `download_for_a_dev_version_throws_without_fetching`; `promptstate_declined_is_not_repeated_in_session`; `promptstate_never_persists`; `show_parses_missing_delegate_json_into_the_error`; `lintBuffer_collects_the_delegate_from_a_diagnostic`; `args_include_language_id_or_lang`; `exit_2_without_a_delegate_object_is_still_a_failure`. Keep every existing test passing.
- [ ] **Step 2:** `mise run ext:test` fails, then implement. In `service.showAt`, `MissingDelegateError` is caught, passed to `offer`, and the call returns an empty result (as it does for unsupported types) so hover and panel stay quiet. Diagnostics treat a `missing-delegate` diagnostic the same way and do not publish it as a squiggle.
- [ ] **Step 3:** `mise run check` passes. Commit `feat(extension): offer to download a missing language delegate`.

### Task 11: Agent skill

**Files:**
- Modify: `skills/directors-comments/SKILL.md`, `docs/skill-scenarios/README.md`, `cli/tests/skill.rs` (only if the scenario list is hard-coded)
- Create: `skills/directors-comments/references/delegates.md`, `docs/skill-scenarios/missing-delegate/{before/,after/,expect.txt}`

**Interfaces:**
- The new scenario's `before/` has a Rust file with anchors and its sidecar; the delegate is absent from the environment the scenario describes. `expect.txt` is checked by `skill.rs` like the others: it lists strings the agent's final report must contain (`dc-rust`, `missing`, `ask`) and files that must be unchanged. `SKILL.md` gains at most 600 bytes: when `dc` reports `missing-delegate` (exit 2, `delegate` object in the output), stop treating the file as uncommented, tell the user which delegate is missing, ask before installing, and follow `references/delegates.md`. `references/delegates.md`: the install recipe `curl -fsSL https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.sh | sh -s -- v<dc --version> <language>` (PowerShell equivalent), checksum is verified by the script, then rerun the failed command; on "no", carry on without comments for that language and say so; never edit sidecars for files whose delegate is missing.

- [ ] **Step 1: Tests:** extend `skill.rs` expectations so `scenarios_are_complete` and `scenario_starting_points_are_lint_clean` accept the new scenario (its `before/` is lint-clean when the rust delegate is present); `skill_md_stays_within_budget` still passes (< 6,000 bytes, verified by running it). Add `skill_mentions_missing_delegate` (SKILL.md contains `missing-delegate` and `references/delegates.md`).
- [ ] **Step 2:** Fail, implement, pass. Commit `feat(skill): detect a missing delegate, ask, and install with consent`.

### Task 12: Documentation and final verification

**Files:**
- Modify: `docs/specification.md` (Recognizing comments, Bundled grammars, fallback table text, Later work bullets, CLI options, Open questions), `CLAUDE.md` (architecture and commands), `README.md` and `extension/README.md` (install steps, delegates, `dc.headerLanguage`), `docs/releasing.md` (delegate assets), `docs/milestones.md`, `docs/milestones/m5-everything-else.md` (mark the delegate part done with an outcome), `docs/milestones/m1-format-and-cli.md` (a note, not a rewrite)

- [ ] **Step 1:** Search for stale terms and fix each hit: `fallback`, `fallback.txt`, `bundled grammar`, `no grammar`. Run `grep -rniE "fallback|bundled grammar" docs CLAUDE.md README.md skills extension cli --include=*.md --include=*.rs --include=*.ts --include=*.yaml` and review the output.
- [ ] **Step 2: Verification, with real output reported:** `mise run check`; `mise run build:release && mise run dist` and compare `dc` sizes against the v0.3.0 figures (Linux 642,784, Windows 540,672, macOS 5,525,488 bytes); `scripts/smoke-delegates.sh dist`; `dc lint cli` clean with the delegates on `DC_DELEGATE_DIR`; the skill scenario checker; and a manual Windows pass: install the extension from a locally packaged VSIX, open a Go file with no delegate installed, accept the prompt, and see the hover.
- [ ] **Step 3:** Open a draft PR titled `feat!: language delegates`. Report anything not verified (for instance the CI release run) plainly.
- [ ] **Step 4:** Commit `chore(docs): describe language delegates`.

---

## Self-review notes

- **Spec coverage:** goals (core without grammars: Tasks 6; nine delegates: 3, 8; assets: 9; registry: 4; popup: 10), protocol (1, 5), discovery and missing delegate (5, 6, 7), `--lang` and override (7), skill (11), documentation (12), all acceptance criteria 1 to 7 (checked in Tasks 6, 8, 9, 10, 11, 12).
- **One deliberate refinement of the spec:** the extension passes `--language-id` and lets `dc` map it, because the registry lives in the CLI and the repository rule is that rules live only there. `.h` files use `--lang` from `dc.headerLanguage`, because VS Code's own language id for a header does not follow the C++ default.
- **Checksums:** published in the existing combined `SHA256SUMS`, not per-asset files.
- **Override file:** `.dc-languages.yaml`, nearest wins, search stops at `.git`; no merging across directories (my call, the spec left it to the builder).
