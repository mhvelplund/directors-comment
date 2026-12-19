//! Tree-sitter helpers shared by the language delegates.

use dc_protocol::{Comment, Scan};
use tree_sitter::{Language, Node, Parser};

/// Comment delimiters of a language, with the delimiters included.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Delims {
    pub line: Vec<String>,
    pub block: Vec<(String, String)>,
}

impl Delims {
    /// `//` and `/* */`.
    pub fn slashes() -> Self {
        Delims { line: vec!["//".into()], block: vec![("/*".into(), "*/".into())] }
    }

    /// `#`.
    pub fn hash() -> Self {
        Delims { line: vec!["#".into()], block: vec![] }
    }
}

/// Maps byte offsets to line and column.
pub struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    // <dc 818a2608-36c6-4cc4-bde7-25dce21d027b>
    pub fn new(src: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(src.match_indices('\n').map(|(i, _)| i + 1));
        LineIndex { starts }
    }
    // </dc 818a2608-36c6-4cc4-bde7-25dce21d027b>

    // <dc b64f363b-a412-4415-b2ce-a33008fbd09a>
    /// 0-based (line, column) of a byte offset.
    pub fn pos(&self, byte: usize) -> (usize, usize) {
        let line = match self.starts.binary_search(&byte) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        (line, byte - self.starts[line])
    }
    // </dc b64f363b-a412-4415-b2ce-a33008fbd09a>

    // <dc de96a984-da29-48ab-9716-1abb2a2e6f9d>
    pub fn lines(&self) -> usize {
        self.starts.len()
    }
    // </dc de96a984-da29-48ab-9716-1abb2a2e6f9d>
}

// <dc 472c5962-c15a-4663-b05f-8f475328db9d>
/// `end_line0` is the 0-based line where the comment ends.
pub fn make_comment(src: &str, idx: &LineIndex, start_byte: usize, end_line0: usize, raw: &str, d: &Delims) -> Comment {
    let start = idx.pos(start_byte);
    let char_col = src[start_byte - start.1..start_byte].chars().count();
    Comment { start_line: start.0 + 1, start_col: start.1, start_char_col: char_col, end_line: end_line0 + 1, text: strip_comment(raw, d) }
}
// </dc 472c5962-c15a-4663-b05f-8f475328db9d>

// <dc 736ca459-8b1b-42a9-90e8-780178e29744>
/// Removes the comment delimiters and surrounding whitespace.
pub fn strip_comment(raw: &str, d: &Delims) -> String {
    let raw = raw.trim();
    let mut best: Option<(usize, Option<&str>)> = None;
    for l in &d.line {
        if raw.starts_with(l.as_str()) && best.is_none_or(|(n, _)| l.len() > n) {
            best = Some((l.len(), None));
        }
    }
    for (o, c) in &d.block {
        if raw.starts_with(o.as_str()) && best.is_none_or(|(n, _)| o.len() > n) {
            best = Some((o.len(), Some(c.as_str())));
        }
    }
    match best {
        None => raw.to_string(),
        Some((n, None)) => {
            let mut rest = &raw[n..];
            if raw.starts_with("//") && (rest.starts_with('/') || rest.starts_with('!')) {
                rest = &rest[1..];
            }
            rest.trim().to_string()
        }
        Some((n, Some(close))) => {
            let rest = &raw[n..];
            let rest = rest.strip_suffix(close).unwrap_or(rest);
            rest.lines().map(|l| l.trim().trim_start_matches('*').trim()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
        }
    }
}
// </dc 736ca459-8b1b-42a9-90e8-780178e29744>

// <dc 5b852d4e-c5e6-4ede-8a81-01d947e72fe9>
/// Parses `src` with a grammar and collects its comments (node kinds `comment`, `line_comment`, `block_comment`) and the first code column of each line.
pub fn scan_tree(language: &Language, d: &Delims, src: &str) -> Result<Scan, String> {
    let mut parser = Parser::new();
    parser.set_language(language).map_err(|e| e.to_string())?;
    let tree = parser.parse(src, None).ok_or_else(|| "parse failed".to_string())?;
    let idx = LineIndex::new(src);
    let mut scan = Scan { first_code_col: vec![None; idx.lines()], parse_errors: tree.root_node().has_error(), ..Scan::default() };
    visit(tree.root_node(), src, &idx, d, &mut scan);
    Ok(scan)
}
// </dc 5b852d4e-c5e6-4ede-8a81-01d947e72fe9>

// <dc 398d2a87-a8e6-43be-8217-93c85463dc7a>
fn visit(node: Node, src: &str, idx: &LineIndex, d: &Delims, scan: &mut Scan) {
    if matches!(node.kind(), "comment" | "line_comment" | "block_comment") {
        let (start, end) = (node.start_byte(), node.end_byte());
        // A line comment may include its trailing newline.
        let last = src[start..end].trim_end().len() + start;
        let end_line = idx.pos(last.saturating_sub(1).max(start)).0;
        scan.comments.push(make_comment(src, idx, start, end_line, &src[start..end], d));
        return;
    }
    if node.child_count() == 0 {
        let (s, e) = (node.start_byte(), node.end_byte());
        if s == e || src[s..e].trim().is_empty() {
            return;
        }
        let (first, col) = idx.pos(s);
        let (last, _) = idx.pos(e - 1);
        for (line, slot) in scan.first_code_col.iter_mut().enumerate().take(last + 1).skip(first) {
            let c = if line == first { col } else { 0 };
            *slot = Some(slot.map_or(c, |old| old.min(c)));
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        visit(child, src, idx, d, scan);
    }
}
// </dc 398d2a87-a8e6-43be-8217-93c85463dc7a>

#[cfg(test)]
mod tests {
    use super::*;

    fn rust() -> tree_sitter::Language {
        tree_sitter_rust::LANGUAGE.into()
    }

    #[test]
    fn strips_delimiters() {
        let d = Delims::slashes();
        assert_eq!(strip_comment("// <dc 1/>", &d), "<dc 1/>");
        assert_eq!(strip_comment("/// <dc 1/>", &d), "<dc 1/>");
        assert_eq!(strip_comment("/* <dc 1/> */", &d), "<dc 1/>");
        assert_eq!(strip_comment("/**\n * <dc 1/>\n */", &d), "<dc 1/>");
        assert_eq!(strip_comment("# x", &Delims::hash()), "x");
    }

    #[test]
    fn scan_tree_ignores_strings() {
        let s = scan_tree(&rust(), &Delims::slashes(), "fn f() { let s = \"// not\"; }\n").unwrap();
        assert!(s.comments.is_empty());
    }

    #[test]
    fn scan_tree_code_lines_and_trailing() {
        let s = scan_tree(&rust(), &Delims::slashes(), "fn f() {}\n\n// c\nconst X: i32 = 1; // t\n").unwrap();
        assert!(s.is_code_line(1) && !s.is_code_line(2) && !s.is_code_line(3));
        assert_eq!(s.code_col(4), Some(0));
        assert_eq!(s.comments[1].start_col, 18);
        assert_eq!(s.comments[1].start_line, 4);
    }

    #[test]
    fn byte_order_mark_is_the_callers_job() {
        let s = scan_tree(&rust(), &Delims::slashes(), "\u{feff}// c\nfn f() {}\n").unwrap();
        // The helper does not strip a BOM; `dc` does before it sends the text. Left in, the BOM shifts the comment's columns by its three bytes.
        assert_eq!(s.comments[0].start_col, 3);
        assert_eq!(s.comments[0].start_char_col, 1);
    }
}
