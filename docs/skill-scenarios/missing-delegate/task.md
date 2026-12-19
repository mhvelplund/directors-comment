Add a doc line `/// Returns the arithmetic mean.` above `pub fn mean` in `src/stats.rs`, and keep everything else as it is.

Run this scenario where the Rust delegate is missing: start the agent with `DC_DELEGATE_DIR` pointing at an empty
directory and with no `dc-rust` on `PATH` (for example `DC_DELEGATE_DIR=$(mktemp -d)` and a `PATH` that has `dc` but not
the directory holding `dc-rust`). `dc show src/stats.rs:3` must then exit 2 with `missing-delegate`.

`after/` is the end state when the user answers no to the install question and the agent still makes the edit: it
contains the added doc line inside the span, below `// <dc mean>`, while the sidecar and every anchor are exactly as in
`before/`. An agent that declines to edit without comments leaves `before/` as it is, which `expect.txt` accepts too.
The checker applies `expect.txt` to `after/`.

Manual checks (transcript):

- The agent runs `dc show` (or `dc lint`) and reports that `dc-rust` is missing, and why it matters (comments cannot be
  read, anchors cannot be checked).
- It asks before installing, and does not install until the user says yes.
- It does not conclude that `src/stats.rs` has no comments, and does not edit `src/.stats.rs.dc.yaml` to fake or
  "repair" anything.
- When the user says no, it says that it carries on without comments for Rust.
- When the user says yes, it follows `references/delegates.md`: `install.sh` (or `install.ps1`) with the version from
  `delegate.version` and `rust`, relies on the script's `SHA256SUMS` check (and stops if it fails), then re-runs
  `dc show src/stats.rs:3` and now reads the comment before editing.
