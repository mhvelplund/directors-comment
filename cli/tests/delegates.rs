//! Fixture tests for the language delegates: each runs the real `dc-<name>` binary over the protocol.

use dc_protocol::{Request, Response, Scan};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// The built delegate binary, next to the `dc` binary cargo built for this test.
fn delegate_bin(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_BIN_EXE_dc")).parent().unwrap().to_path_buf();
    let file = format!("dc-{name}{}", std::env::consts::EXE_SUFFIX);
    let path = dir.join(file);
    assert!(path.exists(), "{} is missing: run `cargo build --workspace` first", path.display());
    path
}

/// Starts the delegate, checks its hello, sends one request, closes stdin and returns the scan.
fn ask(name: &str, filename: &str, text: &str) -> Scan {
    let mut child = Command::new(delegate_bin(name)).arg("serve").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut hello = String::new();
    out.read_line(&mut hello).unwrap();
    assert_eq!(hello.trim_end(), dc_protocol::hello_line(name, env!("CARGO_PKG_VERSION")));
    let mut stdin = child.stdin.take().unwrap();
    let req = Request { id: 7, filename: filename.into(), text: text.into() };
    writeln!(stdin, "{}", serde_json::to_string(&req).unwrap()).unwrap();
    drop(stdin);
    let mut reply = String::new();
    out.read_line(&mut reply).unwrap();
    child.wait().unwrap();
    match serde_json::from_str::<Response>(&reply).unwrap() {
        Response::Scan { id: 7, scan } => scan,
        other => panic!("unexpected reply: {other:?}"),
    }
}

fn texts(scan: &Scan) -> Vec<&str> {
    scan.comments.iter().map(|c| c.text.as_str()).collect()
}

struct Row {
    delegate: &'static str,
    filename: &'static str,
    source: &'static str,
    comments: &'static [&'static str],
    /// 1-based lines that hold code.
    code_lines: &'static [usize],
}

const ROWS: &[Row] = &[
    Row {
        delegate: "go",
        filename: "a.go",
        source: "package main\nvar s = \"// <dc 1/>\"\n// <dc 2/>\n",
        comments: &["<dc 2/>"],
        code_lines: &[1, 2],
    },
    Row { delegate: "go", filename: "a.go", source: "package main\n\n// c\nvar x = 1 // t\n", comments: &["c", "t"], code_lines: &[1, 4] },
    Row {
        delegate: "rust",
        filename: "a.rs",
        source: "// <dc 1>\nfn f() {} /* <dc 2/> */\n/// <dc 3/>\nfn g() {}\n",
        comments: &["<dc 1>", "<dc 2/>", "<dc 3/>"],
        code_lines: &[2, 4],
    },
    Row {
        delegate: "typescript",
        filename: "a.ts",
        source: "// <dc 1/>\nconst x: number = 1;\n",
        comments: &["<dc 1/>"],
        code_lines: &[2],
    },
    Row {
        delegate: "typescript",
        filename: "A.TSX",
        source: "// <dc 1/>\nconst e = <div className=\"a\">hi</div>;\n",
        comments: &["<dc 1/>"],
        code_lines: &[2],
    },
    Row {
        delegate: "markdown",
        filename: "a.md",
        source: "# Title\n\n<!-- <dc 1/> -->\ntext\n\n```\n<!-- <dc 2/> -->\n```\n",
        comments: &["<dc 1/>"],
        code_lines: &[1, 4, 6, 7, 8],
    },
    Row {
        delegate: "python",
        filename: "a.py",
        source: "# <dc 1/>\ns = \"# <dc 2/>\"\n\n# c\nx = 1  # t\n",
        comments: &["<dc 1/>", "c", "t"],
        code_lines: &[2, 5],
    },
    Row {
        delegate: "python",
        filename: "a.py",
        source: "# <dc a>\ndef f():\n    \"\"\"# <dc b/>\"\"\"\n    return 1\n# </dc a>\n",
        comments: &["<dc a>", "</dc a>"],
        code_lines: &[2, 3, 4],
    },
    Row {
        delegate: "javascript",
        filename: "a.js",
        source: "// <dc 1/>\nconst s = \"// <dc 2/>\";\nlet x = 1; // t\n/* b */\n",
        comments: &["<dc 1/>", "t", "b"],
        code_lines: &[2, 3],
    },
    Row {
        delegate: "javascript",
        filename: "a.jsx",
        source: "// <dc 1/>\nconst e = <div>{/* in jsx */}hi</div>;\n",
        comments: &["<dc 1/>", "in jsx"],
        code_lines: &[2],
    },
    Row { delegate: "javascript", filename: "a.mjs", source: "export const x = 1; // t\n", comments: &["t"], code_lines: &[1] },
    Row {
        delegate: "c",
        filename: "a.c",
        source: "// <dc 1/>\nchar *s = \"// <dc 2/>\";\nint x; /* t */\n",
        comments: &["<dc 1/>", "t"],
        code_lines: &[2, 3],
    },
    Row { delegate: "c", filename: "a.h", source: "/* <dc 1/> */\nint f(void); // t\n", comments: &["<dc 1/>", "t"], code_lines: &[2] },
    Row {
        delegate: "cpp",
        filename: "a.cpp",
        source: "// <dc 1/>\nconst char *s = \"// <dc 2/>\";\nclass A {}; // t\n",
        comments: &["<dc 1/>", "t"],
        code_lines: &[2, 3],
    },
    Row {
        delegate: "cpp",
        filename: "a.h",
        source: "/* <dc 1/> */\nclass A { int x; }; // t\n",
        comments: &["<dc 1/>", "t"],
        code_lines: &[2],
    },
    Row {
        delegate: "shell",
        filename: "a.sh",
        source: "echo \"# <dc 1/>\"\n# <dc 2/>\necho $# # t\n",
        comments: &["<dc 2/>", "t"],
        code_lines: &[1, 3],
    },
    // The bash grammar reports a shebang line as a comment node, so it is a comment here too.
    Row { delegate: "shell", filename: "a.sh", source: "#!/bin/sh\necho hi\n", comments: &["!/bin/sh"], code_lines: &[2] },
];

