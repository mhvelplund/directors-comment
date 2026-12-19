//! Comment scanning: where are the comments, and which lines hold code.
//!
//! Tree-sitter grammars are the primary method. The fallback delimiter table
//! is a purely lexical scan, and reports that it was used.

use crate::lang::{Delims, Lang, Source};
use std::path::Path;
use tree_sitter::{Node, Parser};
use tree_sitter_md::MarkdownParser;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    /// 1-based line where the comment starts.
    pub start_line: usize,
    /// 0-based byte column where the comment starts.
    pub start_col: usize,
    /// 0-based column in characters (Unicode scalar values), for reporting.
    pub start_char_col: usize,
    /// 1-based line where the comment ends.
    pub end_line: usize,
    /// Comment text with delimiters and surrounding whitespace removed.
    pub text: String,
}

#[derive(Debug, Default)]
pub struct Scan {
    pub comments: Vec<Comment>,
    /// Per line (index 0 is line 1): byte column of the first code token.
    pub first_code_col: Vec<Option<usize>>,
    /// The fallback delimiter table was used.
    pub fallback: bool,
    /// The grammar reported syntax errors.
    pub parse_errors: bool,
}

impl Scan {
    // <dc 7a7441f8-fdc8-4775-b46a-8ca7872b9bc3>
    /// A line of code holds at least one token that is neither comment nor whitespace.
    pub fn is_code_line(&self, line: usize) -> bool {
        line >= 1 && self.first_code_col.get(line - 1).is_some_and(|c| c.is_some())
    }
    // </dc 7a7441f8-fdc8-4775-b46a-8ca7872b9bc3>

    // <dc 951351a2-f457-4ac5-b325-111311164c81>
    pub fn code_col(&self, line: usize) -> Option<usize> {
        self.first_code_col.get(line.wrapping_sub(1)).copied().flatten()
    }
    // </dc 951351a2-f457-4ac5-b325-111311164c81>
}

#[derive(Debug)]
pub enum ScanError {
    Unsupported,
    Grammar(String),
}

// <dc 9d10d576-1bfc-4693-bbfd-4d66c5cc2547>
pub fn scan(path: &Path, src: &str) -> Result<Scan, ScanError> {
    // A UTF-8 byte order mark is not code; left in, it would make line 1 look like it holds code before its comment.
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    match crate::lang::detect(path) {
        Source::Unsupported => Err(ScanError::Unsupported),
        Source::Fallback(d) => Ok(scan_lexical(src, &d)),
        Source::Grammar(Lang::Markdown) => scan_markdown(src),
        Source::Grammar(lang) => scan_grammar(lang, src),
    }
}
// </dc 9d10d576-1bfc-4693-bbfd-4d66c5cc2547>

/// Maps byte offsets to line and column.
struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    // <dc 818a2608-36c6-4cc4-bde7-25dce21d027b>
    fn new(src: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(src.match_indices('\n').map(|(i, _)| i + 1));
        LineIndex { starts }
    }
    // </dc 818a2608-36c6-4cc4-bde7-25dce21d027b>

    // <dc b64f363b-a412-4415-b2ce-a33008fbd09a>
    /// 0-based (line, column) of a byte offset.
    fn pos(&self, byte: usize) -> (usize, usize) {
        let line = match self.starts.binary_search(&byte) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        (line, byte - self.starts[line])
    }
    // </dc b64f363b-a412-4415-b2ce-a33008fbd09a>

    // <dc de96a984-da29-48ab-9716-1abb2a2e6f9d>
    fn lines(&self) -> usize {
        self.starts.len()
    }
    // </dc de96a984-da29-48ab-9716-1abb2a2e6f9d>
}

