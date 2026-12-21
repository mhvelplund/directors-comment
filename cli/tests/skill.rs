//! Checks for the agent skill: the scenarios in docs/skill-scenarios and the size of the skill itself.
//!
//! The scenarios are lint-clean before and after, and the reference end state meets `expect.txt`. An agent's own
//! result is checked with `DC_SCENARIO=<name> DC_SCENARIO_RESULT=<dir> cargo test --test skill result`.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn scenarios() -> PathBuf {
    repo().join("docs/skill-scenarios")
}

fn skill_dir() -> PathBuf {
    repo().join("skills/directors-comments")
}

fn commentary_dir() -> PathBuf {
    repo().join("skills/directors-commentary")
}

fn scenario_names() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(scenarios())
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert!(!names.is_empty(), "no scenarios found");
    names
}

/// Problems `dc lint` reports in `dir` (errors and warnings); empty when the directory is clean.
fn lint_problems(dir: &Path) -> Vec<String> {
    let bin = Path::new(env!("CARGO_BIN_EXE_dc"));
    // The delegates are built next to `dc`; PATH only finds them when the build used the default target directory.
    let out = Command::new(bin)
        .env("DC_DELEGATE_DIR", bin.parent().unwrap())
        .args(["lint", "--format", "json"])
        .current_dir(dir)
        .output()
        .unwrap();
    let json: Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("dc lint in {} gave no JSON ({e}): {}", dir.display(), String::from_utf8_lossy(&out.stderr)));
    json["diagnostics"].as_array().unwrap().iter().map(|d| d.to_string()).collect()
}

/// Applies the directives of an `expect.txt` to the repository in `dir`; returns the violations.
fn check_expectations(expect: &str, dir: &Path) -> Vec<String> {
    let mut violations = Vec::new();
    for (n, line) in expect.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let (directive, rest) = line.split_once(' ').unwrap_or((line, ""));
        let (path, text) = rest.split_once(' ').unwrap_or((rest, ""));
        let file = dir.join(path);
        let content = fs::read_to_string(&file).ok();
        let fail = |why: &str| format!("expect.txt:{}: {line}: {why}", n + 1);
        match (directive, content) {
            ("absent", None) => {}
            ("absent", Some(_)) => violations.push(fail("file exists")),
            (_, None) => violations.push(fail("file is missing")),
            ("must-contain", Some(c)) if !c.contains(text) => violations.push(fail("text not found")),
            ("must-not-contain", Some(c)) if c.contains(text) => violations.push(fail("text found")),
            ("count", Some(c)) => {
                let (count, text) = text.split_once(' ').unwrap_or((text, ""));
                let want: usize = count.parse().unwrap_or_else(|_| panic!("expect.txt:{}: bad count", n + 1));
                let got = c.matches(text).count();
                if got != want {
                    violations.push(fail(&format!("found {got} times, want {want}")));
                }
            }
            ("must-contain" | "must-not-contain", Some(_)) => {}
            (other, Some(_)) => panic!("expect.txt:{}: unknown directive {other}", n + 1),
        }
    }
    violations
}

#[test]
fn scenarios_are_complete() {
    for name in scenario_names() {
        for part in ["task.md", "expect.txt", "before", "after"] {
            assert!(scenarios().join(&name).join(part).exists(), "{name} lacks {part}");
        }
    }
}

#[test]
fn scenario_starting_points_are_lint_clean() {
    for name in scenario_names() {
        let problems = lint_problems(&scenarios().join(&name).join("before"));
        assert!(problems.is_empty(), "{name}/before: {problems:?}");
    }
}

#[test]
fn scenario_end_states_meet_expectations() {
    for name in scenario_names() {
        let dir = scenarios().join(&name);
        let problems = lint_problems(&dir.join("after"));
        assert!(problems.is_empty(), "{name}/after: {problems:?}");
        let violations = check_expectations(&fs::read_to_string(dir.join("expect.txt")).unwrap(), &dir.join("after"));
        assert!(violations.is_empty(), "{name}/after: {violations:#?}");
    }
}

