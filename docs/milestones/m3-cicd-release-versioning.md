# M3: CI/CD, release and versioning

## Goal

Tagging a commit builds, tests and publishes `dc` binaries for every supported platform, along with a VSIX that includes
the matching binary. Versions are tracked consistently across the CLI and the extension.

## Why this order

M1 and M2 can be built and used locally. Release automation comes next because agents (M4) and other people need to
install `dc` without a Rust toolchain.

## Scope

**Supported platforms.**

| Platform | Target triple               |
|----------|-----------------------------|
| Linux    | `x86_64-unknown-linux-gnu`  |
| macOS    | `aarch64-apple-darwin`      |
| Windows  | `x86_64-pc-windows-msvc`    |

Whether the Linux build is `gnu` or a static `musl` binary is decided here. Static `musl` is easier to install on any
distribution and agent sandbox, and the tree-sitter C code builds under it.

**Continuous integration** (GitHub Actions):

- Build and test on all three platforms for every pull request.
- Tools are installed from `mise.toml` (for example with the `jdx/mise-action`), so CI and local builds use the same
  versions.
- Lint, formatting and `cargo clippy`, run as mise tasks that developers can run locally too.

**Release workflow.**

- Triggered by a version tag.
- Builds release binaries with the size-optimized profile, and attaches them with checksums to a GitHub release.
- Records each binary's size in the release notes and as a CI artifact. M3 only reports sizes. The enforced budget is an
  M5 item.
- Builds one VSIX per platform with the matching `dc` bundled, and attaches it to the release. Marketplace publishing
  may stay manual at first.

**Versioning.**

- One source of truth for the version: the Cargo workspace.
- The extension takes its version from the same tag, and declares the `dc` version it bundles.
- Decide the scheme: semantic versioning, with `0.x` until format v1 is used in anger.
- Changelog generation from commit messages or pull requests. The tool is chosen here.
- `dc --version` reports the version and the format version it implements.

## Out of scope

- A hard size budget and the nightly `build-std` build (M5).
- Intel Mac, Linux ARM and Windows ARM builds (M5).
- Code signing and notarization. macOS binaries downloaded through a browser may need a quarantine workaround, which is
  documented. Revisit if distribution grows.
- Publishing to package managers such as Homebrew or winget.

## Spec sections covered

- [Reference implementation: build and size](../specification.md#reference-implementation-build-and-size), the
  platforms and size tracking parts. Size budget enforcement goes to M5.

## Deliverables

- `.github/workflows/ci.yml` and `release.yml`.
- mise tasks for build, test, lint and package, shared by CI and developers.
- A documented release procedure and versioning policy.
- An install script or documented one-liner for fetching the right binary, to be used by the M4 skill.

## Acceptance criteria

1. A pull request runs build and tests on all three platforms, using the versions pinned in `mise.toml`.
2. Pushing a version tag produces a GitHub release with three binaries, checksums, size figures and three VSIX files.
3. Installing a VSIX on a machine with no `dc` gives a working extension.
4. `dc --version` and the extension version match the tag.

## Dependencies and risks

- Depends on M1 (the binary), and M2 (the extension to package).
- **Cross-platform tree-sitter builds** need a working C toolchain on each runner. GitHub-hosted runners include one,
  but musl needs extra setup if chosen.
- **macOS Gatekeeper** on unsigned binaries. Mitigation: document `xattr -d com.apple.quarantine`, and have the install
  script fetch with curl, which does not set the quarantine flag.

## Outcome

Decisions made while building M3 (the procedure is in [`docs/releasing.md`](../releasing.md)):

- **Linux is a static `x86_64-unknown-linux-musl` build.** CI installs `musl-tools`; the tree-sitter C code builds and UPX packs it.
- **Versioning uses [commitizen](https://commitizen-tools.github.io/commitizen/).** Every merge to `main` runs `cz bump`,
  which picks the version from the Conventional Commits, updates `CHANGELOG.md`, commits and tags. The release workflow
  then builds and publishes in the same run. The version lives in `.cz.toml` and is copied into `cli/Cargo.toml`,
  `cli/Cargo.lock` and `extension/package.json`, because commitizen's `cargo` and `npm` providers only read a manifest
  in the repository root. `mise run version:check` (part of `mise run check`) fails if they disagree.
- The bump is pushed by a GitHub App, so it can bypass branch protection.
