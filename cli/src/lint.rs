//! `dc lint [path...]`: syntax and consistency checks.

use crate::doc::{self, Severity};
use crate::resolve::{Resolver, hits};
use crate::scan::{self, Ctx, DelegateInfo, ScanError};
use crate::sidecar::{self, Body};
use crate::util::{abs, display, find_key_line};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub file: String,
    pub line: usize,
    pub col: usize,
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
    /// For `missing-delegate`, and a replaceable `delegate-failed`: what to install.
    pub delegate: Option<DelegateInfo>,
}

/// Directories that are never searched. `target` is only build output next to a
/// Cargo or Maven project file, and is searched otherwise.
const SKIP_DIRS: [&str; 2] = [".git", "node_modules"];

// <dc d763cea7-37cd-43d4-8ca2-d321993116b9>
fn is_build_output(parent: &Path, name: &str) -> bool {
    name == "target" && (parent.join("Cargo.toml").is_file() || parent.join("pom.xml").is_file())
}
// </dc d763cea7-37cd-43d4-8ca2-d321993116b9>

struct Linter<'a> {
    ctx: &'a mut Ctx,
    resolver: Resolver,
    findings: Vec<Finding>,
    /// Ids anchored in each source file; `None` if the file cannot be read or scanned.
    ids: HashMap<PathBuf, Option<HashSet<String>>>,
    /// The malformed override files already reported, by message: one finding per file per run, not per source file.
    bad_overrides: HashSet<String>,
}

// <dc ef29f317-fab6-4d7c-8016-ee15ba0135d9>
pub fn lint(ctx: &mut Ctx, paths: &[String], git_root: bool) -> Result<Vec<Finding>, String> {
    let mut files: Vec<(PathBuf, bool)> = Vec::new();
    for p in paths {
        let path = abs(Path::new(p));
        if path.is_dir() {
            walk(&path, &mut files).map_err(|e| format!("{p}: {e}"))?;
        } else if path.is_file() {
            files.push((path, true));
        } else {
            return Err(format!("{p}: no such file or directory"));
        }
    }
    let mut l = Linter { ctx, resolver: Resolver::new(git_root), findings: Vec::new(), ids: HashMap::new(), bad_overrides: HashSet::new() };
    let (sidecars, sources): (Vec<_>, Vec<_>) =
        files.into_iter().partition(|(p, _)| p.file_name().is_some_and(|n| crate::lang::is_sidecar_name(&n.to_string_lossy())));
    for (p, explicit) in &sources {
        l.source(p, *explicit, None);
    }
    for (p, _) in &sidecars {
        l.sidecar(p);
    }
    Ok(finish(l.findings))
}
// </dc ef29f317-fab6-4d7c-8016-ee15ba0135d9>

// <dc 5e0c1d52-6d8a-4b57-9a0e-3c1f7b2d8a41>
pub fn lint_buffer(ctx: &mut Ctx, file: &str, bytes: Vec<u8>, git_root: bool) -> Vec<Finding> {
    let mut l = Linter { ctx, resolver: Resolver::new(git_root), findings: Vec::new(), ids: HashMap::new(), bad_overrides: HashSet::new() };
    l.source(&abs(Path::new(file)), true, Some(bytes));
    finish(l.findings)
}
// </dc 5e0c1d52-6d8a-4b57-9a0e-3c1f7b2d8a41>

// <dc 9b4a7e13-2c58-4f0d-8d6b-71a3e5c90f24>
fn finish(mut f: Vec<Finding>) -> Vec<Finding> {
    f.sort_by(|a, b| {
        (&a.file, a.line, a.col, a.severity != Severity::Error, a.code).cmp(&(
            &b.file,
            b.line,
            b.col,
            b.severity != Severity::Error,
            b.code,
        ))
    });
    f.dedup();
    f
}
// </dc 9b4a7e13-2c58-4f0d-8d6b-71a3e5c90f24>

