# Director's Comments — Specification

**Status:** Format v1 (MVP scope). The format was frozen in [milestone 1](milestones/m1-format-and-cli.md).

## Pitch

Code needs two things that pull in opposite directions. To be understood, it needs rich explanation: why a decision was
made, what a block really does, how the pieces fit together. To be read, it needs to be short and uncluttered. Long
comments bury the code they describe, so developers trim them, and the knowledge is lost. AI agents face the same
trade-off in another form: every line of commentary they read costs context, so a well-commented file is an expensive
one.

Director's Comments resolve this the way a DVD resolves it: with an optional track alongside the main feature. The code
carries only tiny anchors, such as `<dc 0>` and `</dc 0>`, inside ordinary comments. The commentary itself lives in a
YAML sidecar as plain markdown, as long and rich as it needs to be, and is read only when someone wants it. Anchors are
used instead of line numbers, so they survive edits and refactors. Any text file that supports comments can be
annotated, from Go to Python to markdown. Humans get the commentary in their editor, and agents can ask for exactly the
comments that apply to the lines they are touching, in a structured form, without reading anything else.

## Goals, non-goals, anti-goals

### Goals

- Let long-form explanation live next to the code without cluttering it.
- Attach a comment to a single line or to a block, in any file type that supports comments.
- Keep anchors stable across edits, which line numbers are not.
- Be readable by humans, and queryable by AI agents with minimal context cost (progressive reading).
- Make the comments easy to see and navigate in VS Code.

### Non-goals (for the MVP)

