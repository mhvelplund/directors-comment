//! The line-delimited JSON protocol between `dc` and its language delegates.

use std::io::{self, BufRead, Write};
use std::process::ExitCode;

use serde::{Deserialize, Serialize};

pub const PROTOCOL: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hello {
    pub protocol: u32,
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub id: u64,
    pub filename: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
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

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scan {
    pub comments: Vec<Comment>,
    /// Per line (index 0 is line 1): byte column of the first code token.
    pub first_code_col: Vec<Option<usize>>,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, rename_all = "camelCase")]
pub enum Response {
    Scan { id: u64, scan: Scan },
    Error { id: u64, error: String },
}

/// The whole first line a delegate prints, wrapping its [`Hello`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelloLine {
    pub hello: Hello,
}

/// The first line a delegate prints: `{"hello":{"protocol":1,"name":...,"version":...}}`.
pub fn hello_line(name: &str, version: &str) -> String {
    let line = HelloLine { hello: Hello { protocol: PROTOCOL, name: name.into(), version: version.into() } };
    serde_json::to_string(&line).expect("a hello line always serializes")
}

/// Writes the hello, then answers each request line from `input` with one reply line until end of input.
pub fn serve_io<R: BufRead, W: Write>(
    name: &str,
    version: &str,
    mut scan: impl FnMut(&str, &str) -> Result<Scan, String>,
    input: R,
    mut output: W,
) -> io::Result<()> {
    writeln!(output, "{}", hello_line(name, version))?;
    output.flush()?;
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Request>(&line) {
            Ok(req) => match scan(&req.filename, &req.text) {
                Ok(scan) => Response::Scan { id: req.id, scan },
                Err(error) => Response::Error { id: req.id, error },
            },
            Err(e) => {
                // Without a readable request there is no id to answer; report on stderr and keep serving.
                eprintln!("dc-{name}: unreadable request: {e}");
                continue;
            }
        };
        writeln!(output, "{}", serde_json::to_string(&reply).expect("a reply always serializes"))?;
        output.flush()?;
    }
    Ok(())
}

/// Serves requests on stdin and stdout until end of input.
pub fn serve(name: &str, version: &str, scan: impl FnMut(&str, &str) -> Result<Scan, String>) -> ExitCode {
    match serve_io(name, version, scan, io::stdin().lock(), io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("dc-{name}: {e}");
            ExitCode::from(1)
        }
    }
}

/// A delegate's whole `main`: `--protocol` prints the hello line, anything else serves requests.
pub fn run(name: &str, version: &str, scan: impl FnMut(&str, &str) -> Result<Scan, String>) -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--protocol") {
        println!("{}", hello_line(name, version));
        return ExitCode::SUCCESS;
    }
    serve(name, version, scan)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Scan {
        Scan {
            comments: vec![Comment { start_line: 3, start_col: 4, start_char_col: 2, end_line: 3, text: "hi".into() }],
            first_code_col: vec![Some(0), None],
            parse_errors: false,
        }
    }

    fn run_io(input: &str, scan: impl FnMut(&str, &str) -> Result<Scan, String>) -> Vec<String> {
        let mut out = Vec::new();
        serve_io("rust", "0.3.0", scan, input.as_bytes(), &mut out).unwrap();
        String::from_utf8(out).unwrap().lines().map(String::from).collect()
    }

    #[test]
    fn hello_line_matches_spec() {
        assert_eq!(hello_line("rust", "0.3.0"), r#"{"hello":{"protocol":1,"name":"rust","version":"0.3.0"}}"#);
    }

    #[test]
    fn hello_line_parses_back() {
        let parsed: HelloLine = serde_json::from_str(&hello_line("rust", "0.3.0")).unwrap();
        assert_eq!(parsed.hello, Hello { protocol: PROTOCOL, name: "rust".into(), version: "0.3.0".into() });
    }

    #[test]
    fn request_round_trip() {
        let req = Request { id: 7, filename: "src/main.rs".into(), text: "fn main() {}\n".into() };
        let json = serde_json::to_string(&req).unwrap();
        assert_eq!(json, r#"{"id":7,"filename":"src/main.rs","text":"fn main() {}\n"}"#);
        assert_eq!(serde_json::from_str::<Request>(&json).unwrap(), req);
    }

    #[test]
    fn scan_serializes_camel_case() {
        let v = serde_json::to_value(sample()).unwrap();
        let c = &v["comments"][0];
        for key in ["startLine", "startCol", "startCharCol", "endLine", "text"] {
            assert!(c.get(key).is_some(), "missing {key}");
        }
        assert_eq!(v["firstCodeCol"], serde_json::json!([0, null]));
        assert_eq!(v["parseErrors"], false);
    }

    #[test]
    fn response_round_trips_both_shapes() {
        for r in [Response::Scan { id: 1, scan: sample() }, Response::Error { id: 2, error: "boom".into() }] {
            let json = serde_json::to_string(&r).unwrap();
            assert_eq!(serde_json::from_str::<Response>(&json).unwrap(), r);
        }
        assert_eq!(serde_json::to_string(&Response::Error { id: 2, error: "boom".into() }).unwrap(), r#"{"id":2,"error":"boom"}"#);
    }

    #[test]
    fn is_code_line_and_code_col() {
        let s = Scan { first_code_col: vec![None, Some(4), None, Some(0)], ..Scan::default() };
        assert!(!s.is_code_line(0));
        assert!(!s.is_code_line(1));
        assert!(s.is_code_line(2));
        assert!(!s.is_code_line(3));
        assert!(s.is_code_line(4));
        assert!(!s.is_code_line(5));
        assert_eq!(s.code_col(0), None);
        assert_eq!(s.code_col(1), None);
        assert_eq!(s.code_col(2), Some(4));
        assert_eq!(s.code_col(4), Some(0));
        assert_eq!(s.code_col(99), None);
    }

    #[test]
    fn serve_answers_in_order() {
        let input = "{\"id\":1,\"filename\":\"a.rs\",\"text\":\"x\"}\n{\"id\":2,\"filename\":\"b.rs\",\"text\":\"yy\"}\n";
        let lines = run_io(input, |f, t| Ok(Scan { first_code_col: vec![Some(t.len())], comments: vec![], parse_errors: f == "b.rs" }));
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], hello_line("rust", "0.3.0"));
        let a: Response = serde_json::from_str(&lines[1]).unwrap();
        let b: Response = serde_json::from_str(&lines[2]).unwrap();
        assert_eq!(a, Response::Scan { id: 1, scan: Scan { comments: vec![], first_code_col: vec![Some(1)], parse_errors: false } });
        assert_eq!(b, Response::Scan { id: 2, scan: Scan { comments: vec![], first_code_col: vec![Some(2)], parse_errors: true } });
    }

    #[test]
    fn serve_reports_scan_error_as_error_reply() {
        let lines = run_io("{\"id\":9,\"filename\":\"a.rs\",\"text\":\"\"}\n", |_, _| Err("bad grammar".into()));
        assert_eq!(lines[1], r#"{"id":9,"error":"bad grammar"}"#);
    }

    #[test]
    fn serve_ignores_blank_lines_and_stops_at_eof() {
        let lines = run_io("\n  \n{\"id\":1,\"filename\":\"a.rs\",\"text\":\"\"}\n\n", |_, _| Ok(Scan::default()));
        assert_eq!(lines.len(), 2);
        assert_eq!(run_io("", |_, _| Ok(Scan::default())), vec![hello_line("rust", "0.3.0")]);
    }
}