// <dc 6e1affe9-3438-4494-89a6-96bce2c8b5c0>
fn walk(dir: &Path, out: &mut Vec<(PathBuf, bool)>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let t = e.file_type()?;
        let name = e.file_name().to_string_lossy().to_string();
        if t.is_dir() {
            if !SKIP_DIRS.contains(&name.as_str()) && !is_build_output(dir, &name) {
                walk(&e.path(), out)?;
            }
        } else if t.is_file() {
            out.push((e.path(), false));
        }
    }
    Ok(())
}
// </dc 6e1affe9-3438-4494-89a6-96bce2c8b5c0>

// <dc 4f8b2c61-d903-4e7a-a5b1-6c0e9d3f7a28>
/// The first line of a file, without reading the rest: enough for the shebang rule.
fn first_line(path: &Path) -> Option<String> {
    use std::io::{BufRead, Read};
    let file = std::fs::File::open(path).ok()?;
    let mut line = Vec::new();
    std::io::BufReader::new(file.take(4096)).read_until(b'\n', &mut line).ok()?;
    let line = String::from_utf8_lossy(&line);
    Some(line.strip_prefix('\u{feff}').unwrap_or(&line).trim_end().to_string())
}
// </dc 4f8b2c61-d903-4e7a-a5b1-6c0e9d3f7a28>

/// The first line of a source text, without a byte order mark: enough for the shebang rule.
fn first_line_of(src: &str) -> Option<String> {
    src.strip_prefix('\u{feff}').unwrap_or(src).lines().next().map(str::to_string)
}

