//! Language detection: which tokenizer reads a file's comments.
//!
//! Order, from the specification: a bundled tree-sitter grammar, then the
//! fallback delimiter table, then "unsupported". Tools must not guess.

use std::path::Path;
use tree_sitter::Language;

/// Languages with a bundled tree-sitter grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Go,
    Rust,
    TypeScript,
    Tsx,
    Markdown,
}

/// Comment delimiters of a language, with the delimiters included.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Delims {
    pub line: Vec<String>,
    pub block: Vec<(String, String)>,
}

#[derive(Debug)]
pub enum Source {
    Grammar(Lang),
    Fallback(Delims),
    Unsupported,
}

const FALLBACK_TABLE: &str = include_str!("../data/fallback.txt");

impl Lang {
    pub fn delims(self) -> Delims {
        match self {
            Lang::Markdown => Delims { line: vec![], block: vec![("<!--".into(), "-->".into())] },
            _ => Delims { line: vec!["//".into()], block: vec![("/*".into(), "*/".into())] },
        }
    }

    pub fn language(self) -> Language {
        match self {
            Lang::Go => tree_sitter_go::LANGUAGE.into(),
            Lang::Rust => tree_sitter_rust::LANGUAGE.into(),
            Lang::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Lang::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Lang::Markdown => tree_sitter_md::LANGUAGE.into(),
        }
    }
}

impl Source {
    pub fn is_supported(&self) -> bool {
        !matches!(self, Source::Unsupported)
    }
}

/// Chooses the tokenizer for a file from its name alone.
pub fn detect(path: &Path) -> Source {
    let Some(name) = path.file_name() else {
        return Source::Unsupported;
    };
    let name = name.to_string_lossy().to_lowercase();
    let ext = name.rfind('.').map(|i| &name[i..]).unwrap_or("");
    let grammar = match ext {
        ".go" => Some(Lang::Go),
        ".rs" => Some(Lang::Rust),
        ".ts" | ".mts" | ".cts" => Some(Lang::TypeScript),
        ".tsx" => Some(Lang::Tsx),
        ".md" | ".markdown" => Some(Lang::Markdown),
        _ => None,
    };
    if let Some(lang) = grammar {
        return Source::Grammar(lang);
    }
    match fallback_delims(ext) {
        Some(d) => Source::Fallback(d),
        None => Source::Unsupported,
    }
}

/// Looks an extension (with its dot) up in the fallback table.
fn fallback_delims(ext: &str) -> Option<Delims> {
    if ext.is_empty() {
        return None;
    }
    for line in FALLBACK_TABLE.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        if parts.next() != Some(ext) {
            continue;
        }
        let mut d = Delims::default();
        for p in parts {
            if let Some(v) = p.strip_prefix("line=") {
                d.line.push(v.to_string());
            } else if let Some(v) = p.strip_prefix("block=")
                && let Some((open, close)) = v.split_once(',')
            {
                d.block.push((open.to_string(), close.to_string()));
            }
        }
        return Some(d);
    }
    None
}

/// Whether a file name is a sidecar (and so never scanned for anchors).
pub fn is_sidecar_name(name: &str) -> bool {
    name.ends_with(".dc.yaml") && name.starts_with('.')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grammars_win_over_fallback() {
        assert!(matches!(detect(Path::new("a/b.go")), Source::Grammar(Lang::Go)));
        assert!(matches!(detect(Path::new("B.TSX")), Source::Grammar(Lang::Tsx)));
    }

    #[test]
    fn fallback_and_unsupported() {
        match detect(Path::new("x.py")) {
            Source::Fallback(d) => assert_eq!(d.line, vec!["#"]),
            other => panic!("{other:?}"),
        }
        assert!(matches!(detect(Path::new("x.json")), Source::Unsupported));
        assert!(matches!(detect(Path::new("Makefile")), Source::Unsupported));
    }

    #[test]
    fn sidecar_names() {
        assert!(is_sidecar_name(".dc.yaml"));
        assert!(is_sidecar_name(".main.go.dc.yaml"));
        assert!(!is_sidecar_name("main.go.dc.yaml"));
        assert!(!is_sidecar_name(".gitlab-ci.yaml"));
    }
}
