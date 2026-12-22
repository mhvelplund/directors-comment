# Installing a language delegate

`dc` reads each language through a delegate executable, `dc-<language>`. When one is missing, `dc` exits 2 and names it:

- `dc show <file>:<line>` prints JSON on stdout: `{"error":{"code":"missing-delegate","message":"...","delegate":{...}}}`.
- `dc lint` reports a diagnostic with code `missing-delegate` and the same `delegate` object, and exits 2.

`delegate` holds `name` (`dc-rust`), `language` (`rust`), `version` (the release to install), `asset` and `url`.

## Ask first

Installing downloads and runs a binary, so it is always the user's decision. Say which delegate is missing (`dc-rust`),
that comments in those files cannot be read and their anchors cannot be checked until it is installed, and ask.

- **No:** carry on without comments for that language, say so in your report, and do not edit the sidecars of those
  files. Do not conclude the files have no comments.
- **Yes:** install as below.

## Install

In the commands below, replace `v<version>` with `v` and `delegate.version` (or the number from `dc --version`:
`dc 0.3.0 (format 1)` gives `v0.3.0`), and `rust` with `delegate.language`. Valid names: go, rust, typescript,
javascript, python, c, cpp, shell, markdown.

Linux x86-64 and macOS Apple Silicon (installs `dc-<language>` into `~/.local/bin`, or `$DC_INSTALL_DIR`):

```sh
curl -fsSL https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.sh | sh -s -- v<version> rust
```

Windows x86-64 (PowerShell; installs `dc-<language>.exe` into `~\.local\bin`, or `$env:DC_INSTALL_DIR`):

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/mhvelplund/directors-comment/main/scripts/install.ps1))) -Version v<version> -Delegate rust
```

Several at once: `sh -s -- v<version> rust go`, or `-Delegate rust,go`. To see what would be fetched without
downloading, add `--dry-run` right after `--` (`sh -s -- --dry-run v<version> rust`) or `-DryRun` on Windows.

Both scripts download the release's `SHA256SUMS` and verify the delegate against it before installing. If the check
fails, stop and report it to the user. Never bypass it, never copy the binary into place by hand, never retry with the
check removed.

The install directory must be on `PATH`, or named in `DC_DELEGATE_DIR` (a path list), for `dc` to find the delegate. The
script prints "Add <dir> to your PATH." when it is not; tell the user rather than editing their shell profile.

## Confirm

Run the command that failed again (`dc show <file>:<line>` or `dc lint`). The `missing-delegate` error must be gone. If
it persists, the directory is not on `PATH`/`DC_DELEGATE_DIR` for this shell; report that.

## Other failures

- `delegate-failed` with a `delegate` object: the delegate found on `PATH` cannot start (often a version manager shim).
  Report the message. Installing as above helps only if the new copy's directory is in `DC_DELEGATE_DIR`.
- `delegate-failed` without one: the delegate is installed but crashed, hung or answered with an error. Report the
  message. Do not install anything.
- After either kind, while it persists, do not edit the sidecars of those files or treat the files as comment-free.
- `unsupported file type`: `dc` has no delegate for that file ending at all (exit 2 for `dc show`, a warning for an
  explicit `dc lint`). This is not a missing delegate and there is nothing to install. Carry on without comments for
  that file.
