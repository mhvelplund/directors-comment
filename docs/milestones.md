# Director's Comments: Milestones

This slices [the specification](specification.md) into milestones. The aim is to get something you can work with as
early as possible: settle the format and write a minimal CLI first, then the editor, then automated releases, then agent
support, and last everything else.

## Summary

| #  | Milestone                                                                           | You get                                                                                                   | Depends on |
|----|-------------------------------------------------------------------------------------|-----------------------------------------------------------------------------------------------------------|------------|
| M1 | [Format and minimal CLI](milestones/m1-format-and-cli.md)                           | Format v1 frozen, `dc show` and `dc lint` working on a first set of languages                             | none       |
| M2 | [Basic VS Code extension](milestones/m2-vscode-extension.md) (done)                 | Comments visible in the editor: panel, hover, diagnostics, insert anchor                                  | M1         |
| M3 | [CI/CD, release and versioning](milestones/m3-cicd-release-versioning.md) (done)    | Tagged releases with binaries for all targets and a self-contained VSIX                                   | M1, M2     |
| M4 | [Basic agent skill](milestones/m4-agent-skill.md) (done)                            | A skill that makes agents read, preserve and update comments                                              | M1, M3     |
| M5 | [Language delegates and Marketplace distribution](milestones/m5-everything-else.md) | Per-language delegates (done), VSIX on the Marketplace and Open VSX, a `build-std` size experiment        | M1 to M4   |

## Platforms

The first release targets:

| OS      | Architecture          |
|---------|-----------------------|
| Linux   | x86-64 (Intel/AMD)    |
| macOS   | ARM64 (Apple Silicon) |
| Windows | x86-64                |

Out of scope for the first release: macOS on Intel, Linux on ARM, and Windows on ARM. They are collected in
[M5](milestones/m5-everything-else.md#more-platforms).

This narrows the spec, which asks for x86-64 and ARM64 on each of Windows, Linux and macOS
([Reference implementation: build and size](specification.md#reference-implementation-build-and-size)). The spec was updated to match when
M1 froze the format.

## Tooling policy

All CLI dependencies and runtimes (the Rust toolchain, Node.js and any other tool) are pinned in a committed
`mise.toml`, using [mise](https://mise.jdx.dev). This gives three rules:

- A fresh clone needs only mise: `mise install` provides everything needed to build and test.
- Build, test, lint and package steps are mise tasks, so developers and CI run the same commands.
- CI installs tools from `mise.toml` and does not pin its own versions.

mise is introduced in M1 (Rust), extended in M2 (Node), and used by CI in M3.

## Key decisions

- **The extension runs the `dc` CLI** as a subprocess and renders its JSON. This keeps one implementation of the rules,
  and keeps M2 small. A WASM build is a possible later option, and a TypeScript port is rejected because it would drift
  from the CLI. See [M2](milestones/m2-vscode-extension.md).
- **The format is frozen at the end of M1.** The JSON schema, exit codes and sidecar naming are decided there, because
  M2 and M4 depend on them.
- **Grammars start small.** M1 bundled four tree-sitter grammars and a fallback delimiter table. M5 moved every
  grammar into a language delegate and removed the table: `dc` itself knows no language, and new languages arrive as
  delegates.

## Spec coverage

| Spec section                                                                                                                 | Milestone                                                                                         |
|------------------------------------------------------------------------------------------------------------------------------|---------------------------------------------------------------------------------------------------|
| [Pitch](specification.md#pitch), [Goals](specification.md#goals-non-goals-anti-goals), [Concepts](specification.md#concepts) | M1                                                                                                |
| [Anchor syntax](specification.md#anchor-syntax), [Syntax errors](specification.md#syntax-errors)                             | M1                                                                                                |
| [Recognizing comments](specification.md#recognizing-comments)                                                                | M1 (four grammars and fallback), M5 (delegates, done)                                             |
| [Sidecars](specification.md#sidecars), [Comment content](specification.md#comment-content)                                   | M1                                                                                                |
| [CLI](specification.md#cli)                                                                                                  | M1                                                                                                |
| [Reference implementation: build and size](specification.md#reference-implementation-build-and-size)                         | M1 (profile), M3 (platforms, size reporting), M5 (`build-std` experiment)                         |
| [VS Code extension](specification.md#vs-code-extension)                                                                      | M2                                                                                                |
| [Agent skill](specification.md#agent-skill)                                                                                  | M4                                                                                                |
| [Staleness via git blame](specification.md#staleness-via-git-blame)                                                          | Deferred                                                                                          |
| [Later work](specification.md#later-work)                                                                                    | M5 (delegates done, VSIX publishing next), the rest deferred                                      |
| [Success criteria](specification.md#success-criteria)                                                                        | 1: M2, 2 and 4: M1, 3: M4                                                                         |
| [Open questions](specification.md#open-questions)                                                                            | JSON schema, exit codes and sidecar naming: M1. Size budget: dropped. Mapping override: M5.       |
