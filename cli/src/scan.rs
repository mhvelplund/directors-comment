//! Comment scanning: where are the comments, and which lines hold code.
//!
//! The registry picks a language from the file name, and that language's
//! delegate (`dc-<language>`) reads the file. There is no built-in scanner.

use crate::delegate::{DelegateConfig, DelegateError, Delegates};
use crate::registry::{Detect, Registry};
use serde::Serialize;
use std::path::Path;

pub use dc_protocol::{Comment, Scan};

/// Everything a scan needs, made once per command so each language starts one delegate process.
pub struct Ctx {
    pub registry: Registry,
    pub delegates: Delegates,
}

impl Ctx {
    /// The embedded registry and the delegate directories from the environment.
    pub fn from_env() -> Ctx {
        Ctx { registry: Registry::embedded(), delegates: Delegates::new(DelegateConfig::from_env(None)) }
    }
}

#[derive(Debug)]
pub enum ScanError {
    /// No language claims the file name.
    Unsupported,
    /// Several languages claim the ending and no preference settles it.
    Ambiguous(Vec<String>),
    Delegate(DelegateError),
}

/// What a user needs to install a missing delegate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DelegateInfo {
    pub name: String,
    pub language: String,
    pub version: String,
    pub asset: String,
    pub url: String,
}

// <dc 0b6f9a8e-35d1-4c0a-b2a3-7f4c19e5d862>
/// The release asset of a language's delegate for the platform this `dc` was built for.
pub fn missing_info(language: &str) -> DelegateInfo {
    info_for(language, env!("DC_TARGET"), env!("CARGO_PKG_VERSION"))
}
// </dc 0b6f9a8e-35d1-4c0a-b2a3-7f4c19e5d862>

fn info_for(language: &str, target: &str, version: &str) -> DelegateInfo {
    let name = format!("dc-{language}");
    let exe = if target.contains("windows") { ".exe" } else { "" };
    let asset = format!("{name}-{target}{exe}");
    let url = format!("https://github.com/mhvelplund/directors-comment/releases/download/v{version}/{asset}");
    DelegateInfo { name, language: language.into(), version: version.into(), asset, url }
}

impl ScanError {
    // <dc 6d2e8b71-0f3a-4c59-8e16-a94d2c5b7e03>
    /// The finding code, message and install details for this error.
    pub fn describe(&self) -> (&'static str, String, Option<DelegateInfo>) {
        match self {
            ScanError::Unsupported => ("unsupported", "unsupported file type (no language delegate handles this file name)".into(), None),
            ScanError::Ambiguous(names) => (
                "unsupported",
                format!("unsupported file type (the ending is claimed by {} and no preference settles it)", names.join(", ")),
                None,
            ),
            ScanError::Delegate(DelegateError::Missing { language }) => {
                let info = missing_info(language);
                let message = format!(
                    "{language} files need the {} delegate (version {}), which was not found in DC_DELEGATE_DIR or on PATH; \
                     download {} and put it in one of those directories",
                    info.name, info.version, info.asset
                );
                ("missing-delegate", message, Some(info))
            }
            ScanError::Delegate(DelegateError::Failed { why, .. }) => ("delegate-failed", format!("delegate failed: {why}"), None),
        }
    }
    // </dc 6d2e8b71-0f3a-4c59-8e16-a94d2c5b7e03>
}

// <dc 5a9e3d17-c2b8-4f60-a1d4-8e7b0c6f2953>
/// The language for a file name. `first_line` is read only for names without a `.`, for the shebang rule.
pub fn language(registry: &Registry, path: &Path, first_line: impl FnOnce() -> Option<String>) -> Result<String, ScanError> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match registry.detect(&name, first_line) {
        Detect::Language(l) => Ok(l),
        Detect::Ambiguous(names) => Err(ScanError::Ambiguous(names)),
        Detect::Unknown => Err(ScanError::Unsupported),
    }
}
// </dc 5a9e3d17-c2b8-4f60-a1d4-8e7b0c6f2953>

// <dc 9d10d576-1bfc-4693-bbfd-4d66c5cc2547>
pub fn scan(ctx: &mut Ctx, path: &Path, src: &str, lang: Option<&str>) -> Result<Scan, ScanError> {
    let (language, src) = prepare(&ctx.registry, path, src, lang)?;
    ctx.delegates.scan(&language, &crate::util::display(path), src).map_err(ScanError::Delegate)
}
// </dc 9d10d576-1bfc-4693-bbfd-4d66c5cc2547>

// <dc 2e7c4b90-6f1d-4a38-b5e2-0d9a8c3f1b67>
/// Strips a byte order mark and picks the language: `lang` if given, otherwise from the file name and first line.
fn prepare<'a>(registry: &Registry, path: &Path, src: &'a str, lang: Option<&str>) -> Result<(String, &'a str), ScanError> {
    // A UTF-8 byte order mark is not code; left in, it would make line 1 look like it holds code before its comment,
    // and hide a shebang from the registry.
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let language = match lang {
        Some(l) => l.to_string(),
        None => language(registry, path, || src.lines().next().map(str::to_string))?,
    };
    Ok((language, src))
}
// </dc 2e7c4b90-6f1d-4a38-b5e2-0d9a8c3f1b67>

