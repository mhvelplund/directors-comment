# M5: Language delegates and Marketplace distribution

M1 to M4 delivered the format, the CLI, the extension, releases and the agent skill. M5 is the next step: make `dc`
extensible by language without growing the core binary, and get the extension into the places people look for it.

It has three parts, in this order:

1. [Language delegates](#language-delegates): the protocol, and one pilot language.
2. [Publishing the VSIX](#publishing-the-vsix): a main VSIX that bundles `dc`, and one supplemental VSIX per language.
3. [Nightly `build-std` build](#nightly-build-std-build): an optional size experiment, run on the side.

What is left of the old backlog is in [Deferred](#deferred).

## Language delegates

### Goal

Instead of bundling a tree-sitter grammar for every language in `dc`, `dc` hands the language-specific work to a
separate `dc-<language>` executable, and each language is released on its own. From
[Later work](../specification.md#later-work).

### Scope

- **A protocol between `dc` and a delegate.** The spec leaves this open. It must define:
  - what a delegate returns: comment spans and code-line classification only (so `dc` keeps the anchor and sidecar
    rules in one place), or a full `show` and `lint` result;
  - a version handshake, tied to the format version;
  - how errors and unsupported files are reported.
- **How delegates relate to the fallback table.** Decide what happens when a delegate is missing: print installation
  instructions (the spec's default), or fall back to the delimiter table where it covers the language.
- **Discovery.** The spec says `PATH`, the way `git` finds subcommands. Delegates shipped inside a VSIX are not on
  `PATH`, so also decide between prepending each delegate's `bin` directory to the `PATH` of the spawned process, and
  passing the delegate paths to `dc` explicitly.
- **A pilot.** Extract one of the four bundled grammars (Markdown is the cheapest to verify) into a `dc-<language>`
  delegate. Keep the others bundled until the protocol has held up.
- **Core stays usable alone.** Decide whether the core keeps the grammars it has today. This decision sets the cost of
  every later step, so it is made first.

### Out of scope

- Adding new languages. This milestone proves the mechanism; languages follow.
- Distribution of delegates through anything but the VSIX (see [Deferred](#deferred)).

### Open questions

- Are delegates versioned in lockstep with `dc` (one commitizen version, as now) or independently?
- Does `dc` outside VS Code still need delegates, given that the README leads with VSIX downloads?

### Acceptance criteria

1. The protocol is written in the spec, and `dc lint` and `dc show` give identical output with the pilot language served
   by its delegate and by the bundled grammar.
2. A missing delegate produces the documented message, and a delegate with the wrong format version is refused with a
   clear error.
3. The pilot delegate is built and released in CI beside `dc`.

## Publishing the VSIX

### Goal

Publish the extension to the VS Code Marketplace and Open VSX. The `dc` CLI makes little sense without the extension at
first, so the VSIX is the only distribution channel in this milestone.

### Scope

- **Main VSIX.** The existing platform-specific VSIX, which bundles the base `dc`
  (`extension/bin/dc`, resolved by `extension/src/binary.ts`). It is already built for `linux-x64`, `darwin-arm64` and
  `win32-x64` in `.github/workflows/release.yml`, and only attached to the GitHub release.
- **One supplemental VSIX per language delegate.** Each bundles `bin/dc-<language>`, and is also platform-specific, so
  the number of artifacts is languages times platforms.
- **Wiring the two together.** The main extension exposes an API (`exports`) that delegate extensions call to register
  their binary, and each delegate extension declares the main one in `extensionDependencies`. An `extensionPack` can
  offer an optional "all languages" bundle. The alternative from the Discovery item above (prepend to `PATH`) needs no
  extension-to-extension API. These VS Code mechanisms must be verified against the current extension API docs before
  committing.
- **Publishing.** A job after the release build that runs `vsce publish --packagePath` and `ovsx publish` for every
  platform VSIX of a version. A partial publish leaves some platforms without an install, so the job publishes all
  platforms or none, and has a dry-run mode. It needs the Marketplace publisher (`mhvelplund`) and a PAT, and the Open
  VSX namespace and token, stored as repository secrets (for example `VSCE_PAT` and `OVSX_PAT`).
- **Versioning.** Decide the pre-release policy (the Marketplace requires a plain `major.minor.patch` for pre-release
  versions) and how delegate versions follow the version of the core.
- **Documentation.** Update `docs/releasing.md`, which says Marketplace publishing is manual, and the README install
  steps.

### Out of scope

- Homebrew, winget and Chocolatey (see [Deferred](#deferred)), and a standalone `dc` install for people without VS Code.
- New platforms (see [More platforms](#more-platforms)).

### Risks

- **Publishing is hard to undo**, and unpublishing a single platform VSIX is awkward. Mitigation: dry run first, and a
  pre-release publish before the first stable one.
- **Namespace squatting on Open VSX** until the namespace is claimed. Mitigation: create it before the first publish.
- **Artifact count.** Every delegate multiplies the VSIXs. Mitigation: one pilot delegate in this milestone.
- **Antivirus false positives** on UPX-packed binaries inside a published extension.

### Acceptance criteria

1. A tagged release publishes the main VSIX, for all three platforms, to both the Marketplace and Open VSX, and installing
   it from either gives a working extension with no manual download.
2. Installing the pilot delegate's VSIX next to the main one makes its language work without configuration, and
   uninstalling it gives the documented "delegate missing" behaviour.
3. `docs/releasing.md` describes the secrets, the dry run and how to recover from a partial publish.

## Nightly `build-std` build

An optional experiment, not a prerequisite for the other two parts. It is only worth finishing if the measured gain
justifies tying a build to a moving nightly toolchain.

### What the investigation found

- Current release sizes (v0.3.0): Linux x86-64 642,784 bytes and Windows x86-64 540,672 bytes, both UPX-packed, and macOS
  ARM64 5,525,488 bytes, unpacked.
- The command in the spec is stale. `-Zbuild-std-features=panic_immediate_abort` has been replaced by
  `-Zunstable-options -Cpanic=immediate-abort`, and the commonly cited recipe is `-Zbuild-std=std,panic_abort`,
  `-Zbuild-std-features=optimize_for_size` and `RUSTFLAGS="-Zlocation-detail=none -Zfmt-debug=none"`.
- The saving is a roughly fixed amount of std overhead. The tree-sitter grammars (C, so untouched) should dominate, and
  UPX already compresses much of the std overhead. The expected gain after UPX is small, but it has not been measured.

### Scope

1. Correct the build command in the spec.
2. Add a `mise` task (and a script) that builds with a dated nightly, pinned in `mise.toml` with `rust-src`, and prints a
   size table against the stable build, before and after UPX.
3. Run it on all three targets. `-Zfmt-debug=none` and `-Zlocation-detail=none` change `Debug` output and panic
   locations, so check that `dc` and its tests do not depend on them.
4. Add an advisory CI job (manual or scheduled, `continue-on-error`, outside the release job's `needs`) that posts the
   table to the job summary.

Build-std binaries are not published as release assets.

### Acceptance criteria

1. The size table exists for all three targets.
2. A decision is recorded here: adopt as a named variant, or close the item. If the gain is under about 5% after UPX,
   close it.

## More platforms

Carried over unchanged: macOS Intel (`x86_64-apple-darwin`), Linux ARM64 (`aarch64-unknown-linux-gnu`) and Windows ARM64
(`aarch64-pc-windows-msvc`). Each needs a CI runner or cross-compilation, release entries and testing, and multiplies
the VSIX count above. Not in this milestone's scope.

## Deferred

Not started, and not part of M5. Each is pulled into a numbered milestone when it has a trigger.

| Item                                                                                                                         | Trigger                                |
|------------------------------------------------------------------------------------------------------------------------------|----------------------------------------|
| Summary generation for one-liners and block summaries                                                                        | Authors ask for it                     |
| Drift linting, starting with [git blame](../specification.md#staleness-via-git-blame), and flagging empty or collapsed spans | Comments are seen to go stale          |
| Package manager distribution of `dc` (Homebrew, winget, Chocolatey)                                                          | Demand for a CLI without the extension |
| Project-level override of the language mapping and fallback table, and where its config file lives                           | A language is missing or mapped wrong  |
| Revisit whether sidecar names need a prefix                                                                                  | Confusion with other YAML files        |
| An MCP server, as a thin wrapper over the CLI                                                                                | Agents without shell access            |
| Other editors                                                                                                                | Requests                               |
| Compiling the core to WASM for the extension                                                                                 | Spawn latency proves to be a problem   |

## Dropped

- The five remaining bundled grammars and the binary size budget. Delegates replace them: new languages arrive as
  delegates, and the core stays small by not growing.
- Migration tooling for existing multi-line comments.
- An improved sidecar format.

## Spec sections covered

- [Later work](../specification.md#later-work): language delegates and, in part, package distribution.
- [Reference implementation: build and size](../specification.md#reference-implementation-build-and-size), the
  `build-std` part.
- [Open questions](../specification.md#open-questions): the binary size budget is dropped, and the language mapping
  override is deferred.

## Dependencies

All of M1 to M4. The VSIX publishing builds on the release workflow from M3.