impl Linter<'_> {
    // <dc 6af0634c-94d8-43da-b0e5-9838d5bb96ea>
    fn add(&mut self, file: &Path, line: usize, col: usize, severity: Severity, code: &'static str, message: String) {
        self.findings.push(Finding { file: display(file), line, col, severity, code, message, delegate: None });
    }
    // </dc 6af0634c-94d8-43da-b0e5-9838d5bb96ea>

    // <dc 3faa0a0d-487e-482f-9222-9f9e85d0273f>
    fn source(&mut self, path: &Path, explicit: bool, buffer: Option<Vec<u8>>) {
        // Do not read files no delegate handles (binaries, large assets) just to ignore them. Only a name without a
        // `.` costs a look at its first line, for the shebang rule.
        if !explicit {
            match self.ctx.language_of(path, || first_line(path)) {
                Ok(_) => {}
                Err(ScanError::Unsupported | ScanError::Ambiguous(_)) => {
                    self.ids.insert(path.to_path_buf(), None);
                    return;
                }
                // A broken override file is an error even for a file we would otherwise skip.
                Err(e) => {
                    self.ids.insert(path.to_path_buf(), None);
                    return self.scan_failed(path, explicit, e);
                }
            }
        }
        let read = match buffer {
            Some(b) => Ok(b),
            None => std::fs::read(path),
        };
        let bytes = match read {
            Ok(b) => b,
            Err(e) => {
                self.ids.insert(path.to_path_buf(), None);
                self.add(path, 1, 1, Severity::Error, "unreadable", format!("cannot read file: {e}"));
                return;
            }
        };
        let src = match String::from_utf8(bytes) {
            Ok(s) => s,
            Err(e) => {
                self.ids.insert(path.to_path_buf(), None);
                let at = e.utf8_error().valid_up_to();
                let line = e.as_bytes()[..at].iter().filter(|&&b| b == b'\n').count() + 1;
                self.add(
                    path,
                    line,
                    1,
                    Severity::Error,
                    "not-utf8",
                    "file is not valid UTF-8, so it cannot be checked; convert it to UTF-8".into(),
                );
                return;
            }
        };
        // A file with no `<dc` or `</dc` has no anchors and no malformed ones, so its delegate need not run (or be
        // installed). A file named explicitly still gets the language check, for its `unsupported` warning.
        if !crate::anchor::may_contain_tag(&src) {
            let checked = if explicit { self.ctx.language_of(path, || first_line_of(&src)).map(drop) } else { Ok(()) };
            match checked {
                Ok(()) => self.ids.insert(path.to_path_buf(), Some(HashSet::new())),
                Err(e) => {
                    self.ids.insert(path.to_path_buf(), None);
                    return self.scan_failed(path, explicit, e);
                }
            };
            return;
        }
        let scan = match scan::scan(self.ctx, path, &src, None) {
            Ok(s) => s,
            Err(e) => {
                self.ids.insert(path.to_path_buf(), None);
                self.scan_failed(path, explicit, e);
                return;
            }
        };
        let doc = doc::analyze(&scan);
        self.ids.insert(path.to_path_buf(), Some(doc.ids.clone()));
        for d in &doc.diags {
            self.add(path, d.line, d.col, d.severity, d.code, d.message.clone());
        }
        if doc.ids.is_empty() && doc.diags.is_empty() {
            return;
        }
        if scan.parse_errors {
            self.add(path, 1, 1, Severity::Warning, "parse-errors", "the file did not parse cleanly; comments were still read".into());
        }
        let (layers, errors) = self.resolver.layers(path);
        // Linting a single source file must not hide a broken sidecar: the missing-comment warnings below would be misleading.
        // The same finding from linting the sidecar itself is removed by the dedup in `lint`.
        for (sidecar, why) in errors {
            self.add(&sidecar, 1, 1, Severity::Error, "bad-sidecar", why);
        }
        for item in &doc.items {
            let found = hits(&layers, &item.id);
            match found.as_slice() {
                [] => self.add(
                    path,
                    item.line,
                    item.col,
                    Severity::Warning,
                    "missing-comment",
                    format!("anchor `{}` has no comment in any sidecar", item.id),
                ),
                [_] => {}
                [first, rest @ ..] => {
                    let others: Vec<String> = rest.iter().map(|h| display(&h.source)).collect();
                    self.add(
                        path,
                        item.line,
                        item.col,
                        Severity::Warning,
                        "shadowed",
                        format!("comment for `{}` in {} shadows {}", item.id, display(&first.source), others.join(", ")),
                    );
                }
            }
        }
    }
    // </dc 3faa0a0d-487e-482f-9222-9f9e85d0273f>

    // <dc 7c2e9a41-5b8d-4f13-a6e0-d94b3c1f8e25>
    /// Reports a file that could not be scanned. An unsupported file is a warning, and only when it was named
    /// explicitly; a missing or failed delegate is always an error, so the run can never pass without checking it.
    fn scan_failed(&mut self, path: &Path, explicit: bool, e: ScanError) {
        if let ScanError::BadOverride(why) = &e
            && !self.bad_overrides.insert(why.clone())
        {
            return;
        }
        let unsupported = matches!(e, ScanError::Unsupported | ScanError::Ambiguous(_));
        if explicit || !unsupported {
            let (code, message, delegate) = e.describe();
            let (severity, message) =
                if unsupported { (Severity::Warning, format!("{message}; not checked")) } else { (Severity::Error, message) };
            self.findings.push(Finding { file: display(path), line: 1, col: 1, severity, code, message, delegate });
        }
    }
    // </dc 7c2e9a41-5b8d-4f13-a6e0-d94b3c1f8e25>

    // <dc fb717eba-b0d6-43fe-86e0-660ba5709bc5>
    /// Ids anchored in a source file, scanning it if needed.
    fn ids_of(&mut self, path: &Path) -> Option<HashSet<String>> {
        if !self.ids.contains_key(path) {
            let ids = match std::fs::read_to_string(path) {
                Err(_) => None,
                // Without `<dc` there are no anchors, so every entry is unanchored, as long as some language reads the file.
                Ok(src) if !crate::anchor::may_contain_tag(&src) => match self.ctx.language_of(path, || first_line_of(&src)) {
                    Ok(_) => Some(HashSet::new()),
                    Err(e @ ScanError::BadOverride(_)) => {
                        self.scan_failed(path, false, e);
                        None
                    }
                    Err(_) => None,
                },
                Ok(src) => match scan::scan(self.ctx, path, &src, None) {
                    Ok(scan) => Some(doc::analyze(&scan).ids),
                    // The sidecar's entries cannot be checked; say why instead of passing them.
                    Err(e @ (ScanError::Delegate(_) | ScanError::BadOverride(_))) => {
                        self.scan_failed(path, false, e);
                        None
                    }
                    Err(_) => None,
                },
            };
            self.ids.insert(path.to_path_buf(), ids);
        }
        self.ids[path].clone()
    }
    // </dc fb717eba-b0d6-43fe-86e0-660ba5709bc5>

    // <dc 153e01f2-5001-413a-ba27-3081b4a389cf>
    fn sidecar(&mut self, path: &Path) {
        let sc = match self.resolver.load(path) {
            Some(Ok(sc)) => sc,
            Some(Err(e)) => return self.add(path, 1, 1, Severity::Error, "bad-sidecar", e),
            None => return,
        };
        for k in &sc.unknown_meta {
            let line = find_key_line(&sc.text, k, 1);
            self.add(path, line, 1, Severity::Warning, "unknown-metadata", format!("unknown metadata attribute `{k}` is ignored"));
        }
        let dir = path.parent().unwrap_or(Path::new("."));
        match &sc.body {
            Body::PerFile(entries) => {
                let name = path.file_name().unwrap().to_string_lossy().to_string();
                let Some(source_name) = sidecar::source_of(&name) else { return };
                let source = dir.join(source_name);
                if !source.is_file() {
                    return self.add(
                        path,
                        1,
                        1,
                        Severity::Error,
                        "orphan-sidecar",
                        format!("no source file `{source_name}` next to this sidecar"),
                    );
                }
                self.check_entries(path, &sc.text, 1, &source, entries.keys());
            }
            Body::PerDir(files) => {
                for (rel, entries) in files {
                    let line = find_key_line(&sc.text, rel, 1);
                    if escapes(dir, rel) {
                        self.add(
                            path,
                            line,
                            1,
                            Severity::Error,
                            "bad-path",
                            format!("`{rel}` must be a path below this directory, written with `/` and without `..`"),
                        );
                        continue;
                    }
                    let source = dir.join(rel);
                    if !source.is_file() {
                        self.add(
                            path,
                            line,
                            1,
                            Severity::Error,
                            "orphan-sidecar-entry",
                            format!("no source file `{rel}` below this sidecar"),
                        );
                        continue;
                    }
                    self.check_entries(path, &sc.text, line, &source, entries.keys());
                }
            }
        }
    }
    // </dc 153e01f2-5001-413a-ba27-3081b4a389cf>

    // <dc 8ea123cc-69e8-4186-893b-f42a107e889c>
    fn check_entries<'a>(&mut self, sidecar: &Path, text: &str, from: usize, source: &Path, keys: impl Iterator<Item = &'a String>) {
        let Some(anchored) = self.ids_of(source) else { return };
        for id in keys {
            if !crate::anchor::valid_id(id) {
                let line = find_key_line(text, id, from);
                self.add(
                    sidecar,
                    line,
                    1,
                    Severity::Error,
                    "bad-id",
                    format!("`{id}` is not a valid id: ids may contain only letters, digits, `_` and `-`"),
                );
            } else if !anchored.contains(id) {
                let line = find_key_line(text, id, from);
                self.add(sidecar, line, 1, Severity::Error, "unanchored-entry", format!("id `{id}` has no anchor in {}", display(source)));
            }
        }
    }
    // </dc 8ea123cc-69e8-4186-893b-f42a107e889c>
}

