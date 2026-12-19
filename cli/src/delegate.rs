//! The client side of the delegate protocol: finds `dc-<language>` executables and keeps one session per language.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dc_protocol::{HelloLine, PROTOCOL, Request, Response, Scan};

/// How long a request may take unless `DC_DELEGATE_TIMEOUT_MS` says otherwise.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a dropped pool waits for a delegate to exit after its stdin closes, before killing it.
const EXIT_GRACE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelegateConfig {
    /// Directories searched in order before `PATH`.
    pub dirs: Vec<PathBuf>,
    /// The longest wait for the hello or for one reply.
    pub timeout: Duration,
    /// Extra environment variables for every delegate process.
    pub env: Vec<(String, String)>,
}

impl DelegateConfig {
    /// The `--delegate-dir` flag first, then each entry of `DC_DELEGATE_DIR`; the timeout from `DC_DELEGATE_TIMEOUT_MS`.
    pub fn from_env(flag_dir: Option<PathBuf>) -> DelegateConfig {
        from_parts(flag_dir, std::env::var_os("DC_DELEGATE_DIR"), std::env::var("DC_DELEGATE_TIMEOUT_MS").ok())
    }
}

fn from_parts(flag_dir: Option<PathBuf>, dir_list: Option<OsString>, timeout_ms: Option<String>) -> DelegateConfig {
    let mut dirs: Vec<PathBuf> = flag_dir.into_iter().collect();
    if let Some(list) = dir_list {
        dirs.extend(std::env::split_paths(&list).filter(|d| !d.as_os_str().is_empty()));
    }
    let timeout = timeout_ms.and_then(|ms| ms.trim().parse().ok()).map_or(DEFAULT_TIMEOUT, Duration::from_millis);
    DelegateConfig { dirs, timeout, env: Vec::new() }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DelegateError {
    /// No `dc-<language>` executable was found.
    Missing { language: String },
    /// The delegate was found but could not be used: it crashed, hung, spoke garbage or reported an error.
    Failed { language: String, why: String },
}

/// The executable file name of a delegate on this platform.
fn exe_name(name: &str) -> String {
    format!("dc-{name}{}", std::env::consts::EXE_SUFFIX)
}

/// The first `dc-<name>[.exe]` in `cfg.dirs`, then in the `PATH` directories.
pub fn find(name: &str, cfg: &DelegateConfig) -> Option<PathBuf> {
    let file = exe_name(name);
    let path_dirs = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    cfg.dirs.iter().chain(path_dirs.iter()).map(|d| d.join(&file)).find(|p| p.is_file())
}

/// One running delegate. Requests go to a writer thread and replies come back from a reader thread, so a large
/// request and a large reply can be in the pipes at once and every wait is bounded by the timeout.
struct Session {
    child: Child,
    requests: Option<Sender<String>>,
    replies: Receiver<String>,
    threads: Vec<JoinHandle<()>>,
    next_id: u64,
}

impl Session {
    fn start(path: &Path, cfg: &DelegateConfig) -> Result<Session, String> {
        let mut child = Command::new(path)
            .arg("serve")
            .envs(cfg.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("could not start {}: {e}", path.display()))?;
        let stdin = child.stdin.take().expect("stdin is piped");
        let stdout = child.stdout.take().expect("stdout is piped");
        let (req_tx, req_rx) = mpsc::channel::<String>();
        let (reply_tx, reply_rx) = mpsc::channel::<String>();
        let writer = std::thread::spawn(move || write_requests(stdin, req_rx));
        let reader = std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if reply_tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut session = Session { child, requests: Some(req_tx), replies: reply_rx, threads: vec![writer, reader], next_id: 1 };
        match session.hello(cfg.timeout) {
            Ok(()) => Ok(session),
            Err(why) => {
                session.kill();
                Err(why)
            }
        }
    }

    fn hello(&mut self, timeout: Duration) -> Result<(), String> {
        let line = self.next_line(timeout, "hello")?;
        let hello = serde_json::from_str::<HelloLine>(&line).map_err(|e| format!("bad hello {line:?}: {e}"))?.hello;
        if hello.protocol != PROTOCOL {
            return Err(format!("the delegate speaks protocol {}, dc speaks protocol {PROTOCOL}", hello.protocol));
        }
        Ok(())
    }

    /// The next non-blank line from the delegate, waiting at most `timeout`.
    fn next_line(&mut self, timeout: Duration, what: &str) -> Result<String, String> {
        let deadline = Instant::now() + timeout;
        loop {
            match self.replies.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(line) if line.trim().is_empty() => continue,
                Ok(line) => return Ok(line),
                Err(RecvTimeoutError::Timeout) => {
                    return Err(format!("no {what} within {} ms", timeout.as_millis()));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(match self.exit_status() {
                        Some(status) => format!("the delegate exited ({status}) before its {what}"),
                        None => format!("the delegate closed its output before its {what}"),
                    });
                }
            }
        }
    }

    /// The exit status, if the delegate exits within a moment of closing its output.
    fn exit_status(&mut self) -> Option<std::process::ExitStatus> {
        let deadline = Instant::now() + Duration::from_millis(500);
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) => return Some(status),
                Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
                _ => return None,
            }
        }
    }

    fn scan(&mut self, filename: &str, text: &str, timeout: Duration) -> Result<Scan, String> {
        let id = self.next_id;
        self.next_id += 1;
        let req = Request { id, filename: filename.into(), text: text.into() };
        let line = serde_json::to_string(&req).expect("a request always serializes");
        // If the writer has stopped, the pipe broke; the reader then sees the end of output, reported below.
        if let Some(tx) = &self.requests {
            let _ = tx.send(line);
        }
        let line = self.next_line(timeout, "reply")?;
        match serde_json::from_str::<Response>(&line) {
            Ok(Response::Scan { id: got, scan }) if got == id => Ok(scan),
            Ok(Response::Error { id: got, error }) if got == id => Err(format!("the delegate reported: {error}")),
            Ok(Response::Scan { id: got, .. } | Response::Error { id: got, .. }) => {
                Err(format!("expected a reply to request {id}, got one to {got}"))
            }
            Err(e) => Err(format!("bad reply {:?}: {e}", truncate(&line))),
        }
    }

    fn kill(&mut self) {
        self.requests = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.join();
    }

    /// Closes stdin, gives the delegate a moment to exit, then kills it.
    fn close(&mut self) {
        self.requests = None;
        let deadline = Instant::now() + EXIT_GRACE;
        while Instant::now() < deadline {
            match self.child.try_wait() {
                Ok(Some(_)) => return self.join(),
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                Err(_) => break,
            }
        }
        self.kill();
    }

    fn join(&mut self) {
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

fn write_requests(mut stdin: ChildStdin, requests: Receiver<String>) {
    for line in requests {
        if writeln!(stdin, "{line}").and_then(|()| stdin.flush()).is_err() {
            break;
        }
    }
    // Dropping stdin here closes the pipe, which tells the delegate to exit.
}

/// A bad reply line can be the whole of a large scan; keep error messages readable.
fn truncate(line: &str) -> &str {
    match line.char_indices().nth(200) {
        Some((i, _)) => &line[..i],
        None => line,
    }
}

enum Slot {
    Live(Session),
    Missing,
    Failed(String),
}

/// A pool of delegate sessions: at most one process per language for the lifetime of the value. A language whose
/// delegate failed stays failed and is not started again.
pub struct Delegates {
    cfg: DelegateConfig,
    slots: HashMap<String, Slot>,
}

impl Delegates {
    pub fn new(cfg: DelegateConfig) -> Delegates {
        Delegates { cfg, slots: HashMap::new() }
    }

    pub fn scan(&mut self, language: &str, filename: &str, text: &str) -> Result<Scan, DelegateError> {
        let slot = self.slots.entry(language.to_string()).or_insert_with(|| match find(language, &self.cfg) {
            None => Slot::Missing,
            Some(path) => match Session::start(&path, &self.cfg) {
                Ok(session) => Slot::Live(session),
                Err(why) => Slot::Failed(format!("dc-{language}: {why}")),
            },
        });
        let result = match slot {
            Slot::Missing => return Err(DelegateError::Missing { language: language.to_string() }),
            Slot::Failed(why) => return Err(DelegateError::Failed { language: language.to_string(), why: why.clone() }),
            Slot::Live(session) => session.scan(filename, text, self.cfg.timeout),
        };
        result.map_err(|why| {
            let why = format!("dc-{language}: {why}");
            if let Slot::Live(mut session) = std::mem::replace(slot, Slot::Failed(why.clone())) {
                session.kill();
            }
            DelegateError::Failed { language: language.to_string(), why }
        })
    }
}

impl Drop for Delegates {
    fn drop(&mut self) {
        for slot in self.slots.values_mut() {
            if let Slot::Live(session) = slot {
                session.close();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_parts_orders_flag_then_list_and_reads_the_timeout() {
        let list = std::env::join_paths(["/a", "/b c"]).unwrap();
        let cfg = from_parts(Some("/flag".into()), Some(list), Some("250".into()));
        assert_eq!(cfg.dirs, vec![PathBuf::from("/flag"), PathBuf::from("/a"), PathBuf::from("/b c")]);
        assert_eq!(cfg.timeout, Duration::from_millis(250));
        assert!(cfg.env.is_empty());
    }

    #[test]
    fn from_parts_defaults() {
        let cfg = from_parts(None, None, None);
        assert!(cfg.dirs.is_empty());
        assert_eq!(cfg.timeout, DEFAULT_TIMEOUT);
        assert_eq!(from_parts(None, Some(OsString::new()), Some("soon".into())), cfg);
    }

    #[test]
    fn truncate_keeps_short_lines_and_cuts_on_a_char_boundary() {
        assert_eq!(truncate("abc"), "abc");
        let long = "é".repeat(300);
        assert_eq!(truncate(&long).chars().count(), 200);
    }
}
