//! Anchor syntax: opening, closing and point tags, each made of the name `dc` and an id.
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
    // <dc 0b9adefb-a463-4549-8f2d-72ce76ea7627>
    pub fn id(&self) -> &str {
        match self {
            Tag::Open(i) | Tag::Close(i) | Tag::Point(i) => i,
        }
    }
    // </dc 0b9adefb-a463-4549-8f2d-72ce76ea7627>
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

// <dc 3dc260a8-4ee7-4429-b2cc-68249cbb97c1>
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
// </dc 3dc260a8-4ee7-4429-b2cc-68249cbb97c1>

// <dc 12e1fc2f-302e-4757-9be7-7c218826d6ea>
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
// </dc 12e1fc2f-302e-4757-9be7-7c218826d6ea>

/// Whether `text` holds `<dc` or `</dc` in any case: without either, no comment in it can be an anchor or a malformed
/// one, so it need not be scanned.
pub fn may_contain_tag(text: &str) -> bool {
    let b = text.as_bytes();
    (0..b.len()).any(|i| {
        b[i] == b'<' && {
            let j = if b.get(i + 1) == Some(&b'/') { i + 2 } else { i + 1 };
            b.get(j..j + 2).is_some_and(|n| n.eq_ignore_ascii_case(b"dc"))
        }
    })
}

// <dc 0b75e257-bc0a-475b-a6cd-d8152613f502>
/// Whether `id` is a valid id: one or more of `A-Za-z0-9_-`.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
// </dc 0b75e257-bc0a-475b-a6cd-d8152613f502>

// <dc ab3636b4-4a74-4abe-907d-05095e957e5b>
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
    let end = rest.find(|c: char| c.is_whitespace() || c == '>' || c == '/').unwrap_or(rest.len());
    let id = &rest[..end];
    if id.is_empty() {
        return Err("tag has no id".into());
    }
    if !valid_id(id) {
        return Err(format!("invalid id `{id}`: ids may contain only letters, digits, `_` and `-`"));
    }
    rest = &rest[end..];
    let point = rest.starts_with("/>");
    if point {
        rest = &rest[1..];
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
    let id = id.to_string();
    let tag = match (closing, point) {
        (true, _) => Tag::Close(id),
        (false, true) => Tag::Point(id),
        (false, false) => Tag::Open(id),
    };
    Ok((tag, rest))
}
// </dc ab3636b4-4a74-4abe-907d-05095e957e5b>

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
    fn ids_use_a_restricted_alphabet() {
        assert_eq!(tag("<dc 8f14e45f-ceea-467a-9575-a1b2c3d4e5f6/>"), Tag::Point("8f14e45f-ceea-467a-9575-a1b2c3d4e5f6".into()));
        assert_eq!(tag("<dc auth_flow-2>"), Tag::Open("auth_flow-2".into()));
        assert_eq!(tag("<dc 010>"), Tag::Open("010".into()));
        assert!(valid_id("A-z_0") && !valid_id("") && !valid_id("a b") && !valid_id("a/b") && !valid_id("a.b") && !valid_id("\u{e9}"));
    }

    #[test]
    fn invalid_ids_are_malformed() {
        for s in ["<dc \"auth flow\">", "<dc \"a\"/>", "<dc a.b>", "<dc caf\u{e9}/>", "<dc 'x'>"] {
            let Parsed::Malformed(why) = parse_comment(s) else { panic!("{s}") };
            assert!(why.contains("invalid id"), "{s}: {why}");
        }
    }

    #[test]
    fn plain_comments_are_not_anchors() {
        assert_eq!(parse_comment("just a comment"), Parsed::NotAnchor);
        assert_eq!(parse_comment("<dcfoo>"), Parsed::NotAnchor);
        assert_eq!(parse_comment("a < b"), Parsed::NotAnchor);
    }

    #[test]
    fn malformed() {
        for s in ["<dc>", "<dc >", "<dc a b>", "<dc a", "<dc a >", "</dc a/>", "<dc/>", "<dc a/b>", "<dc a x=1>", "<dc a\"b>"] {
            assert!(matches!(parse_comment(s), Parsed::Malformed(_)), "{s}: {:?}", parse_comment(s));
        }
    }

    #[test]
    fn shared_comments() {
        assert_eq!(parse_comment("see <dc 1/>"), Parsed::Shared);
        assert_eq!(parse_comment("<dc 1/> and more"), Parsed::Shared);
        assert_eq!(parse_comment("<dc 1>\nsecond line"), Parsed::Shared);
    }

    #[test]
    fn may_contain_tag_finds_opening_and_closing_tags_in_any_case() {
        for yes in ["# <dc a/>", "<DC a>", "x </Dc a>", "<dc", "</dc"] {
            assert!(may_contain_tag(yes), "{yes:?}");
        }
        for no in ["", "# just a comment", "< dc a>", "<d c>", "</ dc>", "<", "</"] {
            assert!(!may_contain_tag(no), "{no:?}");
        }
    }
}
