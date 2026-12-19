//! Anchor syntax: `<dc ID>`, `</dc ID>` and `<dc ID/>`.
//!
//! Anchors look like HTML tags but are not XML. The tag name is matched
//! case-insensitively and ids case-sensitively. Tags take no attributes.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tag {
    Open(String),
    Close(String),
    Point(String),
}

impl Tag {
    pub fn id(&self) -> &str {
        match self {
            Tag::Open(i) | Tag::Close(i) | Tag::Point(i) => i,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    /// The comment is not an anchor.
    NotAnchor,
    Anchor(Tag),
    /// Starts like a tag but is not a valid one.
    Malformed(String),
    /// A tag shares its comment with other text (rule 4).
    Shared,
}

/// Interprets the text of one comment (delimiters already removed).
pub fn parse_comment(text: &str) -> Parsed {
    let Some(at) = find_tag_start(text) else {
        return Parsed::NotAnchor;
    };
    if !text[..at].trim().is_empty() {
        return Parsed::Shared;
    }
    match parse_tag(&text[at..]) {
        Ok((tag, rest)) if rest.trim().is_empty() => Parsed::Anchor(tag),
        Ok(_) => Parsed::Shared,
        Err(why) => Parsed::Malformed(why),
    }
}

/// Position of the first thing that looks like the start of a dc tag.
fn find_tag_start(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut from = 0;
    while let Some(i) = text[from..].find('<') {
        let at = from + i;
        let mut j = at + 1;
        if bytes.get(j) == Some(&b'/') {
            j += 1;
        }
        let name = text.get(j..j + 2);
        if name.is_some_and(|n| n.eq_ignore_ascii_case("dc")) {
            match bytes.get(j + 2) {
                None => return Some(at),
                Some(b) if b.is_ascii_whitespace() || *b == b'>' || *b == b'/' => return Some(at),
                _ => {}
            }
        }
        from = at + 1;
    }
    None
}

/// Strictly parses one tag at the start of `s`. Returns the tag and the rest.
fn parse_tag(s: &str) -> Result<(Tag, &str), String> {
    let mut rest = s.strip_prefix('<').unwrap();
    let closing = rest.starts_with('/');
    if closing {
        rest = &rest[1..];
    }
    rest = &rest[2..]; // "dc"
    let after_name = rest;
    rest = rest.trim_start();
    if rest.len() == after_name.len() {
        return Err(if after_name.starts_with('>') || after_name.starts_with("/>") {
            "tag has no id".into()
        } else {
            "expected whitespace and an id after the tag name".into()
        });
    }
    let (id, mut rest, quoted) = if let Some(q) = rest.strip_prefix('"') {
        let mut id = String::new();
        let mut chars = q.char_indices();
        let mut end = None;
        while let Some((i, c)) = chars.next() {
            match c {
                '\\' => match chars.next() {
                    Some((_, e @ ('"' | '\\'))) => id.push(e),
                    _ => return Err("invalid escape in quoted id (use \\\" or \\\\)".into()),
                },
                '"' => {
                    end = Some(i + 1);
                    break;
                }
                '\n' => return Err("an id cannot contain a newline".into()),
                c => id.push(c),
            }
        }
        match end {
            Some(e) => (id, &q[e..], true),
            None => return Err("unterminated quoted id".into()),
        }
    } else {
        let end = rest.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(rest.len());
        let word = &rest[..end];
        if word.contains('"') {
            return Err("an id containing quotes must be quoted".into());
        }
        (word.to_string(), &rest[end..], false)
    };
    let mut point = false;
    if !quoted && id.ends_with('/') {
        // `<dc 1/>`: the bare id ran up to `>`.
        if rest.starts_with('>') {
            point = true;
        }
    } else if quoted && rest.starts_with("/>") {
        point = true;
        rest = &rest[1..];
    }
    let id = if point && !quoted { id[..id.len() - 1].to_string() } else { id };
    if id.is_empty() {
        return Err("tag has no id".into());
    }
    let Some(rest) = rest.strip_prefix('>') else {
        return Err(if rest.is_empty() {
            "tag is not closed with `>`".into()
        } else {
            "unexpected text after the id (tags take no attributes)".into()
        });
    };
    if closing && point {
        return Err("a closing tag cannot be self-closing".into());
    }
    let tag = match (closing, point) {
        (true, _) => Tag::Close(id),
        (false, true) => Tag::Point(id),
        (false, false) => Tag::Open(id),
    };
    Ok((tag, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(s: &str) -> Tag {
        match parse_comment(s) {
            Parsed::Anchor(t) => t,
            other => panic!("{s}: {other:?}"),
        }
    }

    #[test]
    fn basic_tags() {
        assert_eq!(tag("<dc 0>"), Tag::Open("0".into()));
        assert_eq!(tag("</dc 0>"), Tag::Close("0".into()));
        assert_eq!(tag("<dc 1/>"), Tag::Point("1".into()));
        assert_eq!(tag("  <dc 1/>  "), Tag::Point("1".into()));
    }

    #[test]
    fn tag_name_is_case_insensitive_ids_are_not() {
        assert_eq!(tag("<DC x>"), Tag::Open("x".into()));
        assert_eq!(tag("<Dc x/>"), Tag::Point("x".into()));
        assert_ne!(tag("<dc A>"), tag("<dc a>"));
    }

    #[test]
    fn quoted_ids() {
        assert_eq!(tag("<dc \"auth flow\">"), Tag::Open("auth flow".into()));
        assert_eq!(tag("<dc \"a/b\"/>"), Tag::Point("a/b".into()));
        assert_eq!(tag("<dc \"say \\\"hi\\\"\">"), Tag::Open("say \"hi\"".into()));
    }

    #[test]
    fn ids_may_contain_slashes_and_dashes() {
        assert_eq!(tag("<dc a/b>"), Tag::Open("a/b".into()));
        assert_eq!(tag("<dc 8f14e45f-ceea-467a-9575-a1b2c3d4e5f6/>"), Tag::Point("8f14e45f-ceea-467a-9575-a1b2c3d4e5f6".into()));
    }

    #[test]
    fn plain_comments_are_not_anchors() {
        assert_eq!(parse_comment("just a comment"), Parsed::NotAnchor);
        assert_eq!(parse_comment("<dcfoo>"), Parsed::NotAnchor);
        assert_eq!(parse_comment("a < b"), Parsed::NotAnchor);
    }

    #[test]
    fn malformed() {
        for s in ["<dc>", "<dc >", "<dc a b>", "<dc a", "<dc a >", "</dc a/>", "<dc \"a>", "<dc a\"b>", "<dc/>", "<dc a x=1>"] {
            assert!(matches!(parse_comment(s), Parsed::Malformed(_)), "{s}: {:?}", parse_comment(s));
        }
    }

    #[test]
    fn shared_comments() {
        assert_eq!(parse_comment("see <dc 1/>"), Parsed::Shared);
        assert_eq!(parse_comment("<dc 1/> and more"), Parsed::Shared);
        assert_eq!(parse_comment("<dc 1>\nsecond line"), Parsed::Shared);
    }
}
