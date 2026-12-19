use dc::scan::Ctx;
use dc::util::abs;
use dc::{FORMAT_VERSION, lint, show};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
dc: director's comments

Usage:
  dc show <file>:<line> [--git-root] [--stdin] [--lang <name>] [--language-id <id>]
                        [--delegate-dir <dir>]
      Print, as JSON, the comments of every anchor covering that line.
  dc lint [--format text|json] [--git-root] [--delegate-dir <dir>] [path...]
  dc lint [--format text|json] [--git-root] [--delegate-dir <dir>] --stdin-filename <file>
          [--lang <name>] [--language-id <id>]
      Check anchors and sidecars below the paths (default: .), or only the source
      text on stdin as if it were <file> (an editor's unsaved buffer).

Options:
  --git-root   A directory containing .git also ends the sidecar search.
  --stdin      (show) Read the file's text from stdin instead of from disk.
  --stdin-filename <file>
               (lint) Check stdin as <file>; sidecars are still read from disk.
  --lang <name>
               (show, lint --stdin-filename) Read the file with this language's delegate,
               whatever its name is. An unknown name is a usage error.
  --language-id <id>
               (show, lint --stdin-filename) An editor's language id, such as `cpp`. Used
               instead of the file name; an unknown id is ignored. --lang wins over it.
  --delegate-dir <dir>
               Look for delegates in <dir> before DC_DELEGATE_DIR and PATH.
  -V, --version
  -h, --help

Exit codes:
  0  success (for lint: no errors; warnings do not count)
  1  lint found errors
  2  usage error, or a file could not be checked: it could not be read, (lint)
     it is not valid UTF-8, its language delegate is missing or failed, or its
     .dc-languages.yaml is malformed

Comments are read by language delegates, `dc-<language>` executables found in
the directories listed in DC_DELEGATE_DIR, then on PATH.

A file named .dc-languages.yaml in a file's directory or a parent (the nearest one
wins, and a .git directory ends the search) adds languages and endings, and chooses
between languages that share an ending with `prefer: {.h: c}`. A malformed one is
an error (exit 2) that names the file.
";

// <dc d98bdd2e-2179-4599-8f87-6ff6998f114d>
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("show") => run_show(&args[1..]),
        Some("lint") => run_lint(&args[1..]),
        Some("-V" | "--version") => {
            println!("dc {} (format {FORMAT_VERSION})", env!("CARGO_PKG_VERSION"));
            0
        }
        Some("-h" | "--help") | None => {
            print!("{USAGE}");
            if args.is_empty() { 2 } else { 0 }
        }
        Some(other) => usage_error(&format!("unknown command `{other}`")),
    };
    ExitCode::from(code)
}
// </dc d98bdd2e-2179-4599-8f87-6ff6998f114d>

// <dc 2f6d0a8c-71b3-4e95-b0d4-5a9c3e8f1b76>
fn read_stdin() -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut b = Vec::new();
    std::io::stdin().read_to_end(&mut b)?;
    Ok(b)
}
// </dc 2f6d0a8c-71b3-4e95-b0d4-5a9c3e8f1b76>

// <dc b6b56535-b2d6-47b3-be64-6db21dcde053>
fn usage_error(msg: &str) -> u8 {
    eprintln!("dc: {msg}\n\n{USAGE}");
    2
}
// </dc b6b56535-b2d6-47b3-be64-6db21dcde053>

/// The values of the options shared by `show` and `lint --stdin-filename`.
#[derive(Default)]
struct LangOptions {
    lang: Option<String>,
    language_id: Option<String>,
    delegate_dir: Option<PathBuf>,
}

impl LangOptions {
    /// Takes the option named `a` and its value from `it`. `Ok(false)`: `a` is not one of these options.
    fn take<'a>(&mut self, a: &str, it: &mut impl Iterator<Item = &'a String>) -> Result<bool, String> {
        let slot = match a {
            "--lang" => &mut self.lang,
            "--language-id" => &mut self.language_id,
            "--delegate-dir" => {
                let dir = it.next().ok_or("--delegate-dir needs a directory")?;
                self.delegate_dir = Some(PathBuf::from(dir));
                return Ok(true);
            }
            _ => return Ok(false),
        };
        *slot = Some(it.next().ok_or(format!("{a} needs a value"))?.clone());
        Ok(true)
    }

    /// A context for these options. `--lang` must name a language of the registry that applies to `file`; the error
    /// is the exit code, after the message is printed.
    fn ctx(self, file: &str) -> Result<Ctx, u8> {
        let mut ctx = Ctx::new(self.delegate_dir);
        if let Some(lang) = &self.lang {
            let registry = match ctx.registry_for(abs(Path::new(file)).parent().unwrap_or(Path::new("."))) {
                Ok(r) => r,
                // The project's file is broken, not the command line: no usage text.
                Err(e) => {
                    eprintln!("dc: invalid language override: {e}");
                    return Err(2);
                }
            };
            if !registry.has_language(lang) {
                return Err(usage_error(&format!(
                    "unknown language `{lang}` for --lang; known languages: {}",
                    registry.names().join(", ")
                )));
            }
        }
        ctx.lang = self.lang;
        ctx.language_id = self.language_id;
        Ok(ctx)
    }
}

