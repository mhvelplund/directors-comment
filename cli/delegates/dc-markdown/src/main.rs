//! Markdown delegate: comments are HTML comments, found in HTML blocks and inline
//! HTML. Code fences and their contents are never scanned.

use dc_protocol::Scan;
use dc_scan::{Delims, LineIndex, make_comment};
use std::process::ExitCode;
use tree_sitter::Node;
use tree_sitter_md::MarkdownParser;

fn main() -> ExitCode {
    dc_protocol::run("markdown", env!("CARGO_PKG_VERSION"), |_file, text| scan_markdown(text))
}

// <dc c35545a3-b278-4c07-873f-01a143e37a1d>
fn scan_markdown(src: &str) -> Result<Scan, String> {
    let tree = MarkdownParser::default().parse(src.as_bytes(), None).ok_or_else(|| "parse failed".to_string())?;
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
    let d = Delims { line: vec![], block: vec![("<!--".into(), "-->".into())] };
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
    Ok(Scan { comments, first_code_col: first, parse_errors: false })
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
