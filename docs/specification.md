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
- **Files with no comment syntax**, such as JSON, and files in languages that no language delegate handles (see
  [Recognizing comments](#recognizing-comments)).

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

A `<dc ...>` tag counts as an anchor only if it sits inside a comment, as reported by a language-aware tokenizer. Text
that merely looks like an anchor, such as a string literal containing `// <dc 1/>`, is ignored.

The reference `dc` knows no language itself. It reads a file's comments through a **language delegate**: a separate
executable, `dc-<language>` (`dc-rust`, `dc-cpp`, `dc-markdown`), that parses the file with a tree-sitter grammar and
returns its comment nodes (line and block) and its lines of code. `dc` keeps every anchor, sidecar and resolution rule.
The language of a file is chosen in this order:

1. **An explicit language**, from `dc`'s `--lang` option, or an editor's language id that the registry knows (see
   [Choosing the language and the delegates](#choosing-the-language-and-the-delegates)).
2. **The file ending.** A language registry, embedded in `dc` and optionally extended by the project, maps endings to
   languages. Endings are matched case-insensitively, and the longest matching ending wins. An ending that several
   languages claim is settled by the registry's `prefer` entry for it.
3. **The shebang.** A file name with no `.` at all is opened, and its first line is matched against the registry's
   shebang interpreters (`#!/bin/sh`, `#!/usr/bin/env bash`).
4. **Unsupported.** Otherwise, including an ending claimed by several languages with no usable `prefer` entry, the file
   is reported as unsupported. Tools must not guess.

A file whose language is known but whose delegate is not installed, or whose delegate crashes, hangs or answers with an
error, could not be checked. Tools must report that, and must never treat such a file as having no comments.

Further rules:

- The text of a comment is what remains after removing its delimiters and surrounding whitespace. That is what rule 4
  above tests, and it is how block comments such as `/* <dc 1/> */` are read.
- Whether an anchor is trailing or standalone (rule 7) is decided from the comment's position on its line, not from a
  text search.
- A **line of code** is a line that contains at least one token that is not a comment and not whitespace, as reported by
  the delegate's grammar. A line holding both code and a comment is a line of code. A standalone point anchor therefore
  attaches to the first such line below it, however many blank or comment-only lines come between.
- A grammar may report syntax errors in a file the tool does not fully understand. Comment nodes found in a file with
  errors are still used, and the tool should say that the file did not parse cleanly.
- Only comments in the file's own language count. Code embedded in another language, such as a fenced code block in a
  Markdown file or a script block in HTML, is not scanned in v1. This also lets documentation, including this
  specification, show example anchors without creating real ones.
- The language registry ships inside `dc`, so it always matches the release. A project extends or overrides it with a
  `.dc-languages.yaml` file (see [Choosing the language and the delegates](#choosing-the-language-and-the-delegates)).

#### Supported languages

A delegate is released with `dc` for each of these languages, and the embedded registry maps these endings to them. The
language name is the delegate's suffix (`cpp` is read by `dc-cpp`).

| Language   | Name         | Extensions                                         | Notes                                                              |
|------------|--------------|----------------------------------------------------|--------------------------------------------------------------------|
| Go         | `go`         | `.go`                                              |                                                                    |
| Rust       | `rust`       | `.rs`                                              |                                                                    |
| JavaScript | `javascript` | `.js`, `.mjs`, `.cjs`, `.jsx`                      |                                                                    |
| TypeScript | `typescript` | `.ts`, `.mts`, `.cts`, `.tsx`                      | `.tsx` uses the TSX variant of the grammar.                        |
| Python     | `python`     | `.py`                                              | Comments are `#` only. Docstrings are strings, not comments.       |
| C          | `c`          | `.c`, `.h`                                         | `.h` goes to C++ unless a preference says otherwise, see below.    |
| C++        | `cpp`        | `.cc`, `.cpp`, `.cxx`, `.hh`, `.hpp`, `.hxx`, `.h` | `.h` is read as C++ by default, see below.                         |
| Shell      | `shell`      | `.sh`, `.bash`                                     | A file with no extension and a `sh` or `bash` shebang also counts. |
| Markdown   | `markdown`   | `.md`, `.markdown`                                 | Comments are HTML comments, see below.                             |

Any other file is unsupported until a project's `.dc-languages.yaml` maps its ending to a language: one of these, or a
new one with its own `dc-<name>` delegate.

**C and C++.** C++ is very nearly, but not strictly, a superset of C: for example, C++ reserves words such as `class` and
`new` that C code may use as identifiers. For this tool the difference does not matter much, because both languages have
the same comment syntax and the grammar only has to find comments and code lines. A `.h` header could be either, so both
claim it, and the registry's `prefer: {.h: cpp}` gives it to `dc-cpp`. If it contains C-only constructs the C++ grammar
cannot parse, the rules above for files with syntax errors apply. A project can choose C with `prefer: {.h: c}`, and
`dc --lang c` reads one file as C.

**Markdown.** The Markdown grammar does not produce comment nodes. Comments are HTML comments (`<!-- ... -->`), which
appear as HTML nodes. `dc-markdown` reads them from those nodes, and the anchor rules apply to them as usual. For
Markdown, a standalone point anchor attaches to the next non-blank line of text that is not comment-only, so headings,
list items, table rows, fence lines and ordinary paragraph lines all count.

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
| `warnings`      | array of strings | Things the reader should know: the file did not parse cleanly, anchors have syntax errors, or a sidecar could not be read. Empty when there are none. |

Each entry of `comments` has `id`, `kind` (`span` or `point`), `startLine`, `endLine`, `summary`, `comment` and `source`.
The last three are `null` when no sidecar defines the id, so an agent can tell an uncommented anchor from no anchor.
`comment` is the text exactly as stored. `summary` is the first paragraph with its lines joined by single spaces.
`source` is the sidecar that supplied the text, relative to the working directory when inside it.

The output of `dc show` is JSON on stdout. Problems that stop it from answering go to stderr, and a missing or failed
delegate is also described as JSON on stdout (see the exit codes below).

#### `dc lint` output and exit codes

`dc lint [--format text|json] [--git-root] [path...]` checks the given files and directories (default `.`). It skips
`.git`, `node_modules`, any `target` directory next to a `Cargo.toml` or `pom.xml`, and files that no language handles
(a file named explicitly gets an `unsupported` warning instead). A file whose text contains neither `<dc` nor `</dc`
(in any case) has no anchors, so it is not given to its delegate: a missing delegate is not reported for it, and any
sidecar entry for it is unanchored. Findings are errors or warnings:

- **Errors:** every syntax error listed in [Syntax errors](#syntax-errors) (including an id outside `[A-Za-z0-9_-]+`), a
  sidecar that cannot be read or has a non-string key, a sidecar with no source file, a `.dc.yaml` path that is
  absolute or contains `..`, and a sidecar entry whose id is invalid or has no anchor.
- **Errors that mean a file could not be checked**, which make `dc lint` exit 2: `unreadable`, `not-utf8`,
  `missing-delegate` (the file's delegate is not installed), `delegate-failed` (it crashed, hung past its timeout,
  answered with an error, or speaks another protocol) and `bad-languages` (a malformed `.dc-languages.yaml`). Such a
  file gets one finding, and the run goes on with the other files.
- **Warnings:** an anchor with no comment in any sidecar, a comment that shadows a farther one, unknown metadata
  attributes, a file that did not parse cleanly, and an explicitly named file that no language handles (`unsupported`).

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
languages claim without a usable `prefer` is unsupported, never guessed. A language name (a top-level key or a `prefer`
value) must match `^[a-z0-9][a-z0-9_]*$`, because it becomes part of the delegate's file name. A malformed override
file, including one with an invalid language name, is an error that names it: `dc show` exits 2, and `dc lint` reports
a `bad-languages` error, which also exits 2.

`dc` looks for the delegate `dc-<name>` (`dc-<name>.exe` on Windows) in the directory given by `--delegate-dir <dir>`
(`dc show` and `dc lint`), then in each directory listed in the `DC_DELEGATE_DIR` environment variable (separated like
`PATH`: `:`, or `;` on Windows), then on `PATH`. A relative `--delegate-dir` or `DC_DELEGATE_DIR` entry is taken
relative to the working directory; empty and relative `PATH` entries are skipped. One `dc` run starts at most one
process per language and sends it every file of that language. The delegate's greeting, and each request, may take 10
seconds, or for a request one second per MiB of text if that is longer; `DC_DELEGATE_TIMEOUT_MS` changes the 10 seconds
(a value that is not a positive number is ignored). A delegate that hangs or exits during a request fails that file
(`delegate-failed`) and is started again for the next one, at most three times in a row; one that cannot start, greets
badly, speaks another protocol or answers with an error or garbage fails every file of its language for the rest of the
run.

The text format prints one finding per line as `file:line:column: severity[code]: message`, and a count on stderr. A
`missing-delegate` finding is followed by a line `install: <url>`. The JSON format prints
`{"schemaVersion": 1, "diagnostics": [...], "summary": {"errors": n, "warnings": n}}`, where each diagnostic has
`file`, `line`, `column`, `severity`, `code` and `message`. A `missing-delegate` diagnostic also has `delegate`
(described under the exit codes below), and so does a `delegate-failed` one for a delegate that was found on `PATH` and
did not get past its greeting: a copy in `--delegate-dir` or `DC_DELEGATE_DIR` would be used instead. The `install:` line
follows such a finding too.

| Exit code | Meaning                                                                       |
|-----------|-------------------------------------------------------------------------------|
| 0         | Success. For `dc lint`: no errors (warnings do not count).                    |
| 1         | `dc lint` found errors.                                                       |
| 2         | Usage error, or a file could not be checked: it could not be read, or (`dc lint`) it is not valid UTF-8, or (`dc show`) no language handles it, or its `.dc-languages.yaml` is malformed (`bad-languages`), or its language delegate is missing (`missing-delegate`) or failed (`delegate-failed`). `dc lint` still reports its other findings before exiting. For a delegate problem `dc show` also prints `{"schemaVersion": 1, "error": {"code", "message", "delegate"}}` on stdout, where `delegate` (missing delegates, and failed ones as described above) has `name`, `language`, `version`, `asset` and `url`; a `dc lint` diagnostic carries the same `delegate` object. |

#### Delegate protocol (version 1)

`dc` starts a delegate as `dc-<name> serve` and talks to it over stdin and stdout, one JSON object per line, in UTF-8.
The delegate writes nothing else to stdout; its diagnostics go to stderr. `dc-<name> --protocol` prints the greeting and
exits, so a delegate can be probed without a session.

1. The delegate first writes `{"hello":{"protocol":1,"name":"rust","version":"0.3.0"}}`. `dc` refuses a delegate whose
   protocol number is not one it speaks (`delegate-failed`).
2. `dc` sends one request per file: `{"id":7,"filename":"src/main.rs","text":"..."}`. The filename lets the delegate
   choose a variant (TSX for `.tsx`). `dc` removes a byte order mark from the text before sending it.
3. The delegate answers `{"id":7,"scan":{"comments":[...],"firstCodeCol":[...],"parseErrors":false}}`, or
   `{"id":7,"error":"message"}`. Each comment has `startLine` (1-based), `startCol` (0-based byte column),
   `startCharCol` (0-based column in Unicode scalar values), `endLine` (1-based) and `text` (the comment without its
   delimiters and surrounding whitespace). `firstCodeCol` has one entry per line: `null` for a line with no code, or the
   byte column of its first code token. `parseErrors` says the grammar reported syntax errors.
4. When `dc` is done it closes the delegate's stdin, and the delegate exits.

Delegates are released in lockstep with `dc`, under the same version. The protocol number changes only when the
messages do.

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
parsing, child processes and portable behavior on three operating systems, so it keeps `std`, and those techniques are
out.

What will matter more than profile flags:

- **Grammars live in the delegates.** Each tree-sitter grammar adds a generated parser, often hundreds of kilobytes, so
  none is linked into `dc`. Each delegate carries one grammar (TypeScript carries two, for `.ts` and `.tsx`), and a user
  installs only the delegates for the languages they need. The delegates use the same release profile.
- **Dependencies.** Prefer small crates and hand-written argument parsing over large frameworks, and avoid heavy
  formatting and regex machinery where simple string handling does the job. Check what each dependency adds with a size
  tool such as `cargo bloat` before accepting it.
- **Post-processing with UPX** shrinks the binary substantially (the first release build went from 5.1 MiB to 0.5 MiB
  with `upx --best --lzma`) and is part of `mise run build:release` on Linux and Windows. It is skipped on macOS, where
  UPX has no build and interferes with code signing. UPX is known to trigger antivirus false positives on Windows, so a
  release channel that cannot accept that should ship the unpacked binary from `cargo build --release`. *(The caveat is
  general knowledge, not from tiny-rust, which does not cover Windows or macOS.)*

Size is tracked, not enforced: the release workflow records the size of `dc` and of every delegate on each platform in
the release notes. There is no numeric budget (see [Open questions](#open-questions)).

### VS Code extension

VS Code is the only supported editor. The extension:

- shows director's comments in a synced side panel when the cursor is inside a commented block, or as hover text over
  annotated code;
- shows syntax errors, such as a `<dc x>` with no matching `</dc x>`;
- jumps from the cursor to the associated comment or comments;
- creates a comment: a point anchor at the cursor, or a span around the selected lines, plus an empty entry in the
  nearest existing sidecar (in resolution order), or in a new per-file sidecar when there is none;
- edits a comment, by opening its sidecar at the entry, and deletes one, by removing its anchors and its sidecar entry;
- says when a missing language delegate stops a file's comments from being read, and downloads it from the GitHub release that matches its `dc` when asked (a panel link or
  a command), installing it only if its sha256 matches the release's checksums.

It should use the same core logic as the CLI so that both agree on the rules.

### Agent skill

A skill teaches AI agents to work with director's comments. It must make clear that agents should:

- use `dc show` to read only the comments relevant to the code they are working on, instead of reading whole sidecars;
- never remove, move, or break anchors when editing code, and keep spans balanced;
- record their own reasoning and context for a piece of code in its director's comment instead of in long inline
  comments;
- **update the affected director's comments when they change code**, since drift is not detected automatically.

A companion skill, `directors-commentary`, describes the working style on top of that. It makes clear that agents should:

- read the comments covering the code they are about to change and treat them as constraints; when a task would break a
  stated reason, stop and ask instead of overriding the comment;
- record non-obvious decisions (a real alternative rejected, a constraint or trade-off, a workaround, code that looks
  wrong but is right) in director's comments, with the reasoning, the alternatives and what would invalidate the choice;
- keep comments in the code to one short line and put the explanation in the sidecar, so that a human can follow the
  agent's thought process from the sidecar alone;
- mark assumptions as assumptions and never invent measurements or requirements.

This adds no syntax, sidecar field or exit code.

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
- **Delegates through the editor's marketplace.** Language delegates are done (see
  [Recognizing comments](#recognizing-comments) and the [delegate protocol](#delegate-protocol-version-1)), and today
  they are downloaded from the GitHub release, by hand or by the VS Code extension on request. Publishing the extension
  to the VS Code Marketplace and Open VSX, possibly with one supplemental extension per delegate, is the next step.
- **Package manager distribution.** `dc` and its delegates installable with Homebrew, winget and Chocolatey.

## Success criteria

1. A human can see and navigate the comments for any annotated code in VS Code through the extension, in the side panel
   and on hover.
2. An agent can ask for a line and receive, as structured JSON, the comments of every block that covers it, with no
   unrelated comments.
3. An agent following the skill does not break anchors and updates comments when it changes the code they describe.
4. `dc lint` detects every syntax error listed in this spec.

## Open questions

- The binary size budget per platform. With the grammars moved into delegates, the core no longer grows with each
  language, and [M5](milestones/m5-everything-else.md#dropped) dropped the budget.

Resolved: a project extends or overrides the language mapping with `.dc-languages.yaml` (see
[Choosing the language and the delegates](#choosing-the-language-and-the-delegates)).
