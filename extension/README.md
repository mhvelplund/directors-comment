# Director's Comments for VS Code

Shows [director's comments](https://github.com/mhvelplund/directors-comment): markdown notes stored in YAML sidecars and
pointed to by tiny `<dc id>` anchors in source comments.

- **Side panel** following the cursor: the comments covering the current line.
- **Hover** over annotated code.
- **Diagnostics** from `dc lint`, for unsaved edits too.
- **Commands:** *Director's Comments: Go to Comment* and *Insert Anchor*.
- **Sidecar schemas** for `.dc.yaml` files (completion and validation need the Red Hat YAML extension).

The extension runs the `dc` CLI, which must be installed. Set `dc.path` if it is not on `PATH`. It needs a `dc` that supports
`--stdin` and `--stdin-filename`.