// <dc 7bbd5aa4-9fdf-464e-a911-92ff24a9a7dc>
/// Whether a `.dc.yaml` path key is empty, absolute, contains `..`, or otherwise
/// does not stay below the sidecar's directory. Other characters, such as `:` or
/// `\`, are legal in file names on some systems and are left to the file check.
fn escapes(dir: &Path, rel: &str) -> bool {
    rel.is_empty() || rel.starts_with('/') || rel.split('/').any(|s| s == "..") || !abs(&dir.join(rel)).starts_with(abs(dir))
}
// </dc 7bbd5aa4-9fdf-464e-a911-92ff24a9a7dc>

// <dc a5f907f9-8809-4ee5-8e17-ad739d497b6f>
/// A finding that names a delegate to download adds an `install: <url>` line after it.
pub fn render_text(findings: &[Finding]) -> String {
    let mut out = String::new();
    for f in findings {
        out.push_str(&format!("{}:{}:{}: {}[{}]: {}\n", f.file, f.line, f.col, f.severity.as_str(), f.code, f.message));
        if let Some(d) = &f.delegate {
            out.push_str(&format!("install: {}\n", d.url));
        }
    }
    out
}
// </dc a5f907f9-8809-4ee5-8e17-ad739d497b6f>

// <dc 7d23ffb5-baab-4498-a713-039b2fa75b09>
pub fn render_json(findings: &[Finding]) -> String {
    let (errors, warnings) = counts(findings);
    let diagnostics: Vec<_> = findings
        .iter()
        .map(|f| {
            let mut d = json!({ "file": f.file, "line": f.line, "column": f.col, "severity": f.severity.as_str(), "code": f.code, "message": f.message });
            if let Some(info) = &f.delegate {
                d["delegate"] = json!(info);
            }
            d
        })
        .collect();
    let v = json!({ "schemaVersion": crate::FORMAT_VERSION, "diagnostics": diagnostics, "summary": { "errors": errors, "warnings": warnings } });
    serde_json::to_string_pretty(&v).unwrap()
}
// </dc 7d23ffb5-baab-4498-a713-039b2fa75b09>

