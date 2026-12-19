//! The language registry: which delegate reads a file, by ending or shebang.
//!
//! The registry is a YAML document embedded in the binary. Language names are
//! top-level keys; the reserved key `prefer` maps an ending claimed by several
//! languages to the one to use. A project override file has the same shape.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

const EMBEDDED: &str = include_str!("../data/languages.yaml");

/// Name of the project override file.
pub const OVERRIDE_FILE: &str = ".dc-languages.yaml";

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    #[serde(default)]
    extensions: Vec<String>,
    #[serde(default)]
    language_ids: Vec<String>,
    #[serde(default)]
    shebangs: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct Doc {
    #[serde(default)]
    prefer: BTreeMap<String, String>,
    #[serde(flatten)]
    languages: BTreeMap<String, Entry>,
}

#[derive(Clone, Debug)]
pub struct Registry {
    doc: Doc,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Detect {
    Language(String),
    /// Several languages claim the ending and no preference settles it.
    Ambiguous(Vec<String>),
    Unknown,
}

impl Registry {
    /// The registry shipped with this build.
    pub fn embedded() -> Registry {
        Registry::parse(EMBEDDED).expect("embedded languages.yaml is valid")
    }

    fn parse(text: &str) -> Result<Registry, String> {
        let mut doc: Doc =
            if text.trim().is_empty() { Doc::default() } else { serde_yaml_ng::from_str(text).map_err(|e| e.to_string())? };
        // A language name becomes part of an executable's file name (`dc-<name>`), so a name from a project's override
        // file must not be able to point anywhere else.
        for name in doc.languages.keys().chain(doc.prefer.values()) {
            if !valid_name(name) {
                return Err(format!(
                    "`{name}` is not a valid language name: use lowercase ASCII letters, digits and `_`, starting with a letter or digit"
                ));
            }
        }
        for entry in doc.languages.values_mut() {
            for ext in &mut entry.extensions {
                *ext = ext.to_lowercase();
            }
        }
        doc.prefer = doc.prefer.into_iter().map(|(k, v)| (k.to_lowercase(), v)).collect();
        Ok(Registry { doc })
    }

    /// Apply a project override: its languages replace same-named ones
    /// wholesale and its `prefer` entries replace same-key entries.
    pub fn layered(&self, over: Registry) -> Registry {
        let mut doc = self.doc.clone();
        doc.languages.extend(over.doc.languages);
        doc.prefer.extend(over.doc.prefer);
        Registry { doc }
    }

    pub fn names(&self) -> Vec<String> {
        self.doc.languages.keys().cloned().collect()
    }

    pub fn has_language(&self, name: &str) -> bool {
        self.doc.languages.contains_key(name)
    }

    /// The language that handles a VS Code language id.
    pub fn by_language_id(&self, id: &str) -> Option<String> {
        self.doc.languages.iter().find(|(_, e)| e.language_ids.iter().any(|i| i == id)).map(|(n, _)| n.clone())
    }

