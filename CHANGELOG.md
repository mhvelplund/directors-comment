## v1.5.1 (2026-12-22)

### Fix

- **extension**: offer the delegate download when the one on PATH cannot start (#26)

## v1.5.0 (2026-12-21)

### Feat

- **skill**: add directors-commentary skill for recording and respecting decisions (#25)

## v1.4.0 (2026-12-21)

### Feat

- **extension**: move comments between sidecars, rename comments, keep sidecars sorted (#24)

## v1.3.0 (2026-12-21)

### Feat

- **extension**: outline of sidecars, and a user-facing README (#22)

## v1.2.0 (2026-12-21)

### Feat

- **extension**: submenu, anchor and sidecar links, sidecar highlighting (#21)

## v1.1.0 (2026-12-20)

### Feat

- **extension**: edit, create and delete comments (#20)

## v1.0.2 (2026-12-20)

### Fix

- **extension**: style the download link as a button and remove older delegate versions after a download (#19)

## v1.0.1 (2026-12-20)

### Fix

- **extension**: say when a language delegate is missing and offer a download button (#18)

## v1.0.0 (2026-12-19)

### BREAKING CHANGE

- `dc` needs a per-language delegate (`dc-<name>`) on PATH or in `DC_DELEGATE_DIR`; the bundled grammars and the fallback table are gone.

### Feat

- release 1.0.0 (and fix the release test steps) (#16)

### Fix

- **cli**: give the skill tests their delegate directory (#17)

## v0.4.1 (2026-12-19)

### Fix

- **cli**: find the delegates for unit tests when building for an explicit target (#15)

## v0.4.0 (2026-12-19)

### BREAKING CHANGE

- the fallback delimiter table and the fallback-scan
warning are gone; files whose language has no delegate are unsupported,
and dc needs the delegates installed to read any comments.

### Feat

- language delegates (#14)

## v0.3.0 (2026-12-19)

### Feat

- **extension**: install the agent skill with npx skills (#13)

## v0.2.2 (2026-12-19)

### Fix

- **extension**: make local test and package steps work, lead the README with release downloads (#12)

## v0.2.1 (2026-12-19)

### Fix

- **release**: push the version tag by name (#11)

## v0.2.0 (2026-12-19)

### Feat

- **release**: M3: commitizen releases, CI and bundled VSIX (#10)
- M2: VS Code extension and dc --stdin (#6)
- M1: format v1 and the minimal dc CLI (#1)
