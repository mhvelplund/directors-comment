//! Turns the anchors in one file into spans and points, and reports the
//! syntax errors the specification lists.

use crate::anchor::{Parsed, Tag, parse_comment};
use crate::scan::Scan;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    // <dc 1b18132a-0768-4559-a6d1-da8e68963bf3>
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
    // </dc 1b18132a-0768-4559-a6d1-da8e68963bf3>
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diag {
    pub line: usize,
    /// 1-based column.
    pub col: usize,
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Span,
    Point,
}

impl Kind {
    // <dc d5a714e0-45b3-41c4-bf70-e5df40ea8416>
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Span => "span",
            Kind::Point => "point",
        }
    }
    // </dc d5a714e0-45b3-41c4-bf70-e5df40ea8416>
}

/// A valid span or point anchor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub kind: Kind,
    /// First covered line: the opening tag's line, or the point's target.
    pub start: usize,
    /// Last covered line: the closing tag's line, or the point's target.
    pub end: usize,
    /// Where the (first) tag sits.
    pub line: usize,
    pub col: usize,
}

#[derive(Debug, Default)]
pub struct Doc {
    pub items: Vec<Item>,
    pub diags: Vec<Diag>,
    /// Every id that appears in a well-formed tag, valid or not.
    pub ids: std::collections::HashSet<String>,
}

struct Raw {
    tag: Tag,
    line: usize,
    end_line: usize,
    col: usize,
    trailing: bool,
}

// <dc 4913e38f-c135-47f6-920c-69323f21349c>
pub fn analyze(scan: &Scan) -> Doc {
    let mut doc = Doc::default();
    let mut order: Vec<String> = Vec::new();
    let mut by_id: HashMap<String, Vec<Raw>> = HashMap::new();

    for c in &scan.comments {
        let col = c.start_char_col + 1;
        match parse_comment(&c.text) {
            Parsed::NotAnchor => {}
            Parsed::Malformed(why) => doc.error(c.start_line, col, "malformed-tag", format!("malformed anchor: {why}")),
            Parsed::Shared => doc.error(c.start_line, col, "shared-comment", "an anchor must be the only content of its comment".into()),
            Parsed::Anchor(tag) => {
                let trailing = scan.code_col(c.start_line).is_some_and(|code| code < c.start_col);
                let id = tag.id().to_string();
                if !by_id.contains_key(&id) {
                    order.push(id.clone());
                }
                by_id.entry(id).or_default().push(Raw { tag, line: c.start_line, end_line: c.end_line, col, trailing });
            }
        }
    }

    for id in order {
        let raws = &by_id[&id];
        let opens: Vec<&Raw> = raws.iter().filter(|r| matches!(r.tag, Tag::Open(_))).collect();
        let closes: Vec<&Raw> = raws.iter().filter(|r| matches!(r.tag, Tag::Close(_))).collect();
        let points: Vec<&Raw> = raws.iter().filter(|r| matches!(r.tag, Tag::Point(_))).collect();

        if raws.len() > 1 && (!points.is_empty() || opens.len() > 1 || closes.len() > 1) {
            // Report the repeated tag, not the first legitimate one.
            let dup = if points.is_empty() {
                let (mut seen_open, mut seen_close) = (false, false);
                raws.iter()
                    .find(|r| match r.tag {
                        Tag::Open(_) => std::mem::replace(&mut seen_open, true),
                        Tag::Close(_) => std::mem::replace(&mut seen_close, true),
                        Tag::Point(_) => false,
                    })
                    .unwrap_or(&raws[1])
            } else {
                &raws[1]
            };
            doc.error(dup.line, dup.col, "duplicate-id", format!("id `{id}` is used more than once in this file"));
            continue;
        }
        if let [p] = points[..] {
            let target =
                if p.trailing { Some(p.line) } else { (p.end_line + 1..=scan.first_code_col.len()).find(|&l| scan.is_code_line(l)) };
            match target {
                Some(t) => doc.items.push(Item { id, kind: Kind::Point, start: t, end: t, line: p.line, col: p.col }),
                None => doc.error(p.line, p.col, "dangling-point", format!("point anchor `{id}` has no line of code below it")),
            }
            continue;
        }
        match (opens.first(), closes.first()) {
            (Some(o), Some(c)) if c.line < o.line || (c.line == o.line && c.col < o.col) => {
                doc.error(c.line, c.col, "close-before-open", format!("closing tag `{id}` comes before its opening tag"));
            }
            (Some(o), Some(c)) => doc.items.push(Item { id, kind: Kind::Span, start: o.line, end: c.line, line: o.line, col: o.col }),
            (Some(o), None) => doc.error(o.line, o.col, "unclosed-span", format!("opening tag `{id}` has no closing tag")),
            (None, Some(c)) => doc.error(c.line, c.col, "unopened-span", format!("closing tag `{id}` has no opening tag")),
            (None, None) => {}
        }
    }
    doc.ids = by_id.into_keys().collect();
    doc.diags.sort_by_key(|d| (d.line, d.col));
    doc
}
// </dc 4913e38f-c135-47f6-920c-69323f21349c>

