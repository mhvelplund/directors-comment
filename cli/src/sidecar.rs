//! Sidecars: YAML files mapping ids to director's comments.
//!
//! A per-file sidecar is `.<name>.dc.yaml` next to the source file. A
//! per-directory sidecar is `.dc.yaml`, keyed by relative file path. A
//! `.dc.yaml` may start with a metadata document (`root: true`).

use serde::Deserialize;
use serde_yaml_ng::{Mapping, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const DIR_SIDECAR: &str = ".dc.yaml";
pub const SUFFIX: &str = ".dc.yaml";

pub type Entries = BTreeMap<String, String>;

#[derive(Debug)]
pub enum Body {
    PerFile(Entries),
    /// Relative file path to entries.
    PerDir(BTreeMap<String, Entries>),
}

#[derive(Debug)]
pub struct Sidecar {
    pub path: PathBuf,
    pub text: String,
    pub root: bool,
    pub unknown_meta: Vec<String>,
    pub body: Body,
}

// <dc 214f9194-2c9b-4957-8092-2510d0a8cecd>
/// The per-file sidecar name for a source file name: `main.go` -> `.main.go.dc.yaml`.
pub fn per_file_name(source_name: &str) -> String {
    format!(".{source_name}{SUFFIX}")
}
// </dc 214f9194-2c9b-4957-8092-2510d0a8cecd>

// <dc 1b3249f5-e115-4574-adc7-1f3aab6a692a>
/// The source file name a per-file sidecar belongs to, if `name` is one.
pub fn source_of(name: &str) -> Option<&str> {
    let inner = name.strip_prefix('.')?.strip_suffix(SUFFIX)?;
    (!inner.is_empty()).then_some(inner)
}
// </dc 1b3249f5-e115-4574-adc7-1f3aab6a692a>

// <dc f4de148f-c9f1-4b68-9565-206f5588b9a5>
pub fn load(path: &Path) -> Result<Sidecar, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read: {e}"))?;
    let mut docs = Vec::new();
    for d in serde_yaml_ng::Deserializer::from_str(&text) {
        docs.push(Value::deserialize(d).map_err(|e| e.to_string())?);
    }
    let (meta, body) = match docs.len() {
        0 => (Value::Null, Value::Null),
        1 => (Value::Null, docs.remove(0)),
        2 => {
            let body = docs.pop().unwrap();
            (docs.pop().unwrap(), body)
        }
        n => return Err(format!("expected at most 2 YAML documents (metadata, comments), found {n}")),
    };
    let (mut root, mut unknown_meta) = (false, Vec::new());
    match meta {
        Value::Null => {}
        Value::Mapping(m) => {
            for (k, v) in &m {
                match (k.as_str(), v) {
                    (Some("root"), Value::Bool(b)) => root = *b,
                    (Some("root"), _) => return Err("metadata attribute `root` must be true or false".into()),
                    (Some(other), _) => unknown_meta.push(other.to_string()),
                    _ => unknown_meta.push("<non-string key>".into()),
                }
            }
        }
        _ => return Err("the metadata document must be a mapping".into()),
    }
    let is_dir = path.file_name().is_some_and(|n| n == DIR_SIDECAR);
    let body = if is_dir {
        let mut files: BTreeMap<String, Entries> = BTreeMap::new();
        match body {
            Value::Null => {}
            Value::Mapping(m) => {
                let mut spelled: BTreeMap<String, String> = BTreeMap::new();
                for (k, v) in &m {
                    let file = key(k)?;
                    let found = entries(v).map_err(|e| format!("{file}: {e}"))?;
                    let norm = normalize_key(&file);
                    if let Some(other) = spelled.insert(norm.clone(), file.clone()) {
                        return Err(format!("`{other}` and `{file}` name the same file `{norm}`: merge them under one key"));
                    }
                    files.insert(norm, found);
                }
            }
            _ => return Err("a .dc.yaml maps file paths to comments".into()),
        }
        Body::PerDir(files)
    } else {
        Body::PerFile(entries(&body)?)
    };
    Ok(Sidecar { path: path.to_path_buf(), text, root, unknown_meta, body })
}
// </dc f4de148f-c9f1-4b68-9565-206f5588b9a5>

// <dc 715b0a9b-000f-462e-aff1-40f766ddcd84>
/// Normalizes a per-directory path key: `./f.py` and `f.py` are the same
/// file. Absolute paths and `..` are left alone, so that the linter can
/// reject them.
fn normalize_key(key: &str) -> String {
    if key.starts_with('/') {
        return key.to_string();
    }
    key.split('/').filter(|s| !s.is_empty() && *s != ".").collect::<Vec<_>>().join("/")
}
// </dc 715b0a9b-000f-462e-aff1-40f766ddcd84>

// <dc 9ecf5420-66a9-45d0-b7b4-6984cfeb937b>
/// A scalar value as text.
fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}
// </dc 9ecf5420-66a9-45d0-b7b4-6984cfeb937b>