// <dc d77bf0ba-2cfc-4673-b122-7ea4c25112ae>
fn run_show(args: &[String]) -> u8 {
    let (mut target, mut git_root, mut stdin, mut opts) = (None, false, false, LangOptions::default());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match opts.take(a, &mut it) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(e) => return usage_error(&e),
        }
        match a.as_str() {
            "--git-root" => git_root = true,
            "--stdin" => stdin = true,
            "-h" | "--help" => {
                print!("{USAGE}");
                return 0;
            }
            s if s.starts_with("--") => return usage_error(&format!("unknown option `{s}`")),
            s if target.is_none() => target = Some(s),
            _ => return usage_error("show takes exactly one <file>:<line>"),
        }
    }
    let Some(target) = target else { return usage_error("show needs <file>:<line>") };
    let buffer = if stdin {
        match read_stdin() {
            Ok(b) => match String::from_utf8(b) {
                Ok(s) => Some(s),
                Err(_) => {
                    eprintln!("dc: stdin is not valid UTF-8");
                    return 2;
                }
            },
            Err(e) => {
                eprintln!("dc: cannot read stdin: {e}");
                return 2;
            }
        }
    } else {
        None
    };
    let file = show::parse_target(target).map_or(target, |(f, _)| f);
    let mut ctx = match opts.ctx(file) {
        Ok(c) => c,
        Err(code) => return code,
    };
    match show::show(&mut ctx, target, git_root, buffer) {
        Ok(v) => {
            println!("{}", serde_json::to_string_pretty(&v).unwrap());
            0
        }
        Err(e) => {
            // A delegate problem is also a JSON document on stdout, so tools need not parse the message.
            if let Some(v) = e.to_json() {
                println!("{}", serde_json::to_string_pretty(&v).unwrap());
            }
            eprintln!("dc: {}", e.message);
            2
        }
    }
}
// </dc d77bf0ba-2cfc-4673-b122-7ea4c25112ae>

// <dc 818cf43f-2eaf-4dfd-b588-3250a91a2dda>
fn run_lint(args: &[String]) -> u8 {
    let (mut paths, mut git_root, mut json, mut stdin_name) = (Vec::new(), false, false, None::<String>);
    let mut opts = LangOptions::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match opts.take(a, &mut it) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(e) => return usage_error(&e),
        }
        match a.as_str() {
            "--git-root" => git_root = true,
            "--format" => match it.next().map(String::as_str) {
                Some("json") => json = true,
                Some("text") => json = false,
                _ => return usage_error("--format takes `text` or `json`"),
            },
            "--stdin-filename" => match it.next() {
                Some(f) => stdin_name = Some(f.clone()),
                None => return usage_error("--stdin-filename needs a file name"),
            },
            "--format=json" => json = true,
            "--format=text" => json = false,
            "-h" | "--help" => {
                print!("{USAGE}");
                return 0;
            }
            s if s.starts_with("--") => return usage_error(&format!("unknown option `{s}`")),
            s => paths.push(s.to_string()),
        }
    }
    if stdin_name.is_none() {
        for (flag, set) in [("--lang", opts.lang.is_some()), ("--language-id", opts.language_id.is_some())] {
            if set && paths.is_empty() {
                return usage_error(&format!("{flag} needs --stdin-filename <file>: it applies only to lint of stdin"));
            }
            if set {
                return usage_error(&format!("{flag} cannot be combined with paths"));
            }
        }
    }
    let result = if let Some(name) = stdin_name {
        if !paths.is_empty() {
            return usage_error("--stdin-filename cannot be combined with paths");
        }
        let mut ctx = match opts.ctx(&name) {
            Ok(c) => c,
            Err(code) => return code,
        };
        match read_stdin() {
            Ok(bytes) => Ok(lint::lint_buffer(&mut ctx, &name, bytes, git_root)),
            Err(e) => Err(format!("cannot read stdin: {e}")),
        }
    } else {
        if paths.is_empty() {
            paths.push(".".into());
        }
        let mut ctx = Ctx::new(opts.delegate_dir);
        lint::lint(&mut ctx, &paths, git_root)
    };
    match result {
        Ok(findings) => {
            let (errors, warnings) = lint::counts(&findings);
            if json {
                println!("{}", lint::render_json(&findings));
            } else {
                print!("{}", lint::render_text(&findings));
                eprintln!("{errors} error(s), {warnings} warning(s)");
            }
            lint::exit_code(&findings)
        }
        Err(e) => {
            eprintln!("dc: {e}");
            2
        }
    }
}
// </dc 818cf43f-2eaf-4dfd-b588-3250a91a2dda>
