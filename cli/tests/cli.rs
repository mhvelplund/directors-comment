//! End-to-end tests of the `dc` binary against fixtures that mirror the
//! examples in docs/specification.md.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const EXE: &str = std::env::consts::EXE_SUFFIX;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// The directory cargo built `dc` into, where `cargo build --workspace` also puts every delegate.
fn bin_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_dc")).parent().unwrap().to_path_buf()
}

/// A `dc` command that finds the delegates built next to it.
fn dc_cmd() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_dc"));
    c.env("DC_DELEGATE_DIR", bin_dir());
    c
}

fn output(c: &mut Command) -> (i32, String, String) {
    let out = c.output().unwrap();
    (out.status.code().unwrap(), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
}

/// Runs `dc` inside a fixture directory. Returns (exit code, stdout, stderr).
fn dc(dir: &str, args: &[&str]) -> (i32, String, String) {
    output(dc_cmd().args(args).current_dir(fixtures().join(dir)))
}

/// A fresh, empty temporary directory for one test.
fn tmp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dc-it-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Like `dc`, but feeds `input` on stdin.
fn dc_stdin(dir: &str, args: &[&str], input: &str) -> (i32, String, String) {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = dc_cmd()
        .args(args)
        .current_dir(fixtures().join(dir))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    (out.status.code().unwrap(), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
}

fn show(dir: &str, target: &str, extra: &[&str]) -> Value {
    let mut args = vec!["show", target];
    args.extend(extra);
    let (code, out, err) = dc(dir, &args);
    assert_eq!(code, 0, "{err}");
    serde_json::from_str(&out).unwrap()
}

fn ids(v: &Value) -> Vec<&str> {
    v["comments"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect()
}

#[test]
fn show_spec_go_example() {
    let v = show("spec", "src/main.go:13", &[]);
    assert_eq!(v["schemaVersion"], 1);
    assert_eq!(v["file"], "src/main.go");
    assert_eq!(v["line"], 13);
    let c = v["comments"].as_array().unwrap();
    assert_eq!(c.len(), 2);
    assert_eq!(c[0]["id"], "1");
    assert_eq!(c[0]["kind"], "point");
    assert_eq!((&c[0]["startLine"], &c[0]["endLine"]), (&Value::from(13), &Value::from(13)));
    assert_eq!(c[0]["summary"], "Wires Azure DevOps support together and hands control to the provider protocol");
    assert_eq!(c[0]["source"], "src/.main.go.dc.yaml");
    assert_eq!(c[1]["id"], "0");
    assert_eq!(c[1]["kind"], "span");
    assert_eq!((&c[1]["startLine"], &c[1]["endLine"]), (&Value::from(10), &Value::from(15)));
    assert_eq!(c[1]["summary"], "This is the Azure DevOps provider plugin's entry point.");
    assert!(c[1]["comment"].as_str().unwrap().contains("* `ado.ExecRunner` executes"));
    assert_eq!(v["warnings"].as_array().unwrap().len(), 0);
}

#[test]
fn show_returns_only_what_covers_the_line() {
    assert_eq!(ids(&show("spec", "src/main.go:11", &[])), vec!["0"]);
    assert!(ids(&show("spec", "src/main.go:3", &[])).is_empty());
}

#[test]
fn show_overlapping_spans_without_a_fallback_warning() {
    let v = show("spec", "overlap.py:5", &[]);
    assert_eq!(ids(&v), vec!["gamma", "beta"]);
    assert_eq!(v["comments"][0]["source"], ".dc.yaml");
    let warnings = v["warnings"].as_array().unwrap();
    assert!(warnings.iter().all(|w| !w.as_str().unwrap().contains("fallback")), "{warnings:?}");
    assert_eq!(ids(&show("spec", "overlap.py:3", &[])), vec!["alpha", "beta"]);
}

#[test]
fn show_markdown_ignores_fences() {
    assert_eq!(ids(&show("spec", "doc.md:4", &[])), vec!["intro"]);
    assert!(ids(&show("spec", "doc.md:7", &[])).is_empty());
}

#[test]
fn show_rust_and_typescript_grammars() {
    assert_eq!(ids(&show("spec", "lib.rs:3", &[])), vec!["add"]);
    // The string literal containing an anchor is ignored; the real one counts.
    assert_eq!(ids(&show("spec", "app.ts:3", &[])), vec!["real"]);
    assert!(ids(&show("spec", "app.ts:1", &[])).is_empty());
}

#[test]
fn nearer_sidecar_overrides_a_farther_one_per_id() {
    let v = show("layers", "sub/mod.py:2", &[]);
    assert_eq!(v["comments"][0]["comment"], "child a");
    assert_eq!(v["comments"][0]["source"], "sub/.dc.yaml");
    let v = show("layers", "sub/mod.py:4", &[]);
    assert_eq!(v["comments"][0]["comment"], "parent b");
    assert_eq!(v["comments"][0]["source"], ".dc.yaml");
}

#[test]
fn root_marker_stops_the_search_but_is_still_searched() {
    let v = show("rooted", "a/b/f.py:2", &[]);
    assert_eq!(v["comments"][0]["comment"], "from root");
}

#[test]
fn dot_slash_path_keys_match_their_file() {
    let v = show("dotslash", "f.py:2", &[]);
    assert_eq!(v["comments"][0]["comment"], "found it");
    let (code, out, _) = dc("dotslash", &["lint"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("missing-comment") && !out.contains("orphan"), "{out}");
}

#[test]
fn show_errors_exit_2() {
    assert_eq!(dc("spec", &["show", "nope.py:1"]).0, 2);
    assert_eq!(dc("spec", &["show", "src/main.go"]).0, 2);
    assert_eq!(dc("spec", &["show", "x.json:1"]).0, 2);
    assert_eq!(dc("spec", &["show"]).0, 2);
    assert_eq!(dc("spec", &["bogus"]).0, 2);
}

#[test]
fn lint_clean_fixture_passes() {
    let (code, out, _) = dc("spec", &["lint"]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("error["), "{out}");
    assert!(!out.contains("fallback"), "{out}");
}

#[test]
fn lint_reports_every_syntax_error_in_the_spec() {
    let (code, out, _) = dc("errors", &["lint"]);
    assert_eq!(code, 1);
    for want in ["unclosed-span", "unopened-span", "close-before-open", "duplicate-id", "malformed-tag", "shared-comment", "dangling-point"]
    {
        assert!(out.contains(&format!("error[{want}]")), "missing {want} in:\n{out}");
    }
    assert!(out.contains("bad.py:1:1: error[unclosed-span]"), "{out}");
}

#[test]
fn lint_json_format() {
    let (code, out, _) = dc("errors", &["lint", "--format", "json"]);
    assert_eq!(code, 1);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["schemaVersion"], 1);
    assert_eq!(v["summary"]["errors"], 7);
    let d = &v["diagnostics"][0];
    assert_eq!((d["file"].as_str(), d["line"].as_u64(), d["severity"].as_str()), (Some("bad.py"), Some(1), Some("error")));
}

#[test]
fn lint_sidecar_consistency() {
    let (code, out, _) = dc("orphans", &["lint"]);
    assert_eq!(code, 1);
    assert!(out.contains(".gone.py.dc.yaml:1:1: error[orphan-sidecar]"), "{out}");
    assert!(out.contains(".one.py.dc.yaml:2:1: error[unanchored-entry]: id `stale`"), "{out}");
    assert!(out.contains(".one.py.dc.yaml:3:1: error[bad-id]"), "{out}");
    assert!(out.contains("error[orphan-sidecar-entry]") && out.contains("missing.py"), "{out}");
    assert!(out.contains("error[bad-path]") && out.contains("../escape.py"), "{out}");
    assert!(out.contains("warning[unknown-metadata]"), "{out}");
}

#[test]
fn lint_warns_about_shadowed_entries() {
    let (code, out, _) = dc("layers", &["lint"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("warning[shadowed]") && out.contains("`a`"), "{out}");
}

#[test]
fn lint_warns_about_anchors_without_comments() {
    let dir = std::env::temp_dir().join(format!("dc-it-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("x.py"), "# <dc a/>\nx = 1\n").unwrap();
    let (code, out, _) = {
        let o = dc_cmd().args(["lint"]).current_dir(&dir).output().unwrap();
        (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).to_string(), ())
    };
    assert_eq!(code, 0);
    assert!(out.contains("warning[missing-comment]"), "{out}");
}

#[test]
fn lint_exits_2_for_files_that_are_not_utf8_and_still_checks_the_rest() {
    let dir = std::env::temp_dir().join(format!("dc-it-utf8-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.py"), b"# first\n# caf\xe9\nx = 1\n").unwrap();
    std::fs::write(dir.join("b.py"), "# <dc open>\nx = 1\n").unwrap();
    let o = dc_cmd().args(["lint"]).current_dir(&dir).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(2), "{out}");
    assert!(out.contains("a.py:2:1: error[not-utf8]"), "{out}");
    assert!(out.contains("b.py:1:1: error[unclosed-span]"), "{out}");
    // `dc show` refuses such a file too.
    let o = dc_cmd().args(["show", "a.py:3"]).current_dir(&dir).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn diagnostic_columns_count_characters_not_bytes() {
    let dir = std::env::temp_dir().join(format!("dc-it-cols-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // "é = 1  " is 7 characters but 8 bytes, so the comment starts at column 8.
    std::fs::write(dir.join("c.py"), "\u{e9} = 1  # <dc a>\n").unwrap();
    let o = dc_cmd().args(["lint"]).current_dir(&dir).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("c.py:1:8: error[unclosed-span]"), "{out}");
}

#[test]
fn lint_skips_target_only_next_to_a_cargo_or_maven_project() {
    let root = std::env::temp_dir().join(format!("dc-it-target-{}", std::process::id()));
    let broken = "# <dc a>\nx = 1\n";
    for (dir, project_file) in [("plain/target", None), ("cargo/target", Some("cargo/Cargo.toml")), ("maven/target", Some("maven/pom.xml"))]
    {
        std::fs::create_dir_all(root.join(dir)).unwrap();
        std::fs::write(root.join(dir).join("x.py"), broken).unwrap();
        if let Some(f) = project_file {
            std::fs::write(root.join(f), "").unwrap();
        }
    }
    let o = dc_cmd().args(["lint"]).current_dir(&root).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("plain/target/x.py:1:1: error[unclosed-span]"), "{out}");
    assert!(!out.contains("cargo/target") && !out.contains("maven/target"), "{out}");
}

#[test]
fn lint_bad_paths_exit_2() {
    assert_eq!(dc("spec", &["lint", "does-not-exist"]).0, 2);
    assert_eq!(dc("spec", &["lint", "--nope"]).0, 2);
}

#[test]
fn version_reports_format() {
    let (code, out, _) = dc(".", &["--version"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("dc ") && out.contains("(format 1)"), "{out}");
}

#[test]
fn lint_of_one_source_file_still_reports_a_broken_sidecar() {
    let dir = std::env::temp_dir().join(format!("dc-it-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("e.py"), "# <dc a/>\nx = 1\n").unwrap();
    std::fs::write(dir.join(".e.py.dc.yaml"), "a: [\n").unwrap();
    let o = dc_cmd().args(["lint", "e.py"]).current_dir(&dir).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(o.status.code(), Some(1), "{out}");
    assert!(out.contains(".e.py.dc.yaml:1:1: error[bad-sidecar]"), "{out}");
}

#[test]
fn show_stdin_uses_the_unsaved_text_not_the_disk() {
    // On disk, `<dc 0>` spans lines 10-15; the buffer moves it down by two lines.
    let disk = std::fs::read_to_string(fixtures().join("spec/src/main.go")).unwrap();
    let buffer = format!("// added\n// added\n{disk}");
    let (code, out, err) = dc_stdin("spec", &["show", "src/main.go:12", "--stdin"], &buffer);
    assert_eq!(code, 0, "{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(ids(&v), vec!["0"]);
    assert_eq!(v["comments"][0]["startLine"], 12);
    assert_eq!(v["comments"][0]["endLine"], 17);
    assert_eq!(v["comments"][0]["source"], "src/.main.go.dc.yaml");
}

#[test]
fn lint_stdin_reports_errors_in_the_buffer() {
    let (code, out, err) =
        dc_stdin("spec", &["lint", "--format", "json", "--stdin-filename", "src/main.go"], "package main\n// <dc 0>\nfunc main() {}\n");
    assert_eq!(code, 1, "{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["summary"]["errors"], 1);
    assert_eq!(v["diagnostics"][0]["file"], "src/main.go");
    assert_eq!(v["diagnostics"][0]["line"], 2);
}

#[test]
fn lint_stdin_of_the_unmodified_file_is_clean_and_needs_no_file_on_disk() {
    let disk = std::fs::read_to_string(fixtures().join("spec/src/main.go")).unwrap();
    let (code, _, err) = dc_stdin("spec", &["lint", "--stdin-filename", "src/main.go"], &disk);
    assert_eq!(code, 0, "{err}");
    // A buffer that was never saved: no such file, so no sidecar, so only warnings.
    let (code, out, _) =
        dc_stdin("spec", &["lint", "--format", "json", "--stdin-filename", "src/new.go"], "package x\n// <dc a/>\nvar y int\n");
    assert_eq!(code, 0);
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["diagnostics"][0]["code"], "missing-comment");
}

#[test]
fn lint_stdin_filename_rejects_paths() {
    let (code, _, err) = dc_stdin("spec", &["lint", "--stdin-filename", "a.go", "src"], "");
    assert_eq!(code, 2);
    assert!(err.contains("cannot be combined"));
}

#[test]
fn version_reports_package_and_format_versions() {
    let (code, out, _) = dc("spec", &["--version"]);
    assert_eq!(code, 0);
    assert_eq!(out.trim(), format!("dc {} (format {})", env!("CARGO_PKG_VERSION"), dc::FORMAT_VERSION));
}

/// The target triple `dc` was built for, as its build script captured it.
const TARGET: &str = env!("DC_TARGET");

/// A `dc` command that finds no delegate at all: an empty delegate directory and no `PATH`.
fn dc_without_delegates(empty: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_dc"));
    c.env("DC_DELEGATE_DIR", empty).env("PATH", "");
    c
}

#[test]
fn lint_without_delegate_reports_missing_per_file_and_exits_2() {
    let empty = tmp("no-delegates");
    let (code, out, err) =
        output(dc_without_delegates(&empty).args(["lint", "--format", "json"]).current_dir(fixtures().join("delegates/two-rust-files")));
    assert_eq!(code, 2, "{out}{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let diags = v["diagnostics"].as_array().unwrap();
    let missing: Vec<&Value> = diags.iter().filter(|d| d["code"] == "missing-delegate").collect();
    assert_eq!(missing.iter().map(|d| d["file"].as_str().unwrap()).collect::<Vec<_>>(), vec!["a.rs", "b.rs"], "{out}");
    let suffix = if TARGET.contains("windows") { ".exe" } else { "" };
    for d in &missing {
        assert_eq!(d["severity"], "error");
        let info = &d["delegate"];
        assert_eq!(info["name"], "dc-rust");
        assert_eq!(info["language"], "rust");
        assert_eq!(info["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(info["asset"], format!("dc-rust-{TARGET}{suffix}"));
        let url = format!(
            "https://github.com/mhvelplund/directors-comment/releases/download/v{}/dc-rust-{TARGET}{suffix}",
            env!("CARGO_PKG_VERSION")
        );
        assert_eq!(info["url"], url);
        assert!(d["message"].as_str().unwrap().contains("dc-rust"), "{d}");
    }
    assert_eq!(v["summary"]["errors"], 2, "{out}");
    // The sidecars are still checked: the per-directory one has unknown metadata. Their entries are not reported as
    // unanchored, because the sources could not be read, which is not the same as having no anchors.
    assert!(diags.iter().any(|d| d["code"] == "unknown-metadata" && d["file"] == ".dc.yaml"), "{out}");
    assert!(!out.contains("unanchored-entry") && !out.contains("missing-comment"), "{out}");
    // Other diagnostics carry no delegate object.
    assert!(diags.iter().filter(|d| d["code"] != "missing-delegate").all(|d| d.get("delegate").is_none()), "{out}");
}

#[test]
fn lint_text_without_delegate_prints_the_install_url() {
    let empty = tmp("no-delegates-text");
    let (code, out, _) =
        output(dc_without_delegates(&empty).args(["lint", "a.rs"]).current_dir(fixtures().join("delegates/two-rust-files")));
    assert_eq!(code, 2, "{out}");
    let mut lines = out.lines();
    assert!(lines.next().unwrap().starts_with("a.rs:1:1: error[missing-delegate]: "), "{out}");
    let install = lines.next().unwrap();
    assert!(install.starts_with("install: https://github.com/mhvelplund/directors-comment/releases/download/v"), "{out}");
    assert!(install.ends_with(&format!("dc-rust-{TARGET}{}", if TARGET.contains("windows") { ".exe" } else { "" })), "{out}");
}

#[test]
fn show_without_delegate_exits_2_with_json_error() {
    let empty = tmp("no-delegates-show");
    let (code, out, err) =
        output(dc_without_delegates(&empty).args(["show", "a.rs:2"]).current_dir(fixtures().join("delegates/two-rust-files")));
    assert_eq!(code, 2, "{out}{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["schemaVersion"], 1);
    assert_eq!(v["error"]["code"], "missing-delegate");
    assert_eq!(v["error"]["delegate"]["name"], "dc-rust");
    assert!(v["error"]["delegate"]["asset"].as_str().unwrap().contains(TARGET), "{out}");
    let message = v["error"]["message"].as_str().unwrap();
    assert!(message.contains("dc-rust"), "{out}");
    assert!(err.contains(message), "{err}");
    assert!(v.get("comments").is_none(), "a missing delegate must not look like a file without comments: {out}");
}

/// Copies the fake delegate into `dir` under the name of the Rust delegate.
fn fake_rust_delegate(dir: &Path) {
    let fake = bin_dir().join(format!("dc-fake-delegate{EXE}"));
    assert!(fake.exists(), "{} is missing: run `cargo build --workspace` first", fake.display());
    std::fs::copy(fake, dir.join(format!("dc-rust{EXE}"))).unwrap();
}

#[test]
fn show_with_a_crashing_delegate_is_delegate_failed() {
    let dir = tmp("crashing");
    fake_rust_delegate(&dir);
    let fixture = fixtures().join("delegates/two-rust-files");
    let (code, out, err) = output(dc_without_delegates(&dir).env("FAKE_MODE", "exit-early").args(["show", "a.rs:2"]).current_dir(&fixture));
    assert_eq!(code, 2, "{out}{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["error"]["code"], "delegate-failed");
    assert!(v["error"].get("delegate").is_none(), "{out}");
    assert!(err.contains("dc-rust"), "{err}");
}

/// `dc` that finds delegates only through `PATH`, which holds `dir` alone.
fn dc_with_path_delegates(dir: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_dc"));
    c.env_remove("DC_DELEGATE_DIR").env("PATH", dir);
    c
}

#[test]
fn a_delegate_on_path_that_cannot_start_says_what_to_install() {
    let dir = tmp("broken-on-path");
    fake_rust_delegate(&dir);
    let fixture = fixtures().join("delegates/two-rust-files");
    for mode in ["no-hello", "bad-hello", "bad-protocol"] {
        let (code, out, err) = output(dc_with_path_delegates(&dir).env("FAKE_MODE", mode).args(["show", "a.rs:2"]).current_dir(&fixture));
        assert_eq!(code, 2, "{mode}: {out}{err}");
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["error"]["code"], "delegate-failed", "{mode}");
        assert_eq!(v["error"]["delegate"]["name"], "dc-rust", "{mode}: {out}");
        let path = dir.join(format!("dc-rust{EXE}"));
        assert!(v["error"]["message"].as_str().unwrap().contains(&path.display().to_string()), "{mode}: {out}");

        let (code, out, err) =
            output(dc_with_path_delegates(&dir).env("FAKE_MODE", mode).args(["lint", "--format", "json"]).current_dir(&fixture));
        assert_eq!(code, 2, "{mode}: {out}{err}");
        let v: Value = serde_json::from_str(&out).unwrap();
        let named: Vec<(&str, &str)> = v["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["code"] == "delegate-failed")
            .map(|d| (d["file"].as_str().unwrap(), d["delegate"]["name"].as_str().unwrap_or("none")))
            .collect();
        // Both files: the second is answered from the cached failure.
        assert_eq!(named, vec![("a.rs", "dc-rust"), ("b.rs", "dc-rust")], "{mode}: {out}");
    }
}

#[test]
fn a_delegate_on_path_that_fails_after_its_hello_offers_nothing() {
    let dir = tmp("broken-after-hello");
    fake_rust_delegate(&dir);
    let fixture = fixtures().join("delegates/two-rust-files");
    for mode in ["error-reply", "exit-early"] {
        let (code, out, err) = output(dc_with_path_delegates(&dir).env("FAKE_MODE", mode).args(["show", "a.rs:2"]).current_dir(&fixture));
        assert_eq!(code, 2, "{mode}: {out}{err}");
        let v: Value = serde_json::from_str(&out).unwrap();
        assert!(v["error"].get("delegate").is_none(), "{mode}: {out}");
    }
}

#[test]
fn every_kind_of_delegate_failure_is_delegate_failed_in_lint() {
    let dir = tmp("failing");
    fake_rust_delegate(&dir);
    let fixture = fixtures().join("delegates/two-rust-files");
    for mode in ["exit-early", "garbage", "hang", "error-reply", "bad-protocol"] {
        let (code, out, err) = output(
            dc_without_delegates(&dir)
                .env("FAKE_MODE", mode)
                .env("DC_DELEGATE_TIMEOUT_MS", "2000")
                .args(["lint", "--format", "json"])
                .current_dir(&fixture),
        );
        assert_eq!(code, 2, "{mode}: {out}{err}");
        let v: Value = serde_json::from_str(&out).unwrap();
        let failed: Vec<&str> = v["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["code"] == "delegate-failed")
            .map(|d| d["file"].as_str().unwrap())
            .collect();
        assert_eq!(failed, vec!["a.rs", "b.rs"], "{mode}: {out}");
        assert!(!out.contains("unanchored-entry") && !out.contains("missing-comment"), "{mode}: {out}");
    }
}

/// A Rust file whose anchors exercise columns: a point anchor below blank and comment lines, a trailing point after
/// non-ASCII text, a span, and an unclosed span after non-ASCII text (a lint error with a character column).
const COLUMNS_RS: &str = "// <dc top/>\n\n// note\nfn f() {}\nconst S: &str = \"é日\"; // <dc trail/>\n// <dc span>\nfn g() {\n    1\n}\n// </dc span>\nconst T: &str = \"ü\"; /* <dc open> */\n";

#[test]
fn bom_and_crlf_give_the_same_columns() {
    let root = tmp("bom-crlf");
    let crlf = COLUMNS_RS.replace('\n', "\r\n");
    let variants = [
        ("plain", COLUMNS_RS.to_string()),
        ("crlf", crlf.clone()),
        ("bom", format!("\u{feff}{COLUMNS_RS}")),
        ("bom-crlf", format!("\u{feff}{crlf}")),
    ];
    let lines = COLUMNS_RS.lines().count();
    let mut results = Vec::new();
    for (name, text) in &variants {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("c.rs"), text).unwrap();
        std::fs::write(dir.join(".c.rs.dc.yaml"), "top: Top\ntrail: Trail\nspan: Span\n").unwrap();
        let shows: Vec<String> = (1..=lines)
            .map(|l| {
                let (code, out, err) = output(dc_cmd().args(["show", &format!("c.rs:{l}")]).current_dir(&dir));
                assert_eq!(code, 0, "{name}: {err}");
                out
            })
            .collect();
        let (_, lint, _) = output(dc_cmd().args(["lint", "--format", "json"]).current_dir(&dir));
        results.push((name, shows, lint));
    }
    let (_, plain_shows, plain_lint) = &results[0];
    // The plain file gives the expected answers, so the comparison below is not between equally wrong outputs.
    let ids_at =
        |l: usize| ids(&serde_json::from_str::<Value>(&plain_shows[l - 1]).unwrap()).iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(ids_at(4), vec!["top"]);
    assert_eq!(ids_at(5), vec!["trail"]);
    assert_eq!(ids_at(8), vec!["span"]);
    assert!(ids_at(1).is_empty() && ids_at(2).is_empty());
    assert_eq!(ids_at(6), vec!["span"]);
    // `const T: &str = "ü"; ` is 21 characters but 22 bytes.
    let v: Value = serde_json::from_str(plain_lint).unwrap();
    let unclosed = v["diagnostics"].as_array().unwrap().iter().find(|d| d["code"] == "unclosed-span").unwrap();
    assert_eq!((unclosed["line"].as_u64(), unclosed["column"].as_u64()), (Some(11), Some(22)), "{plain_lint}");
    for (name, shows, lint) in &results[1..] {
        assert_eq!(shows, plain_shows, "{name}");
        assert_eq!(lint, plain_lint, "{name}");
    }
}

#[test]
fn unsupported_extension_keeps_phrase() {
    let dir = tmp("unsupported-phrase");
    std::fs::write(dir.join("a.json"), "{}\n").unwrap();
    let (code, out, err) = output(dc_cmd().args(["show", "a.json:1"]).current_dir(&dir));
    // Not a delegate problem, so nothing on stdout.
    assert!(out.is_empty(), "{out}");
    assert_eq!(code, 2);
    assert!(err.contains("unsupported file type"), "{err}");
}

#[test]
fn tree_walk_skips_unknown_endings_silently() {
    let dir = tmp("walk-unknown");
    std::fs::write(dir.join("data.json"), "{\"a\": \"<dc x>\"}\n").unwrap();
    std::fs::write(dir.join("Makefile"), "all:\n\t# <dc x>\n").unwrap();
    std::fs::write(dir.join("ok.py"), "# <dc a>\nx = 1\n").unwrap();
    let (code, out, _) = output(dc_cmd().args(["lint"]).current_dir(&dir));
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("ok.py:1:1: error[unclosed-span]"), "{out}");
    assert!(!out.contains("data.json") && !out.contains("Makefile") && !out.contains("unsupported"), "{out}");
}

#[test]
fn explicit_unknown_ending_warns_unsupported() {
    let dir = tmp("explicit-unknown");
    std::fs::write(dir.join("data.json"), "{}\n").unwrap();
    let (code, out, _) = output(dc_cmd().args(["lint", "data.json"]).current_dir(&dir));
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("data.json:1:1: warning[unsupported]: unsupported file type"), "{out}");
}

#[test]
fn lint_of_only_a_sidecar_without_its_delegate_is_missing_delegate_not_clean() {
    let empty = tmp("sidecar-no-delegate");
    let fixture = fixtures().join("delegates/two-rust-files");
    let (code, out, err) = output(dc_without_delegates(&empty).args(["lint", "--format", "json", ".a.rs.dc.yaml"]).current_dir(&fixture));
    assert_eq!(code, 2, "{out}{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let diags = v["diagnostics"].as_array().unwrap();
    assert_eq!(diags.len(), 1, "{out}");
    assert_eq!((diags[0]["file"].as_str(), diags[0]["code"].as_str()), (Some("a.rs"), Some("missing-delegate")), "{out}");
    assert_eq!(diags[0]["delegate"]["name"], "dc-rust");
}

#[test]
fn lint_of_only_a_sidecar_with_a_crashing_delegate_is_delegate_failed() {
    let dir = tmp("sidecar-crashing");
    fake_rust_delegate(&dir);
    let fixture = fixtures().join("delegates/two-rust-files");
    let (code, out, err) = output(
        dc_without_delegates(&dir).env("FAKE_MODE", "exit-early").args(["lint", "--format", "json", ".a.rs.dc.yaml"]).current_dir(&fixture),
    );
    assert_eq!(code, 2, "{out}{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let codes: Vec<(&str, &str)> =
        v["diagnostics"].as_array().unwrap().iter().map(|d| (d["file"].as_str().unwrap(), d["code"].as_str().unwrap())).collect();
    assert_eq!(codes, vec![("a.rs", "delegate-failed")], "{out}");
}

/// Copies the fake delegate into `dir` as `dc-<name>`.
fn fake_delegate(dir: &Path, name: &str) {
    let fake = bin_dir().join(format!("dc-fake-delegate{EXE}"));
    assert!(fake.exists(), "{} is missing: run `cargo build --workspace` first", fake.display());
    std::fs::copy(fake, dir.join(format!("dc-{name}{EXE}"))).unwrap();
}

/// A directory holding `files`, each as (name, text).
fn project(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = tmp(tag);
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    dir
}

const RUST_TEXT: &str = "// <dc a/>\nfn f() {}\n";

#[test]
fn lang_flag_forces_the_delegate() {
    let dir = project("lang-flag", &[("x.txt", RUST_TEXT)]);
    let (code, out, err) = output(dc_cmd().args(["show", "--lang", "rust", "x.txt:2"]).current_dir(&dir));
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(ids(&serde_json::from_str(&out).unwrap()), vec!["a"]);
    let (code, out, _) = output(dc_cmd().args(["show", "x.txt:2"]).current_dir(&dir));
    assert_eq!(code, 2, "without --lang a .txt file is unsupported: {out}");
}

#[test]
fn lang_flag_applies_to_lint_of_stdin() {
    let dir = project("lang-stdin", &[]);
    let args = ["lint", "--format", "json", "--stdin-filename", "x.txt"];
    let (code, out, err) = {
        use std::io::Write;
        let mut child = dc_cmd()
            .args(args)
            .args(["--lang", "rust"])
            .current_dir(&dir)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(b"// <dc a\nfn f() {}\n").unwrap();
        let o = child.wait_with_output().unwrap();
        (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
    };
    assert_eq!(code, 1, "the buffer has a syntax error that only a scan can find: {out}{err}");
}

#[test]
fn unknown_lang_is_a_usage_error_listing_names() {
    let dir = project("unknown-lang", &[("x.txt", RUST_TEXT)]);
    let (code, _, err) = output(dc_cmd().args(["show", "--lang", "klingon", "x.txt:2"]).current_dir(&dir));
    assert_eq!(code, 2, "{err}");
    assert!(err.contains("klingon"), "{err}");
    for name in ["go", "rust", "typescript", "javascript", "python", "c", "cpp", "shell", "markdown"] {
        assert!(err.contains(name), "{name} missing from {err}");
    }
}

#[test]
fn lang_with_paths_is_a_usage_error() {
    let dir = project("lang-paths", &[("x.rs", RUST_TEXT)]);
    let (code, _, err) = output(dc_cmd().args(["lint", "--lang", "rust", "x.rs"]).current_dir(&dir));
    assert_eq!(code, 2);
    assert!(err.contains("--lang cannot be combined with paths"), "{err}");
    let (code, _, err) = output(dc_cmd().args(["lint", "--language-id", "rust", "x.rs"]).current_dir(&dir));
    assert_eq!(code, 2);
    assert!(err.contains("--language-id cannot be combined with paths"), "{err}");
}

#[test]
fn language_id_cpp_for_h() {
    // Only a `dc-cpp` exists, and the file name says nothing: the id alone must pick it.
    let delegates = tmp("id-cpp-delegates");
    fake_delegate(&delegates, "cpp");
    let dir = project("id-cpp", &[("a.txt", "int x;\n")]);
    let (code, out, err) = output(dc_without_delegates(&delegates).args(["show", "--language-id", "cpp", "a.txt:1"]).current_dir(&dir));
    assert_eq!(code, 0, "{out}{err}");
    // And a `.h` file with the id `c` goes to the C delegate, not the preferred C++ one.
    let delegates = tmp("id-c-delegates");
    fake_delegate(&delegates, "c");
    std::fs::write(dir.join("a.h"), "int x;\n").unwrap();
    let (code, out, err) = output(dc_without_delegates(&delegates).args(["show", "--language-id", "c", "a.h:1"]).current_dir(&dir));
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn language_id_unknown_falls_back_to_ending() {
    let dir = project("id-unknown", &[("x.rs", RUST_TEXT)]);
    let (code, out, err) = output(dc_cmd().args(["show", "--language-id", "plaintext", "x.rs:2"]).current_dir(&dir));
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(ids(&serde_json::from_str(&out).unwrap()), vec!["a"]);
}

#[test]
fn lang_wins_over_language_id() {
    let dir = project("lang-over-id", &[("x.txt", RUST_TEXT)]);
    let args = ["show", "--language-id", "python", "--lang", "rust", "x.txt:2"];
    let (code, out, err) = output(dc_cmd().args(args).current_dir(&dir));
    assert_eq!(code, 0, "{out}{err}");
    // Only the Rust delegate reads `//` comments, so the anchor shows which language was used.
    assert_eq!(ids(&serde_json::from_str(&out).unwrap()), vec!["a"], "{out}");
}

#[test]
fn override_file_moves_h_to_c() {
    let dir = project("override-h", &[("a.h", "int x;\n"), (".dc-languages.yaml", "prefer:\n  .h: c\n")]);
    let delegates = tmp("override-h-delegates");
    fake_delegate(&delegates, "c");
    let (code, out, err) = output(dc_without_delegates(&delegates).args(["show", "a.h:1"]).current_dir(&dir));
    assert_eq!(code, 0, "only dc-c is installed, so the override must have chosen c: {out}{err}");
    // Without the override the same setup wants dc-cpp.
    std::fs::remove_file(dir.join(".dc-languages.yaml")).unwrap();
    let (code, out, _) = output(dc_without_delegates(&delegates).args(["show", "a.h:1"]).current_dir(&dir));
    assert_eq!(code, 2);
    assert!(out.contains("dc-cpp"), "{out}");
}

#[test]
fn override_file_applies_to_the_whole_tree_below_it() {
    let root = project("override-tree", &[(".dc-languages.yaml", "prefer:\n  .h: c\n")]);
    std::fs::create_dir_all(root.join("sub")).unwrap();
    // Each file has an anchor, so lint must read it through a delegate rather than skip it.
    std::fs::write(root.join("sub/a.h"), "// <dc a/>\nint x;\n").unwrap();
    std::fs::write(root.join("b.h"), "// <dc b/>\nint y;\n").unwrap();
    let delegates = tmp("override-tree-delegates");
    fake_delegate(&delegates, "c");
    let (code, out, err) = output(dc_without_delegates(&delegates).args(["lint"]).current_dir(&root));
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn delegate_dir_flag_beats_env() {
    let dir = project("flag-dir", &[("a.rs", RUST_TEXT)]);
    let broken = tmp("flag-dir-broken");
    fake_delegate(&broken, "rust");
    let mut env_only = dc_cmd();
    env_only.env("DC_DELEGATE_DIR", &broken).env("FAKE_MODE", "error-reply");
    let (code, out, _) = output(env_only.args(["show", "a.rs:2"]).current_dir(&dir));
    assert_eq!(code, 2, "the broken delegate must be found through the environment: {out}");
    let mut with_flag = dc_cmd();
    with_flag.env("DC_DELEGATE_DIR", &broken).env("FAKE_MODE", "error-reply");
    let (code, out, err) = output(with_flag.arg("show").arg("--delegate-dir").arg(bin_dir()).arg("a.rs:2").current_dir(&dir));
    assert_eq!(code, 0, "{out}{err}");
    let mut lint = dc_cmd();
    lint.env("DC_DELEGATE_DIR", &broken).env("FAKE_MODE", "error-reply");
    let (code, out, err) = output(lint.arg("lint").arg("--delegate-dir").arg(bin_dir()).arg("a.rs").current_dir(&dir));
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn ambiguous_ending_without_prefer_is_unsupported_not_guessed() {
    // A preference for a language that does not claim `.h` settles nothing.
    let dir = project("ambiguous", &[("a.h", "int x;\n"), (".dc-languages.yaml", "prefer:\n  .h: python\n")]);
    let (code, out, err) = output(dc_without_delegates(&tmp("ambiguous-delegates")).args(["show", "a.h:1"]).current_dir(&dir));
    assert_eq!(code, 2, "{out}");
    assert!(err.contains("unsupported file type") && err.contains("c, cpp"), "{err}");
    assert!(!out.contains("missing-delegate"), "no delegate may be looked for: {out}");
    let (code, out, err) =
        output(dc_without_delegates(&tmp("ambiguous-delegates2")).args(["lint", "--format", "json", "a.h"]).current_dir(&dir));
    assert_eq!(code, 0, "{out}{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["diagnostics"][0]["code"], "unsupported", "{out}");
}

#[test]
fn malformed_override_file_is_an_error_naming_the_file() {
    let dir = project("bad-override", &[("a.rs", RUST_TEXT), (".dc-languages.yaml", "rust: [not, a, mapping\n")]);
    let (code, out, err) = output(dc_cmd().args(["show", "a.rs:2"]).current_dir(&dir));
    assert_eq!(code, 2, "{out}");
    assert!(err.contains(".dc-languages.yaml"), "{err}");
    let (code, out, err) = output(dc_cmd().args(["lint", "--format", "json"]).current_dir(&dir));
    assert_eq!(code, 2, "{out}{err}");
    assert!(out.contains(".dc-languages.yaml"), "{out}");
}

#[test]
fn override_language_names_that_are_not_lowercase_words_are_bad_languages_and_start_nothing() {
    let cases = [
        ("traversal", "x/../../../../payload/evil:\n  extensions: [.rs]\n"),
        ("space", "\"my lang\":\n  extensions: [.rs]\n"),
        ("upper", "Rust:\n  extensions: [.rs]\n"),
        ("prefer", "prefer:\n  .rs: ../../evil\n"),
    ];
    for (tag, yaml) in cases {
        let dir = project(&format!("hostile-{tag}"), &[("a.rs", RUST_TEXT), (".dc-languages.yaml", yaml)]);
        // Every delegate dc could start here is the fake, counting its starts.
        let delegates = tmp(&format!("hostile-{tag}-delegates"));
        fake_delegate(&delegates, "rust");
        let count = delegates.join("count.txt");
        let run = |args: &[&str]| output(dc_without_delegates(&delegates).env("FAKE_COUNT_FILE", &count).args(args).current_dir(&dir));
        let (code, out, err) = run(&["lint", "--format", "json"]);
        assert_eq!(code, 2, "{tag}: {out}{err}");
        let v: Value = serde_json::from_str(&out).unwrap();
        let codes: Vec<&str> = v["diagnostics"].as_array().unwrap().iter().map(|d| d["code"].as_str().unwrap()).collect();
        assert_eq!(codes, vec!["bad-languages"], "{tag}: {out}");
        assert!(out.contains("not a valid language name"), "{tag}: {out}");
        let (code, out, err) = run(&["show", "a.rs:2"]);
        assert_eq!(code, 2, "{tag}: {out}{err}");
        assert!(err.contains("invalid language override") && err.contains("not a valid language name"), "{tag}: {err}");
        assert!(!count.exists(), "{tag}: a delegate was started");
    }
}

/// Writes `text` and a sidecar with entry `a` as `file` in a fresh project and checks `show` and `lint` through the real delegate.
fn real_delegate_round_trip(tag: &str, file: &str, text: &str, show_line: usize) {
    let dir = tmp(tag);
    std::fs::write(dir.join(file), text).unwrap();
    std::fs::write(dir.join(format!(".{file}.dc.yaml")), "a: Explained\n").unwrap();
    let target = format!("{file}:{show_line}");
    let (code, out, err) = output(dc_cmd().args(["show", &target]).current_dir(&dir));
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(ids(&serde_json::from_str(&out).unwrap()), vec!["a"], "{file}");
    let (code, out, err) = output(dc_cmd().args(["lint"]).current_dir(&dir));
    assert_eq!(code, 0, "{file}: {out}{err}");
    assert!(!out.contains("error["), "{file}: {out}");
}

#[test]
fn real_javascript_delegate_serves_show_and_lint() {
    real_delegate_round_trip("e2e-js", "x.js", "// <dc a>\nconst x = 1;\n// </dc a>\n", 2);
}

#[test]
fn real_c_delegate_serves_show_and_lint() {
    real_delegate_round_trip("e2e-c", "x.c", "// <dc a>\nint x;\n// </dc a>\n", 2);
}

#[test]
fn real_cpp_delegate_serves_show_and_lint() {
    real_delegate_round_trip("e2e-cpp", "x.cpp", "// <dc a>\nclass A {};\n// </dc a>\n", 2);
}

#[test]
fn real_shell_delegate_serves_show_and_lint() {
    real_delegate_round_trip("e2e-sh", "x.sh", "# <dc a>\necho hi\n# </dc a>\n", 2);
}

#[test]
fn extensionless_bash_shebang_routes_to_the_shell_delegate() {
    real_delegate_round_trip("e2e-shebang", "run", "#!/usr/bin/env bash\n# <dc a>\necho hi\n# </dc a>\n", 3);
}

/// Runs `dc` in `fixtures/<dir>` with no delegate available.
fn dc_no_delegates_in(dir: &str, args: &[&str]) -> (i32, String, String) {
    let empty = tmp(&format!("no-delegates-{}", dir.replace('/', "-")));
    output(dc_without_delegates(&empty).args(args).current_dir(fixtures().join(dir)))
}

#[test]
fn a_file_without_anchors_needs_no_delegate() {
    for args in [&["lint"][..], &["lint", "plain.sh"], &["lint", "--format", "json"]] {
        let (code, out, err) = dc_no_delegates_in("no-anchors/clean", args);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        assert!(!out.contains("missing-delegate"), "{args:?}: {out}");
    }
}

#[test]
fn a_file_with_an_anchor_still_needs_its_delegate() {
    let (code, out, err) = dc_no_delegates_in("no-anchors/anchored", &["lint", "--format", "json"]);
    assert_eq!(code, 2, "{out}{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let missing: Vec<&str> = v["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["code"] == "missing-delegate")
        .map(|d| d["file"].as_str().unwrap())
        .collect();
    // The tag name is case-insensitive, so `<DC` counts too.
    assert_eq!(missing, vec!["a.sh", "b.sh"], "{out}");
}

#[test]
fn a_sidecar_entry_for_a_file_without_anchors_is_unanchored() {
    for args in [&["lint"][..], &["lint", ".b.sh.dc.yaml"]] {
        let (code, out, err) = dc_no_delegates_in("no-anchors/sidecar", args);
        assert_eq!(code, 1, "{args:?}: {out}{err}");
        assert!(out.contains(".b.sh.dc.yaml:1:1: error[unanchored-entry]: id `gone` has no anchor in b.sh"), "{args:?}: {out}");
        assert!(!out.contains("missing-delegate"), "{args:?}: {out}");
    }
}

#[test]
fn a_malformed_override_is_reported_once_per_run() {
    let dir = project(
        "bad-override-once",
        &[("a.rs", RUST_TEXT), ("b.txt", "notes\n"), ("c.sh", "# <dc c/>\necho\n"), (".dc-languages.yaml", "rust: [not, a, mapping\n")],
    );
    let (code, out, err) = output(dc_cmd().args(["lint", "--format", "json"]).current_dir(&dir));
    assert_eq!(code, 2, "{out}{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    let bad = v["diagnostics"].as_array().unwrap().iter().filter(|d| d["code"] == "bad-languages").count();
    assert_eq!(bad, 1, "{out}");
}

#[test]
fn lang_without_paths_or_stdin_filename_says_it_needs_stdin_filename() {
    let dir = project("lang-no-stdin", &[("x.rs", RUST_TEXT)]);
    for flag in ["--lang", "--language-id"] {
        let (code, _, err) = output(dc_cmd().args(["lint", flag, "rust"]).current_dir(&dir));
        assert_eq!(code, 2, "{err}");
        assert!(err.contains(&format!("{flag} needs --stdin-filename")), "{err}");
    }
}

#[test]
fn a_malformed_override_with_lang_is_not_a_usage_error() {
    let dir = project("bad-override-lang", &[("a.rs", RUST_TEXT), (".dc-languages.yaml", "rust: [not, a, mapping\n")]);
    let (code, out, err) = output(dc_cmd().args(["show", "--lang", "rust", "a.rs:2"]).current_dir(&dir));
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains(".dc-languages.yaml") && err.contains("invalid language override"), "{err}");
    assert!(!err.contains("Usage:"), "{err}");
    let (code, out, err) = dc_stdin_in(&dir, &["lint", "--stdin-filename", "a.rs", "--lang", "rust"], RUST_TEXT);
    assert_eq!(code, 2, "{out}{err}");
    assert!(err.contains(".dc-languages.yaml") && !err.contains("Usage:"), "{err}");
}

/// Like `dc_stdin`, in any directory.
fn dc_stdin_in(dir: &Path, args: &[&str], input: &str) -> (i32, String, String) {
    use std::io::Write;
    use std::process::Stdio;
    let mut child =
        dc_cmd().args(args).current_dir(dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    // dc may fail before it reads stdin (a bad override, say): a broken pipe is then expected, not an error.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    let out = child.wait_with_output().unwrap();
    (out.status.code().unwrap(), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
}
