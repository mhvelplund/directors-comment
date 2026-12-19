//! End-to-end tests of the `dc` binary against fixtures that mirror the
//! examples in docs/specification.md.

use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Runs `dc` inside a fixture directory. Returns (exit code, stdout, stderr).
fn dc(dir: &str, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_dc")).args(args).current_dir(fixtures().join(dir)).output().unwrap();
    (out.status.code().unwrap(), String::from_utf8_lossy(&out.stdout).into(), String::from_utf8_lossy(&out.stderr).into())
}

/// Like `dc`, but feeds `input` on stdin.
fn dc_stdin(dir: &str, args: &[&str], input: &str) -> (i32, String, String) {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_dc"))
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
fn show_overlapping_spans_in_the_fallback_and_reports_it() {
    let v = show("spec", "overlap.py:5", &[]);
    assert_eq!(ids(&v), vec!["gamma", "beta"]);
    assert_eq!(v["comments"][0]["source"], ".dc.yaml");
    assert!(v["warnings"][0].as_str().unwrap().contains("fallback"));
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
    // Only the fallback notices: no errors.
    assert!(!out.contains("error["), "{out}");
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
        let o = Command::new(env!("CARGO_BIN_EXE_dc")).args(["lint"]).current_dir(&dir).output().unwrap();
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
    let o = Command::new(env!("CARGO_BIN_EXE_dc")).args(["lint"]).current_dir(&dir).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(2), "{out}");
    assert!(out.contains("a.py:2:1: error[not-utf8]"), "{out}");
    assert!(out.contains("b.py:1:1: error[unclosed-span]"), "{out}");
    // `dc show` refuses such a file too.
    let o = Command::new(env!("CARGO_BIN_EXE_dc")).args(["show", "a.py:3"]).current_dir(&dir).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn diagnostic_columns_count_characters_not_bytes() {
    let dir = std::env::temp_dir().join(format!("dc-it-cols-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // "é = 1  " is 7 characters but 8 bytes, so the comment starts at column 8.
    std::fs::write(dir.join("c.py"), "\u{e9} = 1  # <dc a>\n").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_dc")).args(["lint"]).current_dir(&dir).output().unwrap();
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
    let o = Command::new(env!("CARGO_BIN_EXE_dc")).args(["lint"]).current_dir(&root).output().unwrap();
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
    let o = Command::new(env!("CARGO_BIN_EXE_dc")).args(["lint", "e.py"]).current_dir(&dir).output().unwrap();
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
