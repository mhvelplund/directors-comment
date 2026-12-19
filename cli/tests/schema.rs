//! The JSON Schema files in `schema/` must agree with the `dc` linter on the
//! sidecar fixtures.

use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn validator(name: &str) -> jsonschema::Validator {
    let text = std::fs::read_to_string(repo().join("schema").join(name)).unwrap();
    jsonschema::validator_for(&serde_json::from_str(&text).unwrap()).unwrap()
}

/// All YAML documents of a file, as JSON values.
fn documents(path: &Path) -> Vec<Value> {
    let text = std::fs::read_to_string(path).unwrap();
    serde_yaml_ng::Deserializer::from_str(&text).map(|d| Value::deserialize(d).unwrap()).collect()
}

fn sidecars(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            sidecars(&p, out);
        } else if p.file_name().unwrap().to_string_lossy().ends_with(".dc.yaml") {
            out.push(p);
        }
    }
}

#[test]
fn schemas_are_valid_json_schema() {
    for name in ["file-sidecar.schema.json", "dir-sidecar.schema.json"] {
        let text = std::fs::read_to_string(repo().join("schema").join(name)).unwrap();
        let schema: Value = serde_json::from_str(&text).unwrap();
        assert!(jsonschema::meta::is_valid(&schema), "{name} is not a valid schema");
    }
}

#[test]
fn good_fixtures_validate_and_the_bad_ones_do_not() {
    let (file, dir) = (validator("file-sidecar.schema.json"), validator("dir-sidecar.schema.json"));
    let mut all = Vec::new();
    sidecars(&repo().join("cli/tests/fixtures"), &mut all);
    assert!(all.len() >= 10);
    // Fixtures that the schema rejects. Most are errors in `dc lint` too. `dotslash` is the exception: `dc` accepts
    // `./f.py` keys and normalizes them, but the schema describes the canonical form `f.py`.
    let bad = ["orphans/.dc.yaml", "orphans/.one.py.dc.yaml", "dotslash/.dc.yaml"];
    for path in all {
        let rel = path.strip_prefix(repo().join("cli/tests/fixtures")).unwrap().to_string_lossy().replace('\\', "/");
        let schema = if path.file_name().unwrap() == ".dc.yaml" { &dir } else { &file };
        let valid = documents(&path).iter().all(|d| schema.is_valid(d));
        assert_eq!(valid, !bad.contains(&rel.as_str()), "{rel}");
    }
}

#[test]
fn schema_rules() {
    let (file, dir) = (validator("file-sidecar.schema.json"), validator("dir-sidecar.schema.json"));
    let j = |s: &str| serde_json::from_str::<Value>(s).unwrap();
    assert!(file.is_valid(&j(r#"{"a-1_B": "x"}"#)));
    assert!(!file.is_valid(&j(r#"{"has space": "x"}"#)));
    assert!(!file.is_valid(&j(r#"{"a": 1}"#)));
    assert!(!file.is_valid(&j(r#"["a"]"#)));
    assert!(dir.is_valid(&j(r#"{"root": true}"#)));
    assert!(!dir.is_valid(&j(r#"{"root": "yes"}"#)));
    assert!(dir.is_valid(&j(r#"{"sub/f.go": {"0": "x"}}"#)));
    for bad in ["/abs.go", "../up.go", "a/../b.go", "./f.go", "a//b.go", "a\\b.go", "C:/x.go"] {
        let doc = Value::Object([(bad.to_string(), j(r#"{"0": "x"}"#))].into_iter().collect());
        assert!(!dir.is_valid(&doc), "{bad} should be rejected");
    }
}
