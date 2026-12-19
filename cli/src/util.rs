use std::path::{Component, Path, PathBuf};

/// Makes a path absolute and lexically normalized (no `.` or `..`),
/// without touching the file system.
pub fn abs(p: &Path) -> PathBuf {
    let full = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let mut out = PathBuf::new();
    for c in full.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Path as shown to users: relative to the working directory when inside
/// it, with `/` separators on every operating system.
pub fn display(p: &Path) -> String {
    let p = abs(p);
    let rel = std::env::current_dir().ok().map(|c| abs(&c)).and_then(|c| p.strip_prefix(c).ok().map(Path::to_path_buf));
    rel.unwrap_or(p).to_string_lossy().replace('\\', "/")
}

/// The first paragraph of a comment: the text up to the first blank line,
/// ignoring leading blank lines. Lines are joined with a single space.
pub fn summary(comment: &str) -> String {
    comment.lines().skip_while(|l| l.trim().is_empty()).take_while(|l| !l.trim().is_empty()).map(str::trim).collect::<Vec<_>>().join(" ")
}

/// Best-effort line (1-based) of a YAML mapping key, searching from `from`
/// (1-based). Falls back to `from`, because the YAML parser keeps no positions.
pub fn find_key_line(text: &str, key: &str, from: usize) -> usize {
    for (i, line) in text.lines().enumerate().skip(from.saturating_sub(1)) {
        let t = line.trim_start().trim_start_matches(['"', '\'']);
        if let Some(rest) = t.strip_prefix(key)
            && rest.starts_with(['"', '\'', ':'])
        {
            return i + 1;
        }
    }
    from.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_is_first_paragraph() {
        assert_eq!(summary("\n\nfirst line\nsecond line\n\nrest"), "first line second line");
        assert_eq!(summary("only"), "only");
        assert_eq!(summary(""), "");
    }

    #[test]
    fn key_lines() {
        let t = "a:\n  \"0\": x\n  1: y\n";
        assert_eq!(find_key_line(t, "0", 1), 2);
        assert_eq!(find_key_line(t, "1", 1), 3);
        assert_eq!(find_key_line(t, "nope", 1), 1);
    }
}