// <dc 472c5962-c15a-4663-b05f-8f475328db9d>
fn make_comment(src: &str, idx: &LineIndex, start_byte: usize, end_byte_line: usize, raw: &str, d: &Delims) -> Comment {
    let start = idx.pos(start_byte);
    let char_col = src[start_byte - start.1..start_byte].chars().count();
    Comment {
        start_line: start.0 + 1,
        start_col: start.1,
        start_char_col: char_col,
        end_line: end_byte_line + 1,
        text: strip_comment(raw, d),
    }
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

// <dc 6e3ae3c0-7feb-4849-8a5e-dc9994e8fdec>
/// Lexical scan: comments from delimiters only. It cannot tell a comment
/// from a string that looks like one.
fn scan_lexical(src: &str, d: &Delims) -> Scan {
    let idx = LineIndex::new(src);
    let mut first = vec![None; idx.lines()];
    let mut comments = Vec::new();
    let mut i = 0;
    while i < src.len() {
        let c = src[i..].chars().next().unwrap();
        if c.is_whitespace() {
            i += c.len_utf8();
            continue;
        }
        let rest = &src[i..];
        let line_d = d.line.iter().filter(|l| rest.starts_with(l.as_str())).max_by_key(|l| l.len());
        let block_d = d.block.iter().filter(|(o, _)| rest.starts_with(o.as_str())).max_by_key(|(o, _)| o.len());
        let line_len = line_d.map_or(0, |l| l.len());
        let block_len = block_d.map_or(0, |(o, _)| o.len());
        if line_len > 0 && line_len >= block_len {
            let end = rest.find('\n').map_or(src.len(), |e| i + e);
            comments.push(make_comment(src, &idx, i, idx.pos(i).0, &src[i..end], d));
            i = end;
        } else if block_len > 0 {
            let (open, close) = block_d.unwrap();
            let from = i + open.len();
            let end = src[from..].find(close.as_str()).map_or(src.len(), |e| from + e + close.len());
            let end_line = idx.pos(end.saturating_sub(1)).0;
            comments.push(make_comment(src, &idx, i, end_line, &src[i..end], d));
            i = end;
        } else {
            let (line, col) = idx.pos(i);
            first[line].get_or_insert(col);
            i += c.len_utf8();
        }
    }
    Scan { comments, first_code_col: first, fallback: true, parse_errors: false }
}
// </dc 6e3ae3c0-7feb-4849-8a5e-dc9994e8fdec>

// <dc 5b852d4e-c5e6-4ede-8a81-01d947e72fe9>
fn scan_grammar(lang: Lang, src: &str) -> Result<Scan, ScanError> {
    let mut parser = Parser::new();
    parser.set_language(&lang.language()).map_err(|e| ScanError::Grammar(e.to_string()))?;
    let tree = parser.parse(src, None).ok_or_else(|| ScanError::Grammar("parse failed".into()))?;
    let idx = LineIndex::new(src);
    let d = lang.delims();
    let mut scan = Scan { first_code_col: vec![None; idx.lines()], parse_errors: tree.root_node().has_error(), ..Scan::default() };
    visit(tree.root_node(), src, &idx, &d, &mut scan);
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

// <dc c35545a3-b278-4c07-873f-01a143e37a1d>
/// Markdown: comments are HTML comments, found in HTML blocks and inline
/// HTML. Code fences and their contents are never scanned.
fn scan_markdown(src: &str) -> Result<Scan, ScanError> {
    let tree = MarkdownParser::default().parse(src.as_bytes(), None).ok_or_else(|| ScanError::Grammar("parse failed".into()))?;
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    collect_html(tree.block_tree().root_node(), "html_block", src, &mut ranges);
    for t in tree.inline_trees() {
        collect_html(t.root_node(), "html_tag", src, &mut ranges);
    }
    ranges.sort_unstable();
    ranges.dedup();
    // Drop ranges nested in an earlier one (an inline tag inside an HTML block).
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for r in ranges {
        if merged.last().is_none_or(|l| r.0 >= l.1) {
            merged.push(r);
        }
    }

    let idx = LineIndex::new(src);
    let d = Lang::Markdown.delims();
    let mut first = vec![None; idx.lines()];
    let mut comments = Vec::new();
    let mut cursor = 0;
    let scan_code = |from: usize, to: usize, first: &mut Vec<Option<usize>>| {
        for (off, c) in src[from..to].char_indices() {
            if !c.is_whitespace() {
                let (line, col) = idx.pos(from + off);
                first[line].get_or_insert(col);
            }
        }
    };
    for (s, e) in merged {
        scan_code(cursor, s, &mut first);
        comments.push(make_comment(src, &idx, s, idx.pos(e.saturating_sub(1)).0, &src[s..e], &d));
        cursor = e;
    }
    scan_code(cursor, src.len(), &mut first);
    Ok(Scan { comments, first_code_col: first, fallback: false, parse_errors: false })
}
// </dc c35545a3-b278-4c07-873f-01a143e37a1d>

// <dc a535ae45-bc37-4989-a810-81a913a22b19>
/// Finds `<!-- ... -->` pieces inside nodes of the given kind.
fn collect_html(node: Node, kind: &str, src: &str, out: &mut Vec<(usize, usize)>) {
    if node.kind() == kind {
        let (s, e) = (node.start_byte(), node.end_byte());
        let text = &src[s..e];
        let mut at = 0;
        while let Some(o) = text[at..].find("<!--") {
            let from = at + o;
            let to = text[from + 4..].find("-->").map_or(text.len(), |c| from + 4 + c + 3);
            out.push((s + from, s + to));
            at = to;
        }
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_html(child, kind, src, out);
    }
}
// </dc a535ae45-bc37-4989-a810-81a913a22b19>

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(path: &str, src: &str) -> Vec<String> {
        scan(Path::new(path), src).unwrap().comments.into_iter().map(|c| c.text).collect()
    }

    #[test]
    fn strips_delimiters() {
        let d = Lang::Go.delims();
        assert_eq!(strip_comment("// <dc 1/>", &d), "<dc 1/>");
        assert_eq!(strip_comment("/// <dc 1/>", &d), "<dc 1/>");
        assert_eq!(strip_comment("/* <dc 1/> */", &d), "<dc 1/>");
        assert_eq!(strip_comment("/**\n * <dc 1/>\n */", &d), "<dc 1/>");
    }

    #[test]
    fn go_ignores_strings() {
        let src = "package main\nvar s = \"// <dc 1/>\"\n// <dc 2/>\n";
        assert_eq!(texts("a.go", src), vec!["<dc 2/>"]);
    }

    #[test]
    fn go_code_lines_and_trailing() {
        let s = scan(Path::new("a.go"), "package main\n\n// c\nvar x = 1 // t\n").unwrap();
        assert!(s.is_code_line(1) && !s.is_code_line(2) && !s.is_code_line(3));
        assert_eq!(s.code_col(4), Some(0));
        assert_eq!(s.comments[1].start_col, 10);
    }

    #[test]
    fn rust_comments() {
        assert_eq!(texts("a.rs", "// <dc 1>\nfn f() {} /* <dc 2/> */\n/// <dc 3/>\nfn g() {}\n"), vec!["<dc 1>", "<dc 2/>", "<dc 3/>"]);
    }

    #[test]
    fn typescript_comments() {
        assert_eq!(texts("a.ts", "// <dc 1/>\nconst x: number = 1;\n"), vec!["<dc 1/>"]);
    }

    #[test]
    fn fallback_python() {
        let s = scan(Path::new("a.py"), "# <dc a>\nx = 1\n# </dc a>\n").unwrap();
        assert!(s.fallback);
        assert_eq!(s.comments.len(), 2);
        assert!(s.is_code_line(2) && !s.is_code_line(1));
    }

    #[test]
    fn a_byte_order_mark_is_not_code() {
        let s = scan(Path::new("a.py"), "\u{feff}# <dc a/>\nx = 1\n").unwrap();
        assert!(!s.is_code_line(1) && s.is_code_line(2));
        let d = crate::doc::analyze(&s);
        assert_eq!(d.items[0].start, 2);
    }

    #[test]
    fn unsupported() {
        assert!(matches!(scan(Path::new("a.json"), "{}"), Err(ScanError::Unsupported)));
    }

    #[test]
    fn markdown_comments_and_code_lines() {
        let src = "# Title\n\n<!-- <dc 1/> -->\ntext\n\n```\n<!-- <dc 2/> -->\n```\n";
        let s = scan(Path::new("a.md"), src).unwrap();
        assert_eq!(s.comments.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), vec!["<dc 1/>"]);
        assert!(s.is_code_line(1) && !s.is_code_line(3) && s.is_code_line(4) && s.is_code_line(7));
    }

    #[test]
    fn markdown_inline_trailing() {
        let s = scan(Path::new("a.md"), "some text <!-- <dc 1/> -->\n").unwrap();
        assert_eq!(s.comments.len(), 1);
        assert_eq!(s.comments[0].start_col, 10);
        assert_eq!(s.code_col(1), Some(0));
    }
}