// <dc 824c3d63-1d22-44b4-8023-c222e6ae48e6>
/// A mapping key. Keys must be strings: YAML reads an unquoted `0`, `1.0`,
/// `0x1F` or `true` as a number or boolean, so those must be quoted.
fn key(v: &Value) -> Result<String, String> {
    match v {
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) => Err(format!("the key `{n}` is a number, not a string: put it in quotes (\"{n}\")")),
        Value::Bool(b) => Err(format!("the key `{b}` is a boolean, not a string: put it in quotes (\"{b}\")")),
        _ => Err("keys must be strings".into()),
    }
}
// </dc 824c3d63-1d22-44b4-8023-c222e6ae48e6>

// <dc bf579004-4c13-4c98-89c3-43d002e74cd4>
fn entries(v: &Value) -> Result<Entries, String> {
    let empty = Mapping::new();
    let m = match v {
        Value::Null => &empty,
        Value::Mapping(m) => m,
        _ => return Err("expected a mapping of ids to comments".into()),
    };
    let mut out = Entries::new();
    for (k, v) in m {
        let id = key(k)?;
        let text = match v {
            Value::Null => String::new(),
            other => scalar(other).ok_or_else(|| format!("the comment for id `{id}` must be text"))?,
        };
        out.insert(id, text);
    }
    Ok(out)
}
// </dc bf579004-4c13-4c98-89c3-43d002e74cd4>

#[cfg(test)]
mod tests {
    use super::*;

    fn load_str(name: &str, text: &str) -> Result<Sidecar, String> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("dc-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        std::fs::write(&p, text).unwrap();
        load(&p)
    }

    #[test]
    fn names() {
        assert_eq!(per_file_name("main.go"), ".main.go.dc.yaml");
        assert_eq!(source_of(".main.go.dc.yaml"), Some("main.go"));
        assert_eq!(source_of(".dc.yaml"), None);
        assert_eq!(source_of("main.go.dc.yaml"), None);
    }

    #[test]
    fn quoted_numeric_ids_are_strings() {
        let s = load_str(".a.py.dc.yaml", "\"0\": zero\n\"1\": one\n").unwrap();
        let Body::PerFile(e) = s.body else { panic!() };
        assert_eq!(e["0"], "zero");
        assert_eq!(e["1"], "one");
    }

    #[test]
    fn unquoted_non_string_keys_are_errors() {
        for k in ["0", "1.0", "0x1F", "true", "1e3"] {
            let e = load_str(".a.py.dc.yaml", &format!("{k}: x\n")).unwrap_err();
            assert!(e.contains("put it in quotes"), "{k}: {e}");
        }
        assert!(load_str(".dc.yaml", "123:\n  a: b\n").is_err());
        assert!(load_str(".dc.yaml", "a.py:\n  0: b\n").is_err());
    }

    #[test]
    fn per_dir_with_root_metadata() {
        let s = load_str(".dc.yaml", "root: true\nfuture: 1\n---\n\"x/a.go\":\n  \"0\": |\n    hi\n").unwrap();
        assert!(s.root);
        assert_eq!(s.unknown_meta, vec!["future"]);
        let Body::PerDir(f) = s.body else { panic!() };
        assert_eq!(f["x/a.go"]["0"], "hi\n");
    }

    #[test]
    fn path_keys_are_normalized() {
        let s = load_str(".dc.yaml", "\"./a/./b.go\":\n  x: one\n\"c//d.go\":\n  y: two\n\"/abs.go\":\n  z: 3\n\"../up.go\":\n  w: 4\n")
            .unwrap();
        let Body::PerDir(f) = s.body else { panic!() };
        let keys: Vec<_> = f.keys().cloned().collect();
        assert_eq!(keys, vec!["../up.go", "/abs.go", "a/b.go", "c/d.go"]);
        assert_eq!(f["a/b.go"]["x"], "one");
    }

    #[test]
    fn two_spellings_of_one_path_are_an_error() {
        let e = load_str(".dc.yaml", "\"./a.go\":\n  x: one\n\"a.go\":\n  x: two\n").unwrap_err();
        assert!(e.contains("name the same file `a.go`"), "{e}");
    }

    #[test]
    fn single_document_is_all_comments() {
        let s = load_str(".dc.yaml", "a.go:\n  x: y\n").unwrap();
        assert!(!s.root);
    }

    #[test]
    fn empty_second_document() {
        let s = load_str(".dc.yaml", "root: true\n---\n").unwrap();
        assert!(s.root);
    }

    #[test]
    fn errors() {
        assert!(load_str(".a.dc.yaml", "- a\n- b\n").is_err());
        assert!(load_str(".dc.yaml", "a: 1\n---\nb: 2\n---\nc: 3\n").is_err());
        assert!(load_str(".dc.yaml", "root: maybe\n---\n{}\n").is_err());
    }
}
