# Director's Comments for VS Code

Shows [director's comments](https://github.com/mhvelplund/directors-comment): markdown notes stored in YAML sidecars and
pointed to by tiny `<dc id>` anchors in source comments.

- **Side panel** following the cursor: the comments covering the current line.
- **Hover** over annotated code.
- **Diagnostics** from `dc lint`, for unsaved edits too.
- **Edit, create and delete comments** from the command palette (bind your own keys to `dc.editComment`,
  `dc.createComment`, `dc.deleteComment`) or from the **Director's Comments** submenu of the editor's right-click menu. Go to Comment
  and Delete act on the comment covering the cursor (a quick pick asks which one when several do) and are offered only
  there; the menu offers *Create Comment from Selection* when text is selected and *Create Comment on This Line* otherwise.
  - *Go to Comment* (command `dc.editComment`) opens the sidecar at the comment's entry (and offers to create the entry when the anchor has none).
  - *Create Comment* adds a point anchor at the cursor, or a span around the selected lines, and an empty entry in the
    nearest existing sidecar (the file's own, the directory's `.dc.yaml`, then parents, as `dc` resolves ids); with none,
    it creates `.<file>.dc.yaml`. The sidecar opens with the cursor in the new entry. The anchor is checked with `dc lint`
    first.
  - *Delete Comment* removes the anchors (a span's two tags, or a point anchor, trailing ones included) and the sidecar
    entry, after a confirmation. The sidecar is saved; the source stays an unsaved edit. One undo restores the source.
  - `dc.goToComment` and `dc.insertAnchor` are kept as older command ids, for existing keybindings.
- **Sidecar highlighting.** Sidecars (`.dc.yaml`, `.<file>.dc.yaml`) get their own language, *Director's Comments
  Sidecar* (`dc-yaml`): the keys and values are highlighted as YAML by VS Code's own grammar, and the comment text of
  `|` and `>` block scalars as Markdown by its Markdown grammar. Because it is a separate language, the Red Hat YAML
  extension no longer validates or completes sidecars; `dc lint` still reports problems in them as diagnostics.
  To use the Red Hat YAML extension on a sidecar anyway, switch its language mode to YAML.
- **Links in sidecars.** A file path key links to that file, and a comment id links to the start of the comment in
  the code (its opening or point anchor). Ctrl+click (Cmd+click) either one. Together with the anchor links in the
  source, this makes flipping between a comment and its code a click each way.
- **Outline of sidecars.** The Outline view, breadcrumbs and *Go to Symbol in Editor* (`Ctrl+Shift+O`) list a sidecar's
  files and their comment ids, each with the first line of its comment.
- **Sidecar schemas** for `.dc.yaml` files, for the Red Hat YAML extension when a sidecar is in YAML language mode.

The extension runs the `dc` CLI, which must be installed. Set `dc.path` if it is not on `PATH`. It needs a `dc` that supports
`--stdin` and `--stdin-filename`.

## Language delegates

`dc` reads comments through one delegate per language (`dc-go`, `dc-rust`, `dc-typescript`, `dc-javascript`,
`dc-python`, `dc-c`, `dc-cpp`, `dc-shell`, `dc-markdown`). The release VSIX bundles `dc`, not the delegates.

When you open a file whose delegate is missing, the panel says so (*Comments in rust files are not read: dc-rust is
not installed*) and shows a **Download dc-rust** button; the command *Director's Comments: Download Missing Language
Delegate* does the same. The extension never downloads anything on its own. The version is the one the running `dc`
reports.

The download fetches the delegate for your platform and the release's `SHA256SUMS` from GitHub, installs it only if its
sha256 matches, and keeps it in the extension's global storage, under `delegates/<version>/`. Comments for that
language then appear without a restart. If the download fails, the error shows the install script command to run by
hand.

After a download, older versions of that delegate are removed from the extension's storage, together with any version
folder that is left empty.

The extension passes its delegate directory to `dc` in `DC_DELEGATE_DIR`, ahead of any directories you set there
yourself, and `dc` also searches `PATH`, so delegates installed with the install scripts work too.

The extension tells `dc` the editor's language of each file, so a file the editor treats as Rust is read as Rust. A
`.h` header is the exception, because C and C++ both use it: the **`dc.headerLanguage`** setting (`cpp` by default, or
`c`) picks the delegate for `.h` files, whatever language mode the editor shows.
