# Language delegates: design

Status: draft for approval. Part one of [M5](../../milestones/m5-everything-else.md). The Marketplace and Open VSX
publishing is a separate, later design.

## Intent

`dc` bundles four tree-sitter grammars and a table of fallback comment delimiters. Every new language means a bigger core
binary and a new `dc` release. The author wants the core to stay small and language support to grow independently, so
language work moves into separate `dc-<name>` executables, called delegates. This is the "Language delegates" item in the
spec's [Later work](../../specification.md#later-work), and the author has chosen to do it fully at once ("rip off the
band-aid"): the core keeps **no** grammar and **no** fallback table.

## Goals

- The core `dc` binary has no tree-sitter dependency and no knowledge of any language's comment syntax. It keeps the anchor,
  sidecar, resolution, `show` and `lint` rules.
- Delegates ship for the nine languages in the spec's
  [Bundled grammars](../../specification.md#bundled-grammars-mvp) table: Go, Rust, JavaScript, TypeScript (including TSX),
  Python, C, C++, Shell and Markdown. Four are an extraction of today's grammars (Go, Rust, TypeScript, Markdown) and five
  are new (JavaScript, Python, C, C++, Shell).
- Delegates are built in CI beside `dc` and published as per-platform assets on the same GitHub release (Linux x86-64,
  macOS ARM64, Windows x86-64, as today), with checksums.
- A single YAML language registry says which delegate handles which file endings.
- In VS Code, a file whose delegate is missing triggers a prompt to download that delegate from the matching GitHub release.
- Behaviour for the four extracted languages is unchanged when their delegates are installed.

## Non-goals

- Publishing to the VS Code Marketplace or Open VSX, and separate per-language VSIX packages. Both are the next phase.
- A package-manager install of `dc` or delegates (Homebrew, winget, Chocolatey).
- Languages beyond the nine, and delegates for the roughly 45 other extensions the fallback table covered (Java, Ruby,
  YAML, HTML and so on). They become unsupported until someone writes a delegate. This is an accepted regression.
- Auto-downloading from the CLI. The core has no HTTP client. Downloading is the extension's job, and CLI users install
  delegates by hand from the release.
- New platforms.

## Anti-goals

- **Guessing a language.** A file whose ending is not in the registry stays unsupported. The rule "tools must not guess"
  from the spec still holds.
- **Silent version skew.** A delegate built for a different protocol must be refused with a clear error, not used.
- **Silent downgrade.** A missing delegate must never make `dc` quietly treat a file as having no comments.

## Constraints

- Anchors, sidecars, resolution, exit codes and the sidecar JSON schemas keep working. `FORMAT_VERSION` is a format
  version, and this change does not alter the sidecar format.
- Existing size-oriented release profile (`opt-level="z"`, LTO, `panic="abort"`, `strip`), UPX on Linux and Windows.
- Rust toolchain and other tools stay pinned in `mise.toml`. Tests and CI go through mise tasks. A C compiler is needed for
  the grammars.
- One version for everything: delegates release in lockstep with `dc` under the one commitizen version.
- The VSIX still bundles only `dc`. Delegates are not in the VSIX.

## Approaches considered

How `dc` talks to a delegate:

1. **One process per file.** Simple, but `dc lint` over a large tree spawns thousands of processes, which is slow on
   Windows.
2. **One persistent process per language per `dc` run, newline-delimited JSON over stdio.** More protocol, but the spawn
   cost does not grow with the number of files. **Chosen by the author.**
3. **A dynamic library loaded in-process.** Avoids spawning, but ABI and per-platform loading make it a poor fit. Rejected.

How delegates are found and installed was settled by the author's decisions: a delegate directory first, then `PATH`; the
VS Code extension downloads delegates from the release into its own storage on request. Separate delegate VSIXs were
considered and postponed to the Marketplace phase, since they only work well once published there.

## Design

### Language registry

A YAML file, `languages.yaml`, embedded in the `dc` binary so it always matches the release. The key is the language name,
which is also the delegate suffix (`rust` means `dc-rust`).

```yaml
rust:
  extensions: [.rs]
  language_ids: [rust]          # VS Code language ids
typescript:
  extensions: [.ts, .mts, .cts, .tsx]
  language_ids: [typescript, typescriptreact]
c:
  extensions: [.c, .h]
  language_ids: [c]
cpp:
  extensions: [.cc, .cpp, .cxx, .hh, .hpp, .hxx, .h]
  language_ids: [cpp]
shell:
  extensions: [.sh, .bash]
  language_ids: [shellscript]
  shebangs: [sh, bash]          # extensionless file whose first line is a matching shebang
prefer:
  .h: cpp                       # an ending claimed by several languages needs a preference
```

Listed extensions are matched case-insensitively against the end of the file name. A project may supply an override file
with the same shape. Its entries replace registry entries for the same language, and its `prefer` entries replace the
default preference. This also covers the old backlog item "project-level override of the language mapping".

### Choosing a language

In order: an explicit `--lang <name>` flag; the project override and registry by file ending (applying `prefer` when
several languages claim it); the shebang rule for extensionless files; otherwise unsupported. The VS Code extension passes
`--lang` derived from the document's `languageId` when the registry knows that id, so the editor's own association settles
`.h`, extensionless files and scripts. A setting, `dc.headerLanguage` (`cpp` by default, or `c`), sets the `.h` preference
for the extension.

### Protocol (version 1)

`dc-<name> serve` starts a session. Messages are single-line JSON objects on stdin and stdout, UTF-8, one per line. The
delegate writes nothing else to stdout. Diagnostics go to stderr.

- On start, the delegate writes `{"hello": {"protocol": 1, "name": "rust", "version": "0.3.0"}}`. `dc` refuses a delegate
  whose protocol number it does not implement. It does not warn when the version differs from its own: the contract is
  the protocol number, and delegates are released in lockstep with `dc`.
- `dc` sends `{"id": 7, "filename": "src/main.rs", "text": "..."}`. The filename lets a delegate choose a variant
  (`.tsx` versus `.ts`, JavaScript versus JSX). `text` is the source with no byte order mark handling required of the
  delegate beyond what `dc` already does.
- The delegate answers `{"id": 7, "scan": {"comments": [...], "firstCodeCol": [...], "parseErrors": false}}`, where the
  fields carry what `Scan` holds today (comment start line, byte column, character column, end line and text, plus the
  first code column per line). Failure is `{"id": 7, "error": "message"}`. Ids let a delegate answer in any order, though a
  single-threaded delegate answers in order.
- `dc` closes the delegate's stdin when it is done. The delegate exits.

`dc-<name> --protocol` prints the hello object and exits, so a delegate can be probed without a session.

### Discovery and a missing delegate

`dc` looks for `dc-<name>[.exe]` in the directories listed in `DC_DELEGATE_DIR` (a path list) or the `--delegate-dir` flag,
then on `PATH`. When the language is known but no delegate is found, `dc` reports it as a distinct, structured condition
that names the delegate, the version it wants and the expected release asset, and prints human instructions. It must not
treat the file as comment-free. How this appears in the JSON output and in exit codes is for the builder, within the rule
that the extension can read it reliably.

### Repository layout

A Cargo workspace. `dc` stays at `cli/`. A small shared crate holds the protocol types and the tree-sitter scanning helpers
that live in `scan.rs` today (comment visiting, line index, comment construction), so that delegates do not duplicate them.
Each delegate is a small binary crate depending on that shared crate and its one grammar. The core depends on the protocol
types only. Exact crate names and directories are for the builder.

Language specifics:

- **Markdown** keeps its own path: the grammar yields HTML nodes, not comment nodes
  ([spec](../../specification.md#bundled-grammars-mvp)).
- **TypeScript** serves `.ts`, `.mts`, `.cts` and `.tsx` from one delegate, choosing the TSX grammar by filename.
- **JavaScript** serves `.js`, `.mjs`, `.cjs` and `.jsx`.
- **C and C++** are separate delegates with the same comment syntax. `.h` follows the preference above.
- **Shell** also serves extensionless files via the shebang rule, which `dc` evaluates, then passes `--lang shell`.
- **Python** comments are `#` only. Docstrings are not comments.

### Build and release

CI builds `dc` and every delegate for each of the three targets, packs them with UPX where `dc` is packed, and uploads them
as `dc-<name>-<target>[.exe]`, beside the existing `dc-<target>` assets. The checksums of all assets are published in
one combined `SHA256SUMS` file; there is no per-asset `.sha256` file. The size report lists every
binary. The release notes list the delegate assets. `scripts/dist.sh` and the release workflow change accordingly.

### VS Code extension

When `dc` reports a missing delegate, the extension shows a notification: "Comments in `<language>` files need
`dc-<name>`. Download it from release `v<version>`?" with Download, Not now and Don't ask again for this language. Download
fetches the asset for the running platform from the release that matches the extension's own version, verifies its sha256,
sets the executable bit, stores it under the extension's global storage (per version), and sets `DC_DELEGATE_DIR` for every
later `dc` call. The prompt is not repeated within a session for a language the user declined. The extension reads
`languageId`, and the `dc.headerLanguage` setting, and passes `--lang`.

### Agent skill

The skill (`skills/directors-comments/`) teaches agents to notice a missing delegate and offer to install it, and never to
carry on as if the file had no comments.

- **Detecting it.** When `dc show` or `dc lint` reports the missing-delegate finding (exit 2, with the delegate name, wanted
  version and asset), the agent stops treating that file as uncommented, and tells the user which delegate is missing and why
  it matters (comments in those files cannot be read, and anchors cannot be checked).
- **Asking.** The agent asks before installing anything. Installing downloads and runs a binary, so it is always the user's
  decision, and "no" means carrying on without comments for that language and saying so.
- **Installing.** On yes, the agent follows a short recipe in a reference file: download the asset for the platform from the
  release that matches `dc --version`, together with the release's `SHA256SUMS` file, verify the checksum, make it executable, put it in a
  directory on `PATH` (or in a directory named by `DC_DELEGATE_DIR`), and run the failed command again. If the checksum does
  not match, it stops and reports it. The finding carries the exact asset name and URL, so the agent does not construct them.
- **Size.** `cli/tests/skill.rs` fails if `SKILL.md` passes 6,000 bytes, and it is at 5,101. The skill itself gets a few
  lines (detect, ask, point to the reference). The recipe goes in a new reference file that is read on demand.
- **Scenario.** A new scripted scenario under `docs/skill-scenarios/` has a fixture file whose delegate is absent, and
  expects the agent to report the missing delegate and ask, and not to edit the sidecar or conclude "no comments".

### Documentation

Update the spec (Recognizing comments, the bundled-grammars section, the fallback table and the later-work bullet), the M5
milestone, `CLAUDE.md` (the architecture list names the fallback), the README install steps, the agent skill text where it
mentions the fallback or unsupported languages (see Agent skill above), and `docs/releasing.md`.

## Tests

- Protocol tests with a fake delegate: hello, a version mismatch, an error response, a delegate that exits early, and a
  delegate that never answers.
- Every existing end-to-end test and fixture for the four extracted languages passes with delegates present. The test
  harness builds the workspace and sets `DC_DELEGATE_DIR`.
- Each new delegate has fixtures with comments, code lines and a syntax error.
- Registry tests: `.h` resolves to C++, switching the preference resolves it to C, the shebang rule, an unknown ending is
  unsupported, an override file wins.
- The missing-delegate condition is covered in the CLI tests and, with a mocked download, in the extension tests.
- The release workflow runs on a branch against all three targets, and a smoke test installs a delegate from the produced
  assets.

## Acceptance criteria

1. `dc` builds with no tree-sitter dependency, and its binary is smaller than the current one on every platform.
2. With all delegates installed, `dc show` and `dc lint` give the same output as before on the existing fixtures for Go,
   Rust, TypeScript and Markdown.
3. Fixtures for JavaScript, Python, C, C++ and Shell pass.
4. With a delegate missing, `dc` says which one, which version and where to get it, and never reports the file as
   comment-free. A protocol mismatch is refused with a clear error.
5. A tagged release carries `dc` and all nine delegates for all three platforms, each with a checksum, and the extension
   downloads and verifies one on demand.
6. The spec, `CLAUDE.md`, the milestone doc and the skill no longer describe the fallback table or bundled grammars.
7. The skill detects a missing delegate, asks before installing, and gives a verified install recipe. It stays under the size
   limit, and the new scenario and its checker are tested.

## Left to the builder

Crate names and directories; the override file's exact name and discovery rules; whether the protocol allows batching
several files in one message; how checksums are published; delegate timeouts and restart details, within the failure rule
below.

## Decisions from review (the author's reviewer asked; these are my calls)

- **Missing delegate in a multi-file `dc lint`.** The run keeps going. Each affected file gets one "not checked" finding
  that names the delegate, like today's finding for unsupported files, and the run exits 2 ("a file could not be checked").
  `dc show` on such a file fails with exit 2 and the same structured message. In JSON the condition is an entry in the
  existing findings list with its own code, plus the delegate name and wanted version, so the extension needs no new
  top-level field. The extension must treat it as a result, not a thrown error, and the JSON schemas and the spec's
  exit-code table are updated.
- **`--lang`.** It applies to a single file: `dc show`, and `dc lint --stdin-filename`. Combining it with path arguments is
  a usage error (exit 2). In a tree walk, extensionless files are only opened (first line only) to test the shebang rule if
  no registry ending matches, and are otherwise skipped as unsupported.
- **Scan payload.** Copy today's `Scan` serialization (comment start line, byte column, character column, end line and
  text, per-line first code column, and `parseErrors`) with the same names `dc` already uses in JSON. The delegate
  computes both columns. `dc` strips the byte order mark before sending text. The `fallback` flag and the `fallback-scan`
  finding go away, because there is no fallback.
- **Size criterion.** Measured on the release assets as they are published (stripped, and UPX-packed where `dc` is). `dc`
  may keep `serde`, `serde_json` and `serde_yaml_ng`, so the registry is parsed at run time.
- **Delegate failure.** A delegate that crashes, hangs past a timeout or answers with an error is the same condition as a
  missing one for that file: reported, exit 2, never comment-free. The extension's 5 second timeout applies per `dc` call,
  so the builder raises it for calls that start a delegate, and measures a cold start on Windows with UPX.
- **Which version to download.** The version `dc --version` reports wins, whether `dc` is bundled or set through `dc.path`.
  A development build has no release to download from, so the prompt then shows manual instructions instead of Download.
- **Versioning in the workspace.** One `workspace.package.version`, which the commitizen bump updates, and `mise run
  version:check` verifies every crate. Tests build the whole workspace, which needs the same C compiler as today.

## Other calls

- The registry is embedded, with a project override file, and a project override replaces the "mapping override" backlog
  item.
- Lockstep versioning, with a separate protocol number.
- `--lang` is the explicit override, and the extension derives it from `languageId`.
- The popup offers "Don't ask again" per language.
