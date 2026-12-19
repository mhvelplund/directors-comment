# M5: Everything else

This milestone collects the rest of the spec. It is a backlog, and is expected to be sliced into smaller milestones
once M1 to M4 have been used on real projects. Each item lists what triggers it.

## Hardening the MVP

| Item                                                                                                | Trigger                              |
|-----------------------------------------------------------------------------------------------------|--------------------------------------|
| Remaining bundled grammars (all nine in [Bundled grammars](../specification.md#bundled-grammars-mvp)) | Files in those languages in use      |
| Build-time grammar selection, if not done in M1                                                     | Binary size becomes a concern        |
| Binary size budget per platform, enforced in CI (an open question in the spec)                      | M3 size reports give a baseline      |
| Optional nightly `build-std` build                                                                  | Budget is hard to meet               |
| Project-level override of the language mapping and fallback table, and where its config file lives | A language is missing or mapped wrong |
| Revisit whether sidecar names need a prefix, if still open after M1                                  | Confusion with other YAML files      |

## More platforms

Out of scope for the MVP, so they are separate from the above:

- macOS Intel (`x86_64-apple-darwin`)
- Linux ARM64 (`aarch64-unknown-linux-gnu`)
- Windows ARM64 (`aarch64-pc-windows-msvc`)

Each needs a CI runner or cross-compilation, release entries and testing.

## Later work from the spec

From [Later work](../specification.md#later-work):

- **Migration tooling**, moving existing multi-line comments into director's comments. Doc comments and directives are
  ineligible by default.
- **Summary generation** for one-liners and block summaries.
- **Drift linting**, starting with the git-blame comparison in
  [Staleness via git blame](../specification.md#staleness-via-git-blame), and flagging empty or collapsed spans.
- **An MCP server**, as a thin wrapper over the CLI.
- **An improved sidecar format**, replacing or complementing YAML.
- **Other editors.**

Also considered: compiling the core to WASM for the VS Code extension, only if the spawn latency from M2 proves to be
a problem.

## Spec sections covered

- [Reference implementation: build and size](../specification.md#reference-implementation-build-and-size), the budget,
  grammar selection and `build-std` parts
- [Bundled grammars (MVP)](../specification.md#bundled-grammars-mvp), remaining languages
- [Staleness via git blame](../specification.md#staleness-via-git-blame)
- [Later work](../specification.md#later-work)
- [Open questions](../specification.md#open-questions): binary size budget, language mapping override.

## Acceptance

There is no single acceptance test. Each item gets its own when it is pulled into a numbered milestone.

## Dependencies

All of M1 to M4.