/// A context whose delegates are the ones `cargo build --workspace` put next to this test binary.
#[cfg(test)]
pub(crate) fn test_ctx() -> Ctx {
    // Unit-test binaries live in target/<profile>/deps, the delegates in target/<profile>.
    let exe = std::env::current_exe().unwrap();
    let dir = exe.parent().and_then(Path::parent).unwrap().to_path_buf();
    let cfg = DelegateConfig { dirs: vec![dir], ..DelegateConfig::from_env(None) };
    Ctx { registry: Registry::embedded(), delegates: Delegates::new(cfg) }
}

/// Scans with [`test_ctx`], failing loudly when the delegate was not built.
#[cfg(test)]
pub(crate) fn test_scan(path: &str, src: &str) -> Result<Scan, ScanError> {
    match scan(&mut test_ctx(), Path::new(path), src, None) {
        Err(ScanError::Delegate(DelegateError::Missing { language })) => {
            panic!("dc-{language} is missing: run `cargo build --workspace` first")
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_info_names_the_asset_for_the_target() {
        let linux = info_for("rust", "x86_64-unknown-linux-musl", "1.2.3");
        assert_eq!(linux.name, "dc-rust");
        assert_eq!(linux.language, "rust");
        assert_eq!(linux.version, "1.2.3");
        assert_eq!(linux.asset, "dc-rust-x86_64-unknown-linux-musl");
        assert_eq!(linux.url, "https://github.com/mhvelplund/directors-comment/releases/download/v1.2.3/dc-rust-x86_64-unknown-linux-musl");
        assert_eq!(info_for("go", "aarch64-apple-darwin", "1.2.3").asset, "dc-go-aarch64-apple-darwin");
        assert_eq!(info_for("go", "x86_64-pc-windows-msvc", "1.2.3").asset, "dc-go-x86_64-pc-windows-msvc.exe");
    }

    #[test]
    fn missing_info_uses_this_build() {
        let info = missing_info("rust");
        let exe = if env!("DC_TARGET").contains("windows") { ".exe" } else { "" };
        assert_eq!(info.asset, format!("dc-rust-{}{exe}", env!("DC_TARGET")));
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert!(info.url.ends_with(&format!("/v{}/{}", info.version, info.asset)));
    }

    #[test]
    fn a_byte_order_mark_is_not_code() {
        let s = test_scan("a.py", "\u{feff}# <dc a/>\nx = 1\n").unwrap();
        assert!(!s.is_code_line(1) && s.is_code_line(2));
        assert_eq!(s.comments[0].start_col, 0);
        let d = crate::doc::analyze(&s);
        assert_eq!(d.items[0].start, 2);
    }

    #[test]
    fn a_byte_order_mark_does_not_hide_a_shebang() {
        let (language, text) = prepare(&Registry::embedded(), Path::new("run"), "\u{feff}#!/bin/sh\necho hi\n", None).unwrap();
        assert_eq!((language.as_str(), text), ("shell", "#!/bin/sh\necho hi\n"));
    }

    #[test]
    fn unsupported() {
        assert!(matches!(test_scan("a.json", "{}"), Err(ScanError::Unsupported)));
        assert!(matches!(test_scan("Makefile", "all:\n"), Err(ScanError::Unsupported)));
    }

    #[test]
    fn an_unsettled_ending_is_ambiguous_and_starts_nothing() {
        let dir = std::env::temp_dir().join(format!("dc-scan-ambiguous-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // A preference for a language that does not claim `.h` settles nothing.
        std::fs::write(dir.join(crate::registry::OVERRIDE_FILE), "prefer:\n  .h: rust\n").unwrap();
        let over = crate::registry::load_override(&dir).unwrap().unwrap();
        let mut ctx = test_ctx();
        ctx.registry = ctx.registry.layered(over);
        match scan(&mut ctx, Path::new("x.h"), "int x;\n", None) {
            Err(ScanError::Ambiguous(names)) => assert_eq!(names, vec!["c", "cpp"]),
            other => panic!("{other:?}"),
        }
        let (code, message, info) = ScanError::Ambiguous(vec!["c".into(), "cpp".into()]).describe();
        assert_eq!((code, info), ("unsupported", None));
        assert!(message.contains("unsupported file type") && message.contains("c, cpp"), "{message}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_explicit_language_wins_over_the_file_name() {
        let s = scan(&mut test_ctx(), Path::new("notes.txt"), "// <dc a/>\nfn f() {}\n", Some("rust")).unwrap();
        assert_eq!(s.comments[0].text, "<dc a/>");
    }

    #[test]
    fn a_missing_delegate_is_described_with_its_asset() {
        let (code, message, info) = ScanError::Delegate(DelegateError::Missing { language: "rust".into() }).describe();
        assert_eq!(code, "missing-delegate");
        let info = info.unwrap();
        assert!(message.contains("dc-rust") && message.contains(&info.asset), "{message}");
        let (code, message, info) =
            ScanError::Delegate(DelegateError::Failed { language: "rust".into(), why: "dc-rust: boom".into() }).describe();
        assert_eq!((code, info), ("delegate-failed", None));
        assert!(message.contains("dc-rust: boom"), "{message}");
    }
}