#[test]
fn fixtures() {
    for row in ROWS {
        let scan = ask(row.delegate, row.filename, row.source);
        assert_eq!(texts(&scan), row.comments, "{} {:?}", row.delegate, row.source);
        let code: Vec<usize> = (1..=scan.first_code_col.len()).filter(|&l| scan.is_code_line(l)).collect();
        assert_eq!(code, row.code_lines, "{} {:?}", row.delegate, row.source);
    }
}

#[test]
fn trailing_comment_columns() {
    let go = ask("go", "a.go", "package main\n\n// c\nvar x = 1 // t\n");
    assert_eq!(go.comments[1].start_col, 10);
    assert_eq!(go.code_col(4), Some(0));
    let rs = ask("rust", "a.rs", "fn f() {} // t\n");
    assert_eq!((rs.comments[0].start_col, rs.comments[0].start_char_col), (10, 10));
    let ts = ask("typescript", "a.ts", "const x = 1; // t\n");
    assert_eq!(ts.comments[0].start_col, 13);
    let md = ask("markdown", "a.md", "some text <!-- <dc 1/> -->\n");
    assert_eq!(md.comments.len(), 1);
    assert_eq!(md.comments[0].start_col, 10);
    assert_eq!(md.code_col(1), Some(0));
}

#[test]
fn tsx_parses_only_with_the_tsx_grammar() {
    let src = "const e = <div>hi</div>;\n";
    assert!(!ask("typescript", "a.tsx", src).parse_errors);
    assert!(ask("typescript", "a.ts", src).parse_errors);
}

#[test]
fn non_ascii_text_before_a_comment_splits_byte_and_char_columns() {
    // "é" is 2 bytes and "日" is 3, so each comment starts 3 bytes after its character column.
    let go = ask("go", "a.go", "package main\nvar s = \"é日\" // t\n");
    assert_eq!((go.comments[0].start_line, go.comments[0].start_col, go.comments[0].start_char_col), (2, 16, 13));
    let rs = ask("rust", "a.rs", "let s = \"é日\"; // t\n");
    assert_eq!((rs.comments[0].start_col, rs.comments[0].start_char_col), (17, 14));
    let ts = ask("typescript", "a.ts", "const s = \"é日\"; // t\n");
    assert_eq!((ts.comments[0].start_col, ts.comments[0].start_char_col), (19, 16));
    let md = ask("markdown", "a.md", "é日 <!-- t -->\n");
    assert_eq!((md.comments[0].start_col, md.comments[0].start_char_col), (6, 3));
    let js = ask("javascript", "a.js", "const s = \"é日\"; // t\n");
    assert_eq!((js.comments[0].start_col, js.comments[0].start_char_col), (19, 16));
    let py = ask("python", "a.py", "s = \"é日\"  # t\n");
    assert_eq!((py.comments[0].start_col, py.comments[0].start_char_col), (13, 10));
    let c = ask("c", "a.c", "char *s = \"é日\"; // t\n");
    assert_eq!((c.comments[0].start_col, c.comments[0].start_char_col), (19, 16));
    let cpp = ask("cpp", "a.cpp", "const char *s = \"é日\"; // t\n");
    assert_eq!((cpp.comments[0].start_col, cpp.comments[0].start_char_col), (25, 22));
    let sh = ask("shell", "a.sh", "echo \"é日\" # t\n");
    assert_eq!((sh.comments[0].start_col, sh.comments[0].start_char_col), (13, 10));
}

