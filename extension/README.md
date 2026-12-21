# Director's Comments for VS Code

Keep rich explanation out of your source code. Tiny anchors such as `<dc 0>` in ordinary comments point to Markdown notes
in a YAML sidecar next to the code, so the code stays short and the commentary can be as long as it needs to be. This
extension shows the notes beside your code, lets you create, find and delete them, and moves you between a note and
the code it describes with a click.

The extension bundles the `dc` command-line tool, so nothing else needs to be installed.
See the [project page](https://github.com/mhvelplund/directors-comment) for the format and the command-line tool.

<!-- features:start (this section is copied into extension/README.md, the Marketplace page, by extension/build.mjs; edit it here) -->
## Features

### See the comments while you read code

- **Side panel.** The **Director's Comments** view in the activity bar follows your cursor and shows every comment that
  covers the current line, rendered as Markdown (raw HTML in a comment is shown as text, never run). Under each comment
  a button with the sidecar's name opens that sidecar at the comment.
- **Hover.** Hover over annotated code to see the comments covering it.
- **Problems.** Broken anchors, anchors without a comment, comments without an anchor and malformed sidecars appear in the
  Problems view, also for edits you have not saved yet.

### Write and manage comments

Right-click in a source file and open the **Director's Comments** submenu. It offers what makes sense where you clicked:

| Where you right-click                       | You get                                                         |
|---------------------------------------------|-----------------------------------------------------------------|
| In code covered by a comment                | **Go to Comment** and **Delete Comment**                        |
| With text selected                          | **Create Comment from Selection**                               |
| With no selection                           | **Create Comment on This Line**                                 |
| In a sidecar                                | **Rename Comment**, **Move Comment Up** and **Move Comment Down** |

- **Create** adds the anchors for you: one anchor on the line, or an opening and closing anchor around the selected lines.
  It then adds an empty entry for it to the nearest sidecar (the file's own `.<file>.dc.yaml`, else the folder's
  `.dc.yaml`; a new `.<file>.dc.yaml` if there is none) and opens it so you can start typing. The result is checked with
  `dc lint` before anything is changed.
- **Go to Comment** opens the sidecar at that comment. If the anchor has no entry yet, it offers to create one.
- **Delete** removes the anchors and the sidecar entry, after asking. The sidecar is saved; the source file stays an unsaved
  edit, so one undo brings it back. When several comments cover the cursor, a list asks which one you mean.

- **Rename** gives a comment a new id (blank makes a random one): the anchors in the source and the key in the sidecar change
  together, and it refuses an id that is already taken. It works from the source (the comment at the cursor) and from a sidecar. **F2** (Rename Symbol) on an anchor tag, or on an id in a sidecar, does the same.
- **Move Up / Down** (in a sidecar, with the cursor in a comment) moves the comment one level along the sidecars that can hold
  it: the file's own sidecar, then each folder's `.dc.yaml` up to the root (`root: true`, the git root with `dc.gitRoot`, or
  the workspace folder). A missing sidecar is created.
- Every change the extension makes to a sidecar leaves its keys sorted.

The same commands are in the command palette under *Director's Comments:* (`dc.editComment`, `dc.createComment`,
`dc.deleteComment`), if you want to bind keys to them.

### Jump between comments and code

- **Ctrl+click** (Cmd+click on Mac) an anchor tag, such as `<dc 0>` in a source comment, to open its comment in the sidecar.
- In a sidecar, Ctrl+click a **file path** to open that file, or a **comment id** to jump to where the comment starts in
  the code. Together with the previous point, that is one click in each direction.
- The **Outline** view, breadcrumbs and **Go to Symbol in Editor** (`Ctrl+Shift+O`) list a sidecar's files and comment ids,
  each with the first line of its comment.
- Each jump opens a normal tab, so Go Back (the back button on your mouse, or `Alt+Left` on Windows and Linux) returns to where you were.

### Edit sidecars comfortably

Sidecar files (`.dc.yaml` and `.<file>.dc.yaml`) get their own language, *Director's Comments Sidecar*. The keys are
highlighted as YAML and the comment text, the indented body of each `|` or `>` block, as Markdown. Because it is a separate
language, the Red Hat YAML extension no longer validates or completes sidecars; `dc lint` still reports problems in
them. To use the Red Hat extension on a sidecar anyway, set that file's language mode to YAML. JSON Schemas for both
sidecar layouts are included for it.

### Language delegates

`dc` reads comments through one small program per language, called a delegate: Go, Rust, TypeScript, JavaScript,
Python, C, C++, shell and Markdown. The extension does not bundle them. When you open a file whose delegate is missing,
the panel says so and shows a **Download** button (the command *Director's Comments: Download Missing Language
Delegate* does the same). It downloads the delegate from the matching GitHub release, checks it against the release's
checksums and keeps it in the extension's own storage; nothing is downloaded without your click. Comments then appear
without a restart. For `.h` headers, which both C and C++ use, the `dc.headerLanguage` setting chooses.

### For AI agents

The extension can install two [agent skills](https://github.com/mhvelplund/directors-comment/tree/main/skills).
`directors-comments` teaches coding agents to read comments with `dc show`, keep anchors intact and update comments when
they change code. `directors-commentary` is the working style on top: the agent records the reasoning behind its
non-obvious decisions in director's comments, keeps comments in the code to a line, and stops to ask when a task would
break a decision a comment records.
It offers when the extension starts, or run *Director's Comments: Install Agent Skill*.

### Settings

| Setting                   | Default | What it does                                                                                   |
|---------------------------|---------|------------------------------------------------------------------------------------------------|
| `dc.path`                 | `dc`    | The `dc` executable. The default uses the one bundled with the extension, else `PATH`.        |
| `dc.panel.enabled`        | `true`  | Show the side panel.                                                                           |
| `dc.debounceMs`           | `250`   | Delay after an edit or cursor move before `dc` runs.                                           |
| `dc.gitRoot`              | `false` | Treat a folder containing `.git` as the end of the sidecar search.                             |
| `dc.headerLanguage`       | `cpp`   | The language of `.h` files: `cpp` or `c`.                                                      |
| `dc.skill.promptOnStartup`| `true`  | Offer to install the agent skill when the extension starts.                                   |
<!-- features:end -->
