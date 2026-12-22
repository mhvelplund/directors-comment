//! A test-only delegate whose behaviour `FAKE_MODE` picks. It is never released.
//!
//! Modes: `ok`, `garbage`, `hang`, `hang-once`, `exit-early`, `error-reply`, `bad-hello`, `bad-protocol`, `no-hello`,
//! `count`.
//! When `FAKE_COUNT_FILE` is set, every mode first appends its process id as one line to that file, so tests can count
//! starts and check kills. `hang-once` hangs like `hang` if the file `FAKE_MARKER` names does not exist yet, creating it
//! first, and behaves like `ok` once it does.

use std::fs::OpenOptions;
use std::io::{self, BufRead, Write};
use std::process::ExitCode;
use std::time::Duration;

use dc_protocol::{Comment, Scan, hello_line, serve_io};

const NAME: &str = "fake";
const VERSION: &str = "0.0.0";

/// One comment `ok` on line 1, and one `firstCodeCol` entry per source line.
fn ok_scan(_filename: &str, text: &str) -> Result<Scan, String> {
    let comment = Comment { start_line: 1, start_col: 0, start_char_col: 0, end_line: 1, text: "ok".into() };
    Ok(Scan { comments: vec![comment], first_code_col: vec![None; text.lines().count()], parse_errors: false })
}

fn say(line: &str) {
    let mut out = io::stdout().lock();
    writeln!(out, "{line}").unwrap();
    out.flush().unwrap();
}

fn serve(scan: impl FnMut(&str, &str) -> Result<Scan, String>) -> ExitCode {
    match serve_io(NAME, VERSION, scan, io::stdin().lock(), io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(1),
    }
}

/// Says hello, then never answers.
fn hang() -> ExitCode {
    say(&hello_line(NAME, VERSION));
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

fn main() -> ExitCode {
    if let Some(file) = std::env::var_os("FAKE_COUNT_FILE") {
        let mut f = OpenOptions::new().create(true).append(true).open(file).unwrap();
        writeln!(f, "{}", std::process::id()).unwrap();
    }
    match std::env::var("FAKE_MODE").as_deref().unwrap_or("ok") {
        "ok" | "count" => serve(ok_scan),
        "error-reply" => serve(|_, _| Err("boom".into())),
        "garbage" => {
            say(&hello_line(NAME, VERSION));
            for _ in io::stdin().lock().lines() {
                say("this is not json");
            }
            ExitCode::SUCCESS
        }
        "hang-once" => {
            let marker = std::env::var_os("FAKE_MARKER").expect("hang-once needs FAKE_MARKER");
            if std::path::Path::new(&marker).exists() {
                serve(ok_scan)
            } else {
                std::fs::write(&marker, "").unwrap();
                hang()
            }
        }
        "hang" => hang(),
        "bad-hello" => {
            say("hello there");
            for _ in io::stdin().lock().lines() {}
            ExitCode::SUCCESS
        }
        // Like a version manager shim that cannot resolve its tool: gone before the hello.
        "no-hello" => ExitCode::from(1),
        "exit-early" => {
            say(&hello_line(NAME, VERSION));
            ExitCode::SUCCESS
        }
        "bad-protocol" => {
            say(r#"{"hello":{"protocol":99,"name":"fake","version":"0.0.0"}}"#);
            for _ in io::stdin().lock().lines() {}
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("dc-fake: unknown FAKE_MODE {other:?}");
            ExitCode::from(2)
        }
    }
}