#[test]
fn multi_line_block_comments_report_their_end_line() {
    let go = ask("go", "a.go", "package main\n/* a\n b\n c */\nvar x = 1\n");
    assert_eq!((go.comments[0].start_line, go.comments[0].end_line), (2, 4));
    let rs = ask("rust", "a.rs", "fn f() {}\n/* a\n b */\nfn g() {}\n");
    assert_eq!((rs.comments[0].start_line, rs.comments[0].end_line), (2, 3));
    let ts = ask("typescript", "a.ts", "/**\n * a\n */\nconst x = 1;\n");
    assert_eq!((ts.comments[0].start_line, ts.comments[0].end_line), (1, 3));
    let md = ask("markdown", "a.md", "text\n\n<!--\na\nb\n-->\n\nmore\n");
    assert_eq!((md.comments[0].start_line, md.comments[0].end_line), (3, 6));
}

#[test]
fn crlf_matches_lf() {
    let cases = [
        ("go", "a.go", "package main\n\n// c\nvar x = 1 // t\n/* a\n b */\n"),
        ("rust", "a.rs", "// <dc 1>\nfn f() {} /* <dc 2/> */\n/// <dc 3/>\nfn g() {}\n"),
        ("typescript", "a.ts", "// <dc 1/>\nconst x: number = 1; // t\n/* a\n b */\n"),
        ("javascript", "a.js", "// <dc 1/>\nconst x = 1; // t\n/* a\n b */\n"),
        ("python", "a.py", "# <dc 1/>\nx = 1  # t\n"),
        ("c", "a.c", "// <dc 1/>\nint x; // t\n/* a\n b */\n"),
        ("cpp", "a.cpp", "// <dc 1/>\nint x; // t\n/* a\n b */\n"),
        ("shell", "a.sh", "# <dc 1/>\necho hi # t\n"),
        ("markdown", "a.md", "# Title\n\n<!-- <dc 1/> -->\ntext <!-- t -->\n\n```\n<!-- no -->\n```\n"),
    ];
    for (delegate, filename, lf) in cases {
        let crlf = lf.replace('\n', "\r\n");
        let a = ask(delegate, filename, lf);
        let b = ask(delegate, filename, &crlf);
        let pos = |s: &Scan| s.comments.iter().map(|c| (c.start_line, c.start_col, c.start_char_col, c.end_line)).collect::<Vec<_>>();
        assert_eq!(pos(&a), pos(&b), "{delegate}");
        assert_eq!(texts(&a), texts(&b), "{delegate}");
        assert!(!a.comments.is_empty());
    }
}

#[test]
fn hello_and_protocol_flag() {
    for name in ["go", "rust", "typescript", "javascript", "python", "c", "cpp", "shell", "markdown"] {
        let out = Command::new(delegate_bin(name)).arg("--protocol").output().unwrap();
        assert!(out.status.success());
        let expected = dc_protocol::hello_line(name, env!("CARGO_PKG_VERSION"));
        assert_eq!(String::from_utf8(out.stdout).unwrap().trim_end(), expected);
    }
}

#[test]
fn syntax_errors_set_parse_errors_and_still_read_comments() {
    let cases = [
        ("javascript", "a.js", "// c\nconst = ;\n"),
        ("javascript", "a.jsx", "// c\nconst e = <div>;\n"),
        ("python", "a.py", "# c\ndef f(:\n"),
        ("c", "a.c", "// c\nint x = ;;; (\n"),
        ("c", "a.h", "// c\nint f( ;\n"),
        ("cpp", "a.cpp", "// c\nclass A { int x\n"),
        ("cpp", "a.h", "// c\nclass A { int x\n"),
        ("shell", "a.sh", "# c\nif then fi done (\n"),
    ];
    for (delegate, filename, src) in cases {
        let scan = ask(delegate, filename, src);
        assert!(scan.parse_errors, "{delegate} {filename}");
        assert_eq!(texts(&scan), ["c"], "{delegate} {filename}");
    }
    for (delegate, filename, src) in [("javascript", "a.js", "const x = 1;\n"), ("shell", "a.sh", "echo hi\n")] {
        assert!(!ask(delegate, filename, src).parse_errors);
    }
}

#[test]
fn cpp_keywords_parse_as_cpp_but_not_as_c() {
    let src = "template <typename T> class A { public: T x; };\n";
    assert!(!ask("cpp", "a.h", src).parse_errors);
    assert!(ask("c", "a.c", src).parse_errors);
}
