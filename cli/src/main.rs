use dc::{FORMAT_VERSION, lint, show};
use std::process::ExitCode;

const USAGE: &str = "\
dc: director's comments

Usage:
  dc show <file>:<line> [--git-root]
      Print, as JSON, the comments of every anchor covering that line.
  dc lint [--format text|json] [--git-root] [path...]
      Check anchors and sidecars below the paths (default: .).

Options:
  --git-root   A directory containing .git also ends the sidecar search.
  -V, --version
  -h, --help

Exit codes:
  0  success (for lint: no errors; warnings do not count)
  1  lint found errors
  2  usage error, or a file could not be read (lint: or is not valid UTF-8)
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

// <dc b6b56535-b2d6-47b3-be64-6db21dcde053>
fn usage_error(msg: &str) -> u8 {
    eprintln!("dc: {msg}\n\n{USAGE}");
    2
}
// </dc b6b56535-b2d6-47b3-be64-6db21dcde053>

// <dc d77bf0ba-2cfc-4673-b122-7ea4c25112ae>
fn run_show(args: &[String]) -> u8 {
    let (mut target, mut git_root) = (None, false);
    for a in args {
        match a.as_str() {
            "--git-root" => git_root = true,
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
    match show::show(target, git_root) {
        Ok(v) => {
            println!("{}", serde_json::to_string_pretty(&v).unwrap());
            0
        }
        Err(e) => {
            eprintln!("dc: {e}");
            2
        }
    }
}
// </dc d77bf0ba-2cfc-4673-b122-7ea4c25112ae>

// <dc 818cf43f-2eaf-4dfd-b588-3250a91a2dda>
fn run_lint(args: &[String]) -> u8 {
    let (mut paths, mut git_root, mut json) = (Vec::new(), false, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--git-root" => git_root = true,
            "--format" => match it.next().map(String::as_str) {
                Some("json") => json = true,
                Some("text") => json = false,
                _ => return usage_error("--format takes `text` or `json`"),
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
    if paths.is_empty() {
        paths.push(".".into());
    }
    match lint::lint(&paths, git_root) {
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
