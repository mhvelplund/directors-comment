---
name: directors-comments
description: Use when reading, editing, explaining or documenting code in a repo that uses Director's Comments (`<dc ...>` anchors in source comments, `.dc.yaml` or `.<file>.dc.yaml` sidecar files), or when asked to annotate code with long-form explanations using the `dc` CLI.
---

# Director's Comments

Tiny anchors in source comments point to markdown notes in YAML sidecars. The code stays short; the explanation lives
in the sidecar and is read only on demand with `dc`.

## Reading comments

Before changing code, ask for the comments covering the line you are about to touch:

```sh
dc show src/main.go:13
```

Anchors are line-granular, so `dc show` takes a line only (no column). It prints JSON with `comments`, innermost first.
Each has `id`, `kind` (`span`/`point`), `startLine`, `endLine`, `summary`, `comment` and `source`. Read `summary` first
and `comment` only if you need more. `comment`, `summary` and `source` are `null` when an anchor has no text yet.
Check `warnings` too. Do not open sidecar files to read comments; `dc show` returns only what applies.

Exit codes: 0 ok, 1 `dc lint` found errors, 2 usage error, unreadable file or unsupported language. Do not guess at
comments.

## Getting `dc`

1. Check `command -v dc` (`Get-Command dc` on Windows). If found, use it.
2. If not, tell the user and offer to install it. Release binaries target Linux x86-64, macOS arm64 and Windows x86-64 only;
   if the GitHub releases of `mhvelplund/directors-comment` have one for the platform, put it on PATH. With a Rust
   toolchain, `cargo install --git https://github.com/mhvelplund/directors-comment dc` works on any platform.
3. On any other platform, or if the user declines, say plainly that director's comments cannot be read here, then carry
   on without them. Never fabricate what a comment says, and never edit a sidecar to "fix" what you could not read.

## Missing delegate

Exit 2 with `missing-delegate` and a `delegate` object (`dc show` JSON, or a `dc lint` diagnostic) means `dc` lacks the
reader for that language, so its comments and anchors cannot be checked. The file is not uncommented. Tell the user which
delegate is missing and ASK before installing: it downloads and runs a binary. Yes: follow `references/delegates.md`.
No: carry on without comments for that language and say so. Never edit sidecars of files whose delegate is missing.
A final `dc lint` then still exits 2: report those files as "not checked", not as passing.

## Anchor syntax

```text
<dc ID>     opens a span          </dc ID>    closes it          <dc ID/>    point anchor (one line)
```

- Put the tag alone in a comment of the file's own language: `// <dc a>`, `# <dc a/>`, `/* </dc a> */`,
  `<!-- <dc a/> -->` (Markdown). No other text in that comment, and no attributes.
- Id: `[A-Za-z0-9_-]+`, case-sensitive, unique within the file. The tag name `dc` is case-insensitive.
- Each span has exactly one opening tag (first) and one closing tag. Spans may nest and overlap.
- A standalone point anchor applies to the next line of code below it; a trailing one (`x = 1  # <dc a/>`) to its own line.
- Anchors inside strings or Markdown code fences do not count.
- Languages, one delegate each: Go, Rust, TypeScript, JavaScript, Python, C, C++, Shell, Markdown. Others: unsupported.

## Sidecars

Two layouts. Follow whichever the repo already uses; default to per-file.

Per-file, `.<file-name>.dc.yaml` beside the source (`src/.main.go.dc.yaml`). Keys are ids:

```yaml
"0": |
  First paragraph: a standalone summary.

  Longer markdown explanation, reasoning, caveats.
retry-policy: One-line comments need no block.
```

Per-directory, `.dc.yaml`. Top-level keys are paths relative to that directory (`/` separators, no `..`), then ids.
An optional first document `root: true`, then `---`, stops the upward search:

```yaml
root: true
---
"cmd/app/main.go":
  "0": |
    Summary paragraph.

    Details.
```

- Quote ids made of digits (`"0":`, never `0:`). Use a `|` block for multi-line markdown.
- The first paragraph is the summary, so make it stand alone. Do not record author or dates; git has them.
- Lookup per id: file sidecar, then the directory's `.dc.yaml`, then parent `.dc.yaml` files up to a `root: true`. The
  first hit wins.

## When you edit code

- Never remove, move or unbalance anchors. If code moves, its anchors move with it.
- If you rename or move a file, move its sidecar (or its entries) too. If you delete an anchor, delete its entry.
- **Update the director's comments of code you change.** Drift is not detected automatically.
- Put your reasoning in the director's comment, not in long inline comments. The `directors-commentary` skill covers how.
- Run `dc lint [path]` after editing. Errors (exit 1) must be fixed; a warning for an anchor with no comment means you
  forgot its sidecar entry.

## When asked to annotate

1. Choose a fresh descriptive id (`retry-policy`) that is unused in the file.
2. Add the anchors around the code (span) or on the line (point).
3. Add the entry to the sidecar, creating it if needed.
4. Run `dc lint <file>`, then `dc show <file>:<line>` on a covered line to confirm the comment comes back.

More examples (moving anchored code, adding a function, changing code inside a span): `references/examples.md`.
Using this in an agent without skills: `references/other-agents.md`.

Example: a Go function with a span and a point inside it.

```go
// <dc handler>
func serve() {
  // <dc timeout/>
  srv.ReadTimeout = 5 * time.Second
}
// </dc handler>
```

`.main.go.dc.yaml`:

```yaml
handler: |
  Starts the HTTP server.

  Why it exists, what to watch for.
timeout: Short, because upstream clients retry.
```
