//! `dc show <file>:<line>`: the comments that cover one line, as JSON.

use crate::doc::{self, Doc};
use crate::resolve::{Resolver, hits};
use crate::scan::{self, Ctx, DelegateInfo, ScanError};
use crate::util::{abs, display, summary};
use serde_json::{Value, json};
use std::path::Path;

// <dc 7a402655-c4ef-48fa-94b7-40be211df40e>
/// Splits `<file>:<line>` at the last colon, so Windows drive letters work.
pub fn parse_target(t: &str) -> Result<(&str, usize), String> {
    let (file, line) = t.rsplit_once(':').ok_or("expected <file>:<line>")?;
    let line: usize = line.parse().map_err(|_| format!("`{line}` is not a line number"))?;
    if line == 0 || file.is_empty() {
        return Err("expected <file>:<line> with a line number of 1 or more".into());
    }
    Ok((file, line))
}
// </dc 7a402655-c4ef-48fa-94b7-40be211df40e>

/// Why `dc show` could not answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowError {
    pub message: String,
    /// Set when a delegate was missing or failed: `missing-delegate` or `delegate-failed`.
    pub code: Option<&'static str>,
    /// For `missing-delegate`, and a replaceable `delegate-failed`: what to install. Boxed to keep the error small.
    pub delegate: Option<Box<DelegateInfo>>,
}

impl From<String> for ShowError {
    fn from(message: String) -> ShowError {
        ShowError { message, code: None, delegate: None }
    }
}

impl ShowError {
    // <dc 8c4d1e2f-7b3a-4f95-9d60-e2a5b7c10f48>
    /// The stdout document for a delegate problem, so tools can tell it from an ordinary failure; `None` otherwise.
    pub fn to_json(&self) -> Option<Value> {
        let code = self.code?;
        let mut error = json!({ "code": code, "message": self.message });
        if let Some(info) = &self.delegate {
            error["delegate"] = json!(info);
        }
        Some(json!({ "schemaVersion": crate::FORMAT_VERSION, "error": error }))
    }
    // </dc 8c4d1e2f-7b3a-4f95-9d60-e2a5b7c10f48>
}

// <dc 1e7a5f3c-04b9-4d28-8c6e-b3f29a0d5e71>
fn scan_error(file: &str, e: ScanError) -> ShowError {
    let (code, message, delegate) = e.describe();
    let delegate_problem = matches!(e, ScanError::Delegate(_));
    ShowError { message: format!("{file}: {message}"), code: delegate_problem.then_some(code), delegate: delegate.map(Box::new) }
}
// </dc 1e7a5f3c-04b9-4d28-8c6e-b3f29a0d5e71>

// <dc 6bc51ff6-d125-4a1a-900b-99ab0ba3061c>
pub fn show(ctx: &mut Ctx, target: &str, git_root: bool, buffer: Option<String>) -> Result<Value, ShowError> {
    let (file, line) = parse_target(target)?;
    let path = abs(Path::new(file));
    let src = match buffer {
        Some(b) => b,
        None => std::fs::read_to_string(&path).map_err(|e| format!("{file}: {e}"))?,
    };
    let scan = scan::scan(ctx, &path, &src, None).map_err(|e| scan_error(file, e))?;
    let doc: Doc = doc::analyze(&scan);

    let mut warnings: Vec<String> = Vec::new();
    if scan.parse_errors {
        warnings.push("the file did not parse cleanly; comments were still read".into());
    }
    if !doc.diags.is_empty() {
        warnings.push(format!("{} anchor syntax error(s) in this file; run `dc lint` for details", doc.diags.len()));
    }

    let mut resolver = Resolver::new(git_root);
    let (layers, errors) = resolver.layers(&path);
    for (p, e) in errors {
        warnings.push(format!("{}: {e}", display(&p)));
    }

    let comments: Vec<Value> = doc
        .covering(line)
        .into_iter()
        .map(|item| {
            let found = hits(&layers, &item.id);
            let first = found.first();
            json!({
                "id": item.id,
                "kind": item.kind.as_str(),
                "startLine": item.start,
                "endLine": item.end,
                "summary": first.map(|h| summary(&h.comment)),
                "comment": first.map(|h| h.comment.clone()),
                "source": first.map(|h| display(&h.source)),
            })
        })
        .collect();

    Ok(json!({
        "schemaVersion": crate::FORMAT_VERSION,
        "file": display(&path),
        "line": line,
        "comments": comments,
        "warnings": warnings,
    }))
}
// </dc 6bc51ff6-d125-4a1a-900b-99ab0ba3061c>

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets() {
        assert_eq!(parse_target("src/main.go:13"), Ok(("src/main.go", 13)));
        assert_eq!(parse_target("C:\\a\\b.go:2"), Ok(("C:\\a\\b.go", 2)));
        assert!(parse_target("main.go").is_err());
        assert!(parse_target("main.go:x").is_err());
        assert!(parse_target("main.go:0").is_err());
    }
}