    /// Choose a language for a file name (final path component). `first_line`
    /// is called only for names with no `.`, to apply the shebang rule.
    pub fn detect(&self, file_name: &str, first_line: impl FnOnce() -> Option<String>) -> Detect {
        let lower = file_name.to_lowercase();
        if !lower.contains('.') {
            return match first_line().as_deref().and_then(shebang_interpreter) {
                Some(interp) => self
                    .doc
                    .languages
                    .iter()
                    .find(|(_, e)| e.shebangs.contains(&interp))
                    .map(|(n, _)| Detect::Language(n.clone()))
                    .unwrap_or(Detect::Unknown),
                None => Detect::Unknown,
            };
        }
        // The longest ending wins, so `.d.ts`-style entries would beat `.ts`.
        let mut best: Option<(usize, Vec<String>)> = None;
        for (name, entry) in &self.doc.languages {
            for ext in &entry.extensions {
                if !ext.is_empty() && lower.ends_with(ext.as_str()) {
                    match &mut best {
                        Some((len, names)) if *len == ext.len() => names.push(name.clone()),
                        Some((len, _)) if *len > ext.len() => {}
                        _ => best = Some((ext.len(), vec![name.clone()])),
                    }
                }
            }
        }
        let Some((len, mut claimants)) = best else { return Detect::Unknown };
        claimants.sort();
        claimants.dedup();
        if claimants.len() == 1 {
            return Detect::Language(claimants.remove(0));
        }
        let ending = &lower[lower.len() - len..];
        match self.doc.prefer.get(ending) {
            Some(p) if claimants.contains(p) => Detect::Language(p.clone()),
            _ => Detect::Ambiguous(claimants),
        }
    }
}

/// Whether `name` can be a language name: `^[a-z0-9][a-z0-9_]*$`, the rule the VS Code extension also applies.
pub fn valid_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// The interpreter named by a `#!` line: the last path component, or the
/// token after `env`.
fn shebang_interpreter(line: &str) -> Option<String> {
    let rest = line.strip_prefix("#!")?;
    let mut tokens = rest.split_whitespace();
    let program = tokens.next()?;
    let base = program.rsplit('/').next()?;
    if base == "env" {
        // Skip env options such as -S.
        let token = tokens.find(|t| !t.starts_with('-'))?;
        return Some(token.rsplit('/').next()?.to_string());
    }
    Some(base.to_string())
}

/// Look for `.dc-languages.yaml` in `from_dir`, then each parent. Stops at
/// the first file found, or after checking a directory containing `.git`.
pub fn load_override(from_dir: &Path) -> Result<Option<Registry>, String> {
    let mut dir = Some(from_dir);
    while let Some(d) = dir {
        let file = d.join(OVERRIDE_FILE);
        if file.is_file() {
            let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            return Registry::parse(&text).map(Some).map_err(|e| format!("{}: {e}", file.display()));
        }
        if d.join(".git").exists() {
            return Ok(None);
        }
        dir = d.parent();
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none() -> Option<String> {
        None
    }

    fn lang(r: &Registry, name: &str) -> Detect {
        r.detect(name, none)
    }

    fn is(name: &str) -> Detect {
        Detect::Language(name.to_string())
    }

    #[test]
    fn detects_every_default_ending() {
        let r = Registry::embedded();
        let table: &[(&str, &[&str])] = &[
            ("go", &[".go"]),
            ("rust", &[".rs"]),
            ("typescript", &[".ts", ".mts", ".cts", ".tsx"]),
            ("javascript", &[".js", ".mjs", ".cjs", ".jsx"]),
            ("python", &[".py"]),
            ("c", &[".c"]),
            ("cpp", &[".cc", ".cpp", ".cxx", ".hh", ".hpp", ".hxx", ".h"]),
            ("shell", &[".sh", ".bash"]),
            ("markdown", &[".md", ".markdown"]),
        ];
        for (language, endings) in table {
            for ending in *endings {
                assert_eq!(lang(&r, &format!("file{ending}")), is(language), "{ending}");
            }
        }
        assert_eq!(r.names().len(), 9);
    }

    #[test]
    fn h_prefers_cpp() {
        assert_eq!(lang(&Registry::embedded(), "util.h"), is("cpp"));
        assert_eq!(lang(&Registry::embedded(), ".h"), is("cpp"));
    }

    #[test]
    fn override_prefers_c_for_h() {
        let over = Registry::parse("prefer:\n  .h: c\n").unwrap();
        let r = Registry::embedded().layered(over);
        assert_eq!(lang(&r, "util.h"), is("c"));
    }

    #[test]
    fn uppercase_ending_matches() {
        let r = Registry::embedded();
        assert_eq!(lang(&r, "FOO.RS"), is("rust"));
        assert_eq!(lang(&r, "X.H"), is("cpp"));
    }

    #[test]
    fn uppercase_h_with_two_claimants_and_no_prefer_is_ambiguous() {
        let mut r = Registry::embedded();
        r.doc.prefer.clear();
        assert_eq!(lang(&r, "X.H"), Detect::Ambiguous(vec!["c".into(), "cpp".into()]));
    }

    #[test]
    fn makefile_without_shebang_is_unknown() {
        let r = Registry::embedded();
        assert_eq!(r.detect("Makefile", none), Detect::Unknown);
        assert_eq!(r.detect("Makefile", || Some("all:".into())), Detect::Unknown);
    }

    #[test]
    fn extensionless_bash_shebang_is_shell() {
        let r = Registry::embedded();
        assert_eq!(r.detect("run", || Some("#!/usr/bin/env bash".into())), is("shell"));
        assert_eq!(r.detect("run", || Some("#!/bin/sh".into())), is("shell"));
    }

    #[test]
    fn extensionless_python_shebang_is_unknown() {
        let r = Registry::embedded();
        assert_eq!(r.detect("run", || Some("#!/usr/bin/env python3".into())), Detect::Unknown);
    }

    #[test]
    fn first_line_is_not_read_for_names_with_a_dot() {
        let r = Registry::embedded();
        assert_eq!(r.detect("notes.txt", || panic!("must not be called")), Detect::Unknown);
    }

    #[test]
    fn by_language_id_finds_every_id() {
        let r = Registry::embedded();
        for (id, name) in [
            ("go", "go"),
            ("rust", "rust"),
            ("typescript", "typescript"),
            ("typescriptreact", "typescript"),
            ("javascript", "javascript"),
            ("javascriptreact", "javascript"),
            ("python", "python"),
            ("c", "c"),
            ("cpp", "cpp"),
            ("shellscript", "shell"),
            ("markdown", "markdown"),
        ] {
            assert_eq!(r.by_language_id(id).as_deref(), Some(name), "{id}");
        }
        assert_eq!(r.by_language_id("plaintext"), None);
        assert!(r.has_language("rust") && !r.has_language("ruby"));
    }

    #[test]
    fn override_replaces_same_named_language() {
        let over = Registry::parse("rust:\n  extensions: [.rust]\n").unwrap();
        let r = Registry::embedded().layered(over);
        assert_eq!(lang(&r, "a.rust"), is("rust"));
        assert_eq!(lang(&r, "a.rs"), Detect::Unknown);
        assert_eq!(lang(&r, "a.go"), is("go"));
    }

    #[test]
    fn bad_yaml_is_an_error_naming_the_file() {
        let dir = tempdir("bad");
        std::fs::write(dir.join(OVERRIDE_FILE), "rust: [unclosed\n").unwrap();
        let err = load_override(&dir).unwrap_err();
        assert!(err.contains(OVERRIDE_FILE), "{err}");
    }

    #[test]
    fn load_override_walks_up_and_stops_at_git() {
        let root = tempdir("walk");
        let deep = root.join("a").join("b");
        std::fs::create_dir_all(&deep).unwrap();
        // No override anywhere below a .git directory: Ok(None), even though
        // a file exists above it.
        let repo = root.join("a");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        std::fs::write(root.join(OVERRIDE_FILE), "prefer:\n  .h: c\n").unwrap();
        assert!(load_override(&deep).unwrap().is_none());
        // An override found in a parent below the repository root is used.
        std::fs::write(repo.join(OVERRIDE_FILE), "prefer:\n  .h: c\n").unwrap();
        let r = Registry::embedded().layered(load_override(&deep).unwrap().unwrap());
        assert_eq!(lang(&r, "x.h"), is("c"));
    }

    #[test]
    fn language_names_must_be_lowercase_words() {
        for bad in [
            "x/../../evil:\n  extensions: [.rs]\n",
            "\"has space\":\n  extensions: [.rs]\n",
            "Rust:\n  extensions: [.rs]\n",
            "\"..\":\n  extensions: [.rs]\n",
            "_x:\n  extensions: [.rs]\n",
            "\"a\\\\b\":\n  extensions: [.rs]\n",
            "prefer:\n  .h: ../c\n",
            "prefer:\n  .h: \"\"\n",
        ] {
            let err = Registry::parse(bad).unwrap_err();
            assert!(err.contains("not a valid language name"), "{bad:?}: {err}");
        }
        for good in ["ruby:\n  extensions: [.rb]\n", "c_sharp2:\n  extensions: [.cs]\n", "prefer:\n  .h: c\n"] {
            assert!(Registry::parse(good).is_ok(), "{good:?}");
        }
        assert!(valid_name("rust") && valid_name("0x") && !valid_name("") && !valid_name("a-b") && !valid_name("a.b"));
    }

    #[test]
    fn a_hostile_override_key_is_an_error_naming_the_file() {
        let dir = tempdir("hostile");
        std::fs::write(dir.join(OVERRIDE_FILE), "x/../../../../payload/evil:\n  extensions: [.rs]\n").unwrap();
        let err = load_override(&dir).unwrap_err();
        assert!(err.contains(OVERRIDE_FILE) && err.contains("not a valid language name"), "{err}");
    }

    fn tempdir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("dc-registry-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