- **Drift detection.** Code can change while its comment does not. This is the same risk as with ordinary comments, and
  it is accepted. No fingerprint of the code is stored in DC files. Agents are instructed to keep comments in sync (see
  [Agent skill](#agent-skill)), and git history already holds enough information to find stale comments later (see
  [Staleness via git blame](#staleness-via-git-blame)).
- **Migrating existing comments** into director's comments. This is post-MVP tooling (see [Later work](#later-work)).
- **IDEs other than VS Code.**
- **An MCP server.** Kept in mind for later (see [Later work](#later-work)).
- **A custom sidecar format.** YAML is used for now.
- **Files with no comment syntax**, such as JSON, and files in languages with neither a grammar nor a fallback entry
  (see [Recognizing comments](#recognizing-comments)).

### Anti-goals

- Anything that makes the code harder to read than the inline comments it replaces. Anchors must stay small, and the
  syntax must stay out of the way.
- Metadata that git already handles, such as author or timestamp.

## Concepts

| Term                    | Meaning                                                                                                    |
|-------------------------|------------------------------------------------------------------------------------------------------------|
| **Anchor**              | A tag inside a source-code comment that marks where a director's comment attaches.                         |
| **Span**                | A pair of anchors, `<dc id>` and `</dc id>`, that covers the lines between them.                           |
| **Point anchor**        | A self-closing anchor, `<dc id/>`, that covers exactly one line of code.                                   |
| **Director's comment**  | The markdown text associated with an id.                                                                   |
| **Sidecar**             | A YAML file that maps ids to director's comments.                                                          |
| **Id**                  | The name that links an anchor to its comment. Unique within one source file.                               |

## Anchor syntax

Anchors look like HTML tags but are **not** XML. They exist to be familiar and easy to parse, not to nest.

```text
<dc ID>      opens a span
</dc ID>     closes the span
<dc ID/>     point anchor; applies to one line (its own, or the next line of code)
```

### Rules

1. The tag name is `dc`, matched case-insensitively, so `<dc x>`, `<DC x>` and `<Dc x>` are all anchors. Ids remain
   case-sensitive: `<dc A>` and `<dc a>` are different ids.
2. Tags have no attributes in v1. Anything after the id other than the closing `>` or `/>` is a syntax error.
3. An id matches `[A-Za-z0-9_-]+`: letters, digits, underscore and hyphen. It needs no quoting and cannot contain
   whitespace, quotes or other punctuation, so a tag never needs escaping. UUIDs suit generated code, and humans may
   choose their own ids (`auth-flow`, `retry_2`).
4. An anchor must be the **only content of its comment**: one single-line comment, or one block comment, with no other
   text. This makes anchors cheap and safe to find.
5. Each span id must have exactly one opening and one closing tag, and the opening tag must come first.
6. Spans may overlap and nest freely, because they behave like sets, not like a tree.
7. A point anchor applies to exactly one line:
   - If anything other than whitespace precedes the anchor on its line (a **trailing** anchor, such as
     `x = 1  # <dc 1/>`), it applies to **that same line**.
   - Otherwise (a **standalone** anchor, alone on its line), it applies to the **next line of code** below it. Blank
     lines and lines that contain only comments, including other anchors, are skipped. What counts as a line of code is
     defined in [Recognizing comments](#recognizing-comments).
8. An id is unique within a source file. Different files may reuse the same ids.

### Examples

Go, with a span and a point anchor:

```go
package main

import (
  "os"

  "github.com/mhvelplund/git-stack/internal/provider/ado"
  "github.com/mhvelplund/git-stack/pkg/protocol"
)

// <dc 0>
func main() {
  // <dc 1/>
  protocol.Serve(ado.Plugin(ado.ExecRunner, ado.NewREST(os.Getenv, ado.ExecRunner)))
}
// </dc 0>
```

Here the point anchor is standalone, so it applies to the `protocol.Serve(...)` line below it. The same anchor written
as a trailing anchor applies to the line it is on:

```go
  protocol.Serve(ado.Plugin(ado.ExecRunner, ado.NewREST(os.Getenv, ado.ExecRunner))) // <dc 1/>
```

Python, with overlapping spans (`alpha` and `beta` overlap, which would be illegal in XML):

```python
# <dc alpha>
# <dc beta>
# </dc alpha>
# <dc gamma/>
x = compute()
# </dc beta>
```

### Syntax errors

A linter must report: an opening tag with no closing tag, a closing tag with no opening tag, a closing tag before its
opening tag, a duplicate id in one file, a malformed tag, an anchor that shares a comment with other text, and a point
anchor with no line of code below it.

### Recognizing comments

A `<dc ...>` tag counts as an anchor only if it sits inside a comment, as reported by the tool's language-aware
tokenizer. Text that merely looks like an anchor, such as a string literal containing `// <dc 1/>`, is ignored. Tools
choose a tokenizer in this order:

1. **Tree-sitter grammar.** The language is chosen from the file name and extension, and the grammar's comment nodes
   (line and block) are the candidates. This is the primary method.
2. **Fallback delimiter table.** If no grammar is available for the file, the tool uses a table that maps file
   extensions to comment delimiters (for example `.py` to `#`, `.go` to `//` and `/* */`, `.html` to `<!-- -->`). The
   table is data, not code, so adding a language does not need a new release. A fallback is purely lexical and cannot
   tell a comment from a string that looks like one, so tools must report when they used it.
3. **Unsupported.** If neither is available, the file is reported as unsupported. Tools must not guess.

Further rules:

- The text of a comment is what remains after removing its delimiters and surrounding whitespace. That is what rule 4
  above tests, and it is how block comments such as `/* <dc 1/> */` are read.
- Whether an anchor is trailing or standalone (rule 7) is decided from the comment's position on its line, not from a
  text search.
- A **line of code** is a line that contains at least one token that is not a comment and not whitespace, as reported by
  the grammar. In the fallback, it is a line that still has non-whitespace text after the comments given by the
  delimiter table are removed. A line holding both code and a comment is a line of code. A standalone point anchor
  therefore attaches to the first such line below it, however many blank or comment-only lines come between.
- A grammar may report syntax errors in a file the tool does not fully understand. Comment nodes found in a file with
  errors are still used, and the tool should say that the file did not parse cleanly.
- Only comments in the file's own language count. Code embedded in another language, such as a fenced code block in a
  Markdown file or a script block in HTML, is not scanned in v1. This also lets documentation, including this
  specification, show example anchors without creating real ones.
- The language-to-grammar mapping and the fallback table ship with the tool. Letting a project extend them is covered in
  the [open questions](#open-questions).

#### Bundled grammars (MVP)

The MVP bundles tree-sitter grammars for these languages. The extensions are the defaults, and the list is a proposal
that can be extended.

| Language   | Extensions                                       | Notes                                                           |
|------------|--------------------------------------------------|-----------------------------------------------------------------|
| Go         | `.go`                                            |                                                                 |
| Rust       | `.rs`                                            |                                                                 |
| JavaScript | `.js`, `.mjs`, `.cjs`, `.jsx`                    |                                                                 |
| TypeScript | `.ts`, `.mts`, `.cts`, `.tsx`                    | `.tsx` uses the TSX variant of the grammar.                     |
| Python     | `.py`                                            |                                                                 |
| C          | `.c`                                             |                                                                 |
| C++        | `.cc`, `.cpp`, `.cxx`, `.hh`, `.hpp`, `.hxx`, `.h` | `.h` is parsed as C++, see below.                            |
| Shell      | `.sh`, `.bash`                                   | A file with no extension and a `sh` or `bash` shebang also counts. |
| Markdown   | `.md`, `.markdown`                               | Comments are HTML comments, see below.                          |

**C and C++.** C++ is very nearly, but not strictly, a superset of C: for example, C++ reserves words such as `class` and
`new` that C code may use as identifiers. For this tool the difference does not matter much, because both languages have
the same comment syntax and the grammar only has to find comments and code lines. A `.h` header could be either, so it
is parsed with the C++ grammar. If it contains C-only constructs the grammar cannot parse, the rules above for files with
syntax errors apply.

**Markdown.** The Markdown grammar does not produce comment nodes. Comments are HTML comments (`<!-- ... -->`), which
appear as HTML nodes. The tool reads them from those nodes, and the anchor rules apply to them as usual. For Markdown,
a standalone point anchor attaches to the next non-blank line of text that is not comment-only, so headings, list items,
table rows, fence lines and ordinary paragraph lines all count.

## Sidecars

A sidecar maps ids to director's comments. Two layouts are supported, and both are first-class. A project may use either
or both.

JSON Schema files describe both layouts, for editors and CI that validate YAML:
[`schema/file-sidecar.schema.json`](../schema/file-sidecar.schema.json) for per-file sidecars and
[`schema/dir-sidecar.schema.json`](../schema/dir-sidecar.schema.json) for `.dc.yaml`. They describe the canonical form,
so they are a little stricter than `dc`, which also accepts `./` in `.dc.yaml` paths. `dc lint` remains the authority.

### Per-file sidecar

A hidden file next to the source file, named after it with a `.dc.yaml` suffix. `main.go` has `.main.go.dc.yaml`. The
`dc` infix keeps tools from confusing a sidecar with unrelated YAML, such as `.golangci.yaml`. Keys are
ids, values are comments. No file name is needed inside it.

```yaml
"0": |
  This is the Azure DevOps provider plugin's entry point.

  * `ado.ExecRunner` executes Azure DevOps CLI (az) commands.
  * `ado.NewREST(...)` creates a REST API client for operations az cannot perform. os.Getenv allows it to read
    AZURE_DEVOPS_EXT_PAT; otherwise it requests an Azure access token through az.
  * `ado.Plugin(...)` combines the CLI runner and REST client into an Azure DevOps implementation.
  * `protocol.Serve(...)` starts the plugin protocol, reads the requested operation from the command line/stdin, and
    writes the JSON response to stdout.
"1": Wires Azure DevOps support together and hands control to the provider protocol
```

### Per-directory sidecar

A single `.dc.yaml` file for a directory. Its top-level keys are file paths, and each maps to an object of ids and
comments. This avoids a hidden file next to every source file, for people who prefer less clutter.

```yaml
"cmd/git-stack-ado/main.go":
  "0": |
    This is the Azure DevOps provider plugin's entry point.
    ...
  "1": Wires Azure DevOps support together and hands control to the provider protocol
```

Rules:

- Paths are relative to the directory that contains the `.dc.yaml` file, use `/` on every operating system, and must not
  contain `..`. A sidecar can describe only files at or below its own directory.
- Ids are strings, and YAML keys must be strings. A number-like id must be quoted, because YAML reads an unquoted `0`,
  `1.0`, `0x1F` or `1e3` as a number and `true` or `false` as a boolean. A sidecar with such a key is an error. Write
  `"0":`, not `0:`. YAML parsers disagree about forms such as `010`, so quote every id made only of digits. Tools
  compare ids as text.

#### Metadata document and root marker

A `.dc.yaml` file may contain two YAML documents. The first is **DC metadata**, and the second holds the comments. A
file with a single document is all comments, with no metadata.

The only metadata attribute in v1 is `root`. If `root: true`, the file marks the top of the search tree, and tools must
not look for further `.dc.yaml` files in any parent directory (see [Resolution](#resolution)). An example root file:

```yaml
root: true
---
"cmd/git-stack-ado/main.go":
  "0": |
    This is the Azure DevOps provider plugin's entry point.
  "1": Wires Azure DevOps support together and hands control to the provider protocol
```

A root file may have an empty second document if it exists only to stop the search. Unknown metadata attributes are
ignored, and the linter reports them as warnings.

### Resolution

To find the comment for an anchor id in `src/main.go`, a tool searches these locations in order:

1. `src/.main.go.dc.yaml`
2. `src/.dc.yaml` (under the key `main.go`)
3. each `.dc.yaml` in the parent directories, nearest first (under the path of the file relative to that directory),
   until a root is reached.

A root is a `.dc.yaml` whose metadata says `root: true`. That file is still searched, and the search then stops. If no
root is found, the search continues to the filesystem root. Tools must offer a switch (for example `--git-root`) that
also treats a directory containing `.git` as a root. A `.git` directory then ends the search in the same way, after its
own `.dc.yaml` has been searched.

**The search for an id stops at the first hit.** Later locations are not consulted for that id. Different ids of the
same file may therefore come from different sidecars, and a nearer sidecar overrides a farther one, which lets a
subdirectory refine its parent's comments. The linter may report shadowed entries as warnings.

### Moving and renaming files

A sidecar does not follow its source file automatically. A rename or move must also update the sidecar. The linter
reports sidecars that have no matching source file, and sidecar entries whose id has no anchor.

## Comment content

A director's comment is a plain markdown string. The format places no structure on it. How it is rendered is up to the
reader: a reader that supports Mermaid, for example, may render diagrams embedded in it.

YAML literal blocks (`|`, `|-`, `|+`) give control over trailing newlines, so a wide variety of text can be stored
faithfully.

**Summary:** the first paragraph of a director's comment is its summary. A paragraph is the text up to the first blank
line, ignoring leading blank lines. If the comment has only one paragraph, that paragraph is the summary. Tools display
it as a one-liner, and agents may read only it when they need less detail. This needs no extra metadata fields. Authors
should therefore write the first paragraph so that it stands on its own.

Comments should not carry information git already tracks, such as author or date.

## Staleness via git blame

DC files are tracked in git like any other file, so each line of a comment already has a commit recording when it was
last edited. The same is true of the code it documents. A comment is a candidate for being stale when `git blame` shows
that the lines inside its span were last changed in a commit **newer** than the commit that last changed the comment's
lines. This needs no stored hash, no extra metadata, and no new format, which is why DC files carry none.

This is a heuristic, not a guarantee, and the MVP does not implement it. Known limits for the later linter:

- Mechanical commits (formatting, renames, license-header updates) touch code without making a comment wrong, and will
  produce false positives. A linter should allow such commits to be ignored.
- Squash merges and history rewrites reset blame to one commit, hiding the real order of edits.
- Editing a comment for an unrelated reason, such as fixing a typo, makes a stale comment look fresh.
- Uncommitted changes have no commit. Tools should treat the working tree as newer than any commit.
- It only works in a git repository, and not for files that are not yet committed.

## Tooling (MVP)

### CLI

A small command-line tool, `dc`, is the reference implementation of the rules above. It is the engine for both the
editor and the agents. The contract is the behavior described in this spec, and the reference implementation is written
in Rust (see [Reference implementation](#reference-implementation-build-and-size)).

- `dc show <file>:<line>` finds every anchor that covers the given line, including nested and overlapping spans,
  resolves the sidecars, and prints the comments as JSON. This is the progressive-reading interface for agents. Output
  contains only what applies to that line.
- `dc lint [path...]` reports the syntax and consistency errors listed in this spec, and exits non-zero if any are
  found.

Both read a file's comments through its language delegate, an executable `dc-<language>` that `dc` looks for in the
directories listed in `DC_DELEGATE_DIR` and then on `PATH`.

Proposed output shape for `dc show src/main.go:13`, using the Go example above. A point anchor's range is the one line
it targets, and a span's range runs from its opening tag to its closing tag:

```json
{
  "file": "src/main.go",
  "line": 13,
  "comments": [
    {
      "id": "1",
      "kind": "point",
      "startLine": 13,
      "endLine": 13,
      "summary": "Wires Azure DevOps support together and hands control to the provider protocol",
      "comment": "Wires Azure DevOps support together and hands control to the provider protocol",
      "source": "src/.main.go.dc.yaml"
    },
    {
      "id": "0",
      "kind": "span",
      "startLine": 10,
      "endLine": 15,
      "summary": "This is the Azure DevOps provider plugin's entry point.",
      "comment": "This is the Azure DevOps provider plugin's entry point.\n\n* `ado.ExecRunner` ...",
      "source": "src/.main.go.dc.yaml"
    }
  ]
}
```

#### `dc show` output (format v1)

The JSON object has these fields:

| Field           | Type             | Meaning                                                                                      |
|-----------------|------------------|----------------------------------------------------------------------------------------------|
| `schemaVersion` | number           | The format version, `1`. Readers should refuse a higher major version.                       |
| `file`          | string           | The file as given, relative to the working directory when inside it, with `/` separators.    |
| `line`          | number           | The requested line, 1-based.                                                                 |
| `comments`      | array            | Every anchor covering the line, innermost first (shortest range, then earliest start).      |
| `warnings`      | array of strings | Things the reader should know: the fallback table was used, the file did not parse cleanly, anchors have syntax errors, or a sidecar could not be read. Empty when there are none. |

Each entry of `comments` has `id`, `kind` (`span` or `point`), `startLine`, `endLine`, `summary`, `comment` and `source`.
The last three are `null` when no sidecar defines the id, so an agent can tell an uncommented anchor from no anchor.
`comment` is the text exactly as stored. `summary` is the first paragraph with its lines joined by single spaces.
`source` is the sidecar that supplied the text, relative to the working directory when inside it.

The output of `dc show` is JSON on stdout. Problems that stop it from answering go to stderr.

#### `dc lint` output and exit codes

`dc lint [--format text|json] [--git-root] [path...]` checks the given files and directories (default `.`). It skips
`.git`, `node_modules`, any `target` directory next to a `Cargo.toml` or `pom.xml`, and files it has no tokenizer for. Findings are errors or warnings:

- **Errors:** every syntax error listed in [Syntax errors](#syntax-errors) (including an id outside `[A-Za-z0-9_-]+`), a
  sidecar that cannot be read or has a non-string key, a sidecar with no source file, a `.dc.yaml` path that is
  absolute or contains `..`, and a sidecar entry whose id is invalid or has no anchor.
- **Warnings:** an anchor with no comment in any sidecar, a comment that shadows a farther one, unknown metadata
  attributes, and notices that the fallback table was used or that a file did not parse cleanly.

Lines and columns are 1-based, and a column counts characters (Unicode scalar values), not bytes or UTF-16 units, as in
`rustc` messages. A tab counts as one character. An editor integration converts to its own unit.

`dc show <file>:<line> --stdin` and `dc lint [--format text|json] --stdin-filename <file>` take the source text from stdin
instead of reading it from disk, so an editor can check an unsaved buffer. Everything else is unchanged: the file name
decides the language and where sidecars are looked up, and sidecars are read from disk. The file need not exist yet.
`--stdin-filename` replaces the paths, so it cannot be combined with them, and it checks only that one source file. The
stdin text must be UTF-8 for `dc show`, and `dc lint` reports it as `not-utf8` otherwise.

#### Choosing the language and the delegates

`dc show` and `dc lint --stdin-filename` take `--lang <name>` and `--language-id <id>`; they cannot be combined with `dc lint`
paths (a usage error). `--lang` names a registry language and reads the file with that language's delegate whatever the
file is called; an unknown name is a usage error that lists the known ones. `--language-id` is an editor's language id
(`cpp`, `shellscript`, ...); an id the registry does not know is ignored, so the file name decides. `--lang` wins over
`--language-id`, and both win over the file name. Without them the language comes from the file name, then the shebang.

A file named `.dc-languages.yaml` in a source file's directory or a parent applies to it, like the registry embedded in
`dc`: the nearest one wins, and a directory containing `.git` ends the search. Its top-level keys add languages or
replace same-named ones, and `prefer: {.h: c}` settles an ending that several languages claim. An ending that several
languages claim without a usable `prefer` is unsupported, never guessed. A malformed override file is an error that
names it: `dc show` exits 2, and `dc lint` reports a `bad-languages` error, which also exits 2.

`--delegate-dir <dir>` (`dc show` and `dc lint`) searches `<dir>` for delegates before `DC_DELEGATE_DIR` and `PATH`.

The text format prints one finding per line as `file:line:column: severity[code]: message`, and a count on stderr. The
JSON format prints `{"schemaVersion": 1, "diagnostics": [...], "summary": {"errors": n, "warnings": n}}`, where each
diagnostic has `file`, `line`, `column`, `severity`, `code` and `message`.

| Exit code | Meaning                                                                       |
|-----------|-------------------------------------------------------------------------------|
| 0         | Success. For `dc lint`: no errors (warnings do not count).                    |
| 1         | `dc lint` found errors.                                                       |
| 2         | Usage error, or a file could not be checked: it could not be read, or (`dc lint`) it is not valid UTF-8, or (`dc show`) no language handles it, or its `.dc-languages.yaml` is malformed (`bad-languages`), or its language delegate is missing (`missing-delegate`) or failed (`delegate-failed`). `dc lint` still reports its other findings before exiting. For a delegate problem `dc show` also prints `{"schemaVersion": 1, "error": {"code", "message", "delegate"}}` on stdout, where `delegate` (missing delegates only) has `name`, `language`, `version`, `asset` and `url`; a `dc lint` diagnostic carries the same `delegate` object. |

#### Reference implementation: build and size

The reference `dc` is a Rust program with these requirements:

- **Platforms:** the first release targets Linux x86-64, macOS ARM64 (Apple Silicon) and Windows x86-64. macOS on Intel,
  Linux on ARM and Windows on ARM are later work. The code itself is portable, so those targets need build and test
  setup, not changes to the rules.
- **Small binary:** agents may fetch or install it often, so size matters. The build follows the conventions from the
  [tiny-rust](https://github.com/codyaverett/tiny-rust) project that apply to a program that needs the standard library.

The release profile *(proposed; measure before adopting)*:

```toml
[profile.release]
opt-level = "z"     # optimize for size
lto = true          # cross-crate dead-code elimination
codegen-units = 1   # whole-program view for LLVM; slower builds
panic = "abort"     # no unwinding tables or landing pads
strip = true        # remove symbols and debug sections
```

Optional, and only on a nightly toolchain: `cargo +nightly build --release -Z build-std=std,panic_abort -Z
build-std-features=panic_immediate_abort` rebuilds the standard library with the same settings and drops panic message
formatting. It is a later optimization, not a requirement, because it ties releases to a nightly compiler. *(Proposed.)*

Not applicable: tiny-rust's biggest savings come from dropping `std` and even libc, with custom entry points, inline
assembly syscalls and linker scripts, which brings binaries down to a few kilobytes. `dc` needs file access, YAML
parsing, tree-sitter and portable behavior on three operating systems, so it keeps `std`, and those techniques are out.

What will matter more than profile flags:

- **Bundled tree-sitter grammars.** Each grammar adds a generated parser, often hundreds of kilobytes, and together they
  will likely dominate the binary. The MVP bundles the nine languages listed under
  [Bundled grammars](#bundled-grammars-mvp) and leaves the rest to the fallback table (see
  [Recognizing comments](#recognizing-comments)). The grammars should be selectable at build time, so a smaller or larger
  binary can be built. Their combined size is the first thing to measure.
- **Dependencies.** Prefer small crates and hand-written argument parsing over large frameworks, and avoid heavy
  formatting and regex machinery where simple string handling does the job. Check what each dependency adds with a size
  tool such as `cargo bloat` before accepting it.
- **Post-processing with UPX** shrinks the binary substantially (the first release build went from 5.1 MiB to 0.5 MiB
  with `upx --best --lzma`) and is part of `mise run build:release` on Linux and Windows. It is skipped on macOS, where
  UPX has no build and interferes with code signing. UPX is known to trigger antivirus false positives on Windows, so a
  release channel that cannot accept that should ship the unpacked binary from `cargo build --release`. *(The caveat is
  general knowledge, not from tiny-rust, which does not cover Windows or macOS.)*

Size is tracked with a budget in CI: the release workflow records each platform's binary size, and a large increase
fails the build until someone accepts it. The numeric budget is an open question.

### VS Code extension

VS Code is the only supported editor. The extension:

- shows director's comments in a synced side panel when the cursor is inside a commented block, or as hover text over
  annotated code;
- shows syntax errors, such as a `<dc x>` with no matching `</dc x>`;
- jumps from the cursor to the associated comment or comments;
- inserts a new anchor at the cursor, or around the selected text.

It should use the same core logic as the CLI so that both agree on the rules.

### Agent skill

A skill teaches AI agents to work with director's comments. It must make clear that agents should:

- use `dc show` to read only the comments relevant to the code they are working on, instead of reading whole sidecars;
- never remove, move, or break anchors when editing code, and keep spans balanced;
- record their own reasoning and context for a piece of code in its director's comment instead of in long inline
  comments;
- **update the affected director's comments when they change code**, since drift is not detected automatically.

## Later work

These are intended, but not part of the MVP.

- **Migration tooling** that moves existing multi-line comments into director's comments. It must treat doc comments (Go
  doc comments, docstrings, JSDoc), which are consumed by other tools, and directives such as license headers and linter
  pragmas, as ineligible by default.
- **Summary generation** for human-readable one-liners and block summaries.
- **Drift linting**, which finds places where anchors no longer make sense against the code, for instance after an edit
  by someone who did not understand them. The first version would use the git-blame comparison described in
  [Staleness via git blame](#staleness-via-git-blame), and would also flag anchors whose span is empty or collapsed.
- **An MCP server**, as a thin wrapper over the CLI.
- **An improved sidecar format**, replacing or complementing YAML.
- **Other editors.**
- **Language delegates.** Instead of bundling a tree-sitter grammar for each language in `dc`, `dc` would detect the
  language from the file extension, or from a command-line override, and hand the language-specific work to a separate
  executable on `PATH`, named `dc-<language>` (`dc-cpp`, `dc-markdown`, `dc-rust`), in the way `git` finds its
  subcommands. If the delegate for a file's language is not installed, `dc` would print installation instructions for
  it. This would keep the core binary small and let each language be added and released independently. It would also
  need a defined protocol between `dc` and a delegate, and a decision on how delegates relate to the fallback table.
- **Package manager distribution.** `dc` and its delegates installable with Homebrew, winget and Chocolatey.

## Success criteria

1. A human can see and navigate the comments for any annotated code in VS Code through the extension, in the side panel
   and on hover.
2. An agent can ask for a line and receive, as structured JSON, the comments of every block that covers it, with no
   unrelated comments.
3. An agent following the skill does not break anchors and updates comments when it changes the code they describe.
4. `dc lint` detects every syntax error listed in this spec.

## Open questions

- The binary size budget per platform, and which tree-sitter grammars fit inside it.
- How a project extends or overrides the language mapping and the fallback delimiter table, for example through a
  configuration file, and where that file lives.
