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

/// The per-file sidecar name for a source file name: `main.go` -> `.main.go.dc.yaml`.
pub fn per_file_name(source_name: &str) -> String {
    format!(".{source_name}{SUFFIX}")
}

/// The source file name a per-file sidecar belongs to, if `name` is one.
pub fn source_of(name: &str) -> Option<&str> {
    let inner = name.strip_prefix('.')?.strip_suffix(SUFFIX)?;
    (!inner.is_empty()).then_some(inner)
}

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
        let mut files = BTreeMap::new();
        match body {
            Value::Null => {}
            Value::Mapping(m) => {
                for (k, v) in &m {
                    let file = scalar(k).ok_or("file paths must be strings")?;
                    files.insert(file.clone(), entries(v).map_err(|e| format!("{file}: {e}"))?);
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

/// Ids are compared as text, so `0` and `"0"` are the same id.
fn scalar(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn entries(v: &Value) -> Result<Entries, String> {
    let empty = Mapping::new();
    let m = match v {
        Value::Null => &empty,
        Value::Mapping(m) => m,
        _ => return Err("expected a mapping of ids to comments".into()),
    };
    let mut out = Entries::new();
    for (k, v) in m {
        let id = scalar(k).ok_or("ids must be scalars")?;
        let text = match v {
            Value::Null => String::new(),
            other => scalar(other).ok_or_else(|| format!("the comment for id `{id}` must be text"))?,
        };
        out.insert(id, text);
    }
    Ok(out)
}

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
    fn per_file_ids_are_text() {
        let s = load_str(".a.py.dc.yaml", "0: zero\n\"1\": one\n").unwrap();
        let Body::PerFile(e) = s.body else { panic!() };
        assert_eq!(e["0"], "zero");
        assert_eq!(e["1"], "one");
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