#[test]
fn checker_rejects_a_broken_end_state() {
    // The unmodified starting point of `edit-in-span` still says 5 seconds, so it must fail its own expectations.
    let dir = scenarios().join("edit-in-span");
    let violations = check_expectations(&fs::read_to_string(dir.join("expect.txt")).unwrap(), &dir.join("before"));
    assert!(!violations.is_empty());
}

/// Checks an agent's result: `DC_SCENARIO=<name> DC_SCENARIO_RESULT=<dir>`. Does nothing when they are not set.
#[test]
fn result() {
    let (name, result) = match (std::env::var("DC_SCENARIO"), std::env::var("DC_SCENARIO_RESULT")) {
        (Ok(name), Ok(result)) => (name, result),
        (Err(_), Err(_)) => return,
        _ => panic!("set both DC_SCENARIO and DC_SCENARIO_RESULT, or neither"),
    };
    let result = PathBuf::from(result);
    let problems = lint_problems(&result);
    assert!(problems.is_empty(), "dc lint: {problems:?}");
    let expect = fs::read_to_string(scenarios().join(&name).join("expect.txt")).unwrap();
    let violations = check_expectations(&expect, &result);
    assert!(violations.is_empty(), "{violations:#?}");
}

/// SKILL.md is loaded into the agent's context whenever the skill applies, so it has a budget. The reference files are
/// read on demand and are only reported.
#[test]
fn skill_stays_small() {
    const SKILL_BUDGET: u64 = 6_000;
    for dir in [skill_dir(), commentary_dir()] {
        let skill = fs::metadata(dir.join("SKILL.md")).unwrap().len();
        let references: u64 = fs::read_dir(dir.join("references")).unwrap().map(|e| e.unwrap().metadata().unwrap().len()).sum();
        println!("{}: SKILL.md {skill} bytes; references: {references} bytes", dir.display());
        assert!(skill <= SKILL_BUDGET, "{}/SKILL.md is {skill} bytes, budget {SKILL_BUDGET}: move detail to references/", dir.display());
    }
}

/// The companion skill must point at the reference skill, keep the stop-and-ask rule, and link only files that exist.
#[test]
fn commentary_skill_is_wired() {
    // Windows checkouts may convert line endings.
    let skill = fs::read_to_string(commentary_dir().join("SKILL.md")).unwrap().replace("\r\n", "\n");
    assert!(skill.starts_with("---\nname: directors-commentary\n"), "front matter name must be directors-commentary");
    assert!(skill.contains("`directors-comments`"), "SKILL.md does not point at the directors-comments skill");
    assert!(skill.contains("stop and ask"), "SKILL.md lost the stop-and-ask rule");
    let mut links = 0;
    for part in skill.split("references/").skip(1) {
        let name: String = part.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')).collect();
        let name = name.trim_end_matches('.');
        assert!(commentary_dir().join("references").join(name).is_file(), "SKILL.md links references/{name}, which does not exist");
        links += 1;
    }
    assert!(links > 0, "SKILL.md links no reference files");
    let reference = fs::read_to_string(skill_dir().join("SKILL.md")).unwrap();
    assert!(reference.contains("directors-commentary"), "directors-comments does not mention the companion skill");
}

/// A missing language delegate is not "no comments": the skill must tell the agent to ask and point at the recipe.
#[test]
fn skill_mentions_missing_delegate() {
    let skill = fs::read_to_string(skill_dir().join("SKILL.md")).unwrap();
    assert!(skill.contains("missing-delegate"), "SKILL.md does not mention missing-delegate");
    assert!(skill.contains("references/delegates.md"), "SKILL.md does not point at references/delegates.md");
    let recipe = fs::read_to_string(skill_dir().join("references/delegates.md")).expect("references/delegates.md exists");
    for needle in ["install.sh", "install.ps1", "SHA256SUMS"] {
        assert!(recipe.contains(needle), "references/delegates.md does not mention {needle}");
    }
}