/// Finding codes that mean the check itself could not be done, as opposed
/// to a problem found in the files.
const OPERATIONAL: [&str; 5] = ["unreadable", "not-utf8", "missing-delegate", "delegate-failed", "bad-languages"];

// <dc eeeb62ea-037c-49f2-b9af-7743be4b6f92>
/// 0 when there are no errors, 1 when errors were found, and 2 when a
/// file could not be checked at all (unreadable, not UTF-8, its delegate
/// is missing or failed, or the project's language override is invalid).
pub fn exit_code(findings: &[Finding]) -> u8 {
    if findings.iter().any(|f| OPERATIONAL.contains(&f.code)) { 2 } else { u8::from(counts(findings).0 > 0) }
}
// </dc eeeb62ea-037c-49f2-b9af-7743be4b6f92>

// <dc c1ee10de-96cb-480f-b86e-efed8d06d53b>
pub fn counts(findings: &[Finding]) -> (usize, usize) {
    let errors = findings.iter().filter(|f| f.severity == Severity::Error).count();
    (errors, findings.len() - errors)
}
// </dc c1ee10de-96cb-480f-b86e-efed8d06d53b>

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_keys_that_leave_the_directory_are_rejected() {
        let dir = Path::new("proj/sub");
        for bad in ["", "/abs.go", "../up.go", "a/../b.go"] {
            assert!(escapes(dir, bad), "{bad:?}");
        }
        for ok in ["f.go", "a/b.go", "a b.go", "weird[1].go"] {
            assert!(!escapes(dir, ok), "{ok:?}");
        }
    }

    /// `:` and `\` are legal in file names outside Windows.
    #[cfg(unix)]
    #[test]
    fn colons_and_backslashes_are_not_path_errors_on_unix() {
        assert!(!escapes(Path::new("proj"), "a:b.go"));
        assert!(!escapes(Path::new("proj"), "a\\b.go"));
    }
}