impl Doc {
    // <dc d9a05e89-da46-4f4c-a43b-d927bf373a89>
    fn error(&mut self, line: usize, col: usize, code: &'static str, message: String) {
        self.diags.push(Diag { line, col, severity: Severity::Error, code, message });
    }
    // </dc d9a05e89-da46-4f4c-a43b-d927bf373a89>

    // <dc 8a4194f7-87ba-4b36-a624-41e95fc6c7ca>
    /// Items covering a line, innermost first.
    pub fn covering(&self, line: usize) -> Vec<&Item> {
        let mut v: Vec<&Item> = self.items.iter().filter(|i| i.start <= line && line <= i.end).collect();
        v.sort_by(|a, b| (a.end - a.start).cmp(&(b.end - b.start)).then(a.start.cmp(&b.start)).then(a.id.cmp(&b.id)));
        v
    }
    // </dc 8a4194f7-87ba-4b36-a624-41e95fc6c7ca>
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::scan;
    use std::path::Path;

    fn doc(path: &str, src: &str) -> Doc {
        analyze(&scan(Path::new(path), src).unwrap())
    }

    fn codes(d: &Doc) -> Vec<&'static str> {
        d.diags.iter().map(|d| d.code).collect()
    }

    /// The Go example from the specification.
    const GO: &str = "package main\n\nimport (\n  \"os\"\n\n  \"github.com/mhvelplund/git-stack/internal/provider/ado\"\n  \"github.com/mhvelplund/git-stack/pkg/protocol\"\n)\n\n// <dc 0>\nfunc main() {\n  // <dc 1/>\n  protocol.Serve(ado.Plugin(ado.ExecRunner, ado.NewREST(os.Getenv, ado.ExecRunner)))\n}\n// </dc 0>\n";

    #[test]
    fn spec_go_example() {
        let d = doc("main.go", GO);
        assert!(d.diags.is_empty(), "{:?}", d.diags);
        let ids: Vec<_> = d.covering(13).iter().map(|i| (i.id.as_str(), i.kind, i.start, i.end)).collect();
        assert_eq!(ids, vec![("1", Kind::Point, 13, 13), ("0", Kind::Span, 10, 15)]);
    }

    #[test]
    fn trailing_point_applies_to_its_own_line() {
        let d = doc("a.go", "package main\nfunc f() {\n  g() // <dc 1/>\n  h()\n}\n");
        assert_eq!(d.items[0].start, 3);
    }

    #[test]
    fn standalone_point_skips_blank_and_comment_lines() {
        let d = doc("a.py", "# <dc a/>\n\n# note\n# <dc b/>\nx = 1\n");
        assert_eq!(d.items.iter().map(|i| (i.id.as_str(), i.start)).collect::<Vec<_>>(), vec![("a", 5), ("b", 5)]);
    }

    #[test]
    fn spec_python_overlapping_spans() {
        let d = doc("a.py", "# <dc alpha>\n# <dc beta>\n# </dc alpha>\n# <dc gamma/>\nx = compute()\n# </dc beta>\n");
        assert!(d.diags.is_empty(), "{:?}", d.diags);
        let at = |line| d.covering(line).iter().map(|i| i.id.clone()).collect::<Vec<_>>();
        assert_eq!(at(5), vec!["gamma", "beta"]);
        assert_eq!(at(3), vec!["alpha", "beta"]);
    }

    #[test]
    fn syntax_errors() {
        assert_eq!(codes(&doc("a.py", "# <dc a>\nx = 1\n")), vec!["unclosed-span"]);
        assert_eq!(codes(&doc("a.py", "x = 1\n# </dc a>\n")), vec!["unopened-span"]);
        assert_eq!(codes(&doc("a.py", "# </dc a>\nx = 1\n# <dc a>\n")), vec!["close-before-open"]);
        assert_eq!(codes(&doc("a.py", "# <dc a/>\nx = 1\n# <dc a/>\ny = 1\n")), vec!["duplicate-id"]);
        assert_eq!(codes(&doc("a.py", "# <dc a>\n# <dc a>\nx = 1\n# </dc a>\n")), vec!["duplicate-id"]);
        let d = doc("a.py", "# <dc a>\nx = 1\n# </dc a>\n# </dc a>\n");
        assert_eq!((d.diags[0].code, d.diags[0].line), ("duplicate-id", 4));
        assert_eq!(codes(&doc("a.py", "# <dc a b>\nx = 1\n")), vec!["malformed-tag"]);
        assert_eq!(codes(&doc("a.py", "# see <dc a/>\nx = 1\n")), vec!["shared-comment"]);
        assert_eq!(codes(&doc("a.py", "x = 1\n# <dc a/>\n")), vec!["dangling-point"]);
    }

    #[test]
    fn markdown_point_attaches_to_next_text_line() {
        let d = doc("a.md", "# Title\n\n<!-- <dc a/> -->\n\n- item\n");
        assert_eq!(d.items[0].start, 5);
    }

    #[test]
    fn same_id_in_other_files_is_fine_but_ids_are_text() {
        let d = doc("a.py", "# <dc 01>\n# <dc 1>\nx = 1\n# </dc 1>\n# </dc 01>\n");
        assert!(d.diags.is_empty());
    }
}
