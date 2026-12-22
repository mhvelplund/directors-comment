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

/// How long a request may take unless `DC_DELEGATE_TIMEOUT_MS` says otherwise. A request for a large text may take
/// longer: see [`request_timeout`].
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
/// How many times in a row a language's delegate may hang or die mid-request and be started again for the next file.
const MAX_RESTARTS: u32 = 3;
/// How long a dropped pool waits for a delegate to exit after its stdin closes, before killing it.
const EXIT_GRACE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelegateConfig {
    /// Directories searched in order before `PATH`.
    pub dirs: Vec<PathBuf>,
    /// The longest wait for the hello, and for one reply to a text of up to 10 MiB.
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
    // `--delegate-dir` and `DC_DELEGATE_DIR` are the user's own choice, so a relative entry is kept and means a
    // directory below the working directory `dc` was started in. `PATH` entries, by contrast, must be absolute (see
    // `find_in`): a relative one would run whatever a checked-out repository puts there.
    let cwd = std::env::current_dir().ok();
    let dirs = dirs
        .into_iter()
        .map(|d| match &cwd {
            Some(cwd) if d.is_relative() && !d.has_root() => cwd.join(d),
            _ => d,
        })
        .collect();
    // A value that is not a positive number of milliseconds (`0`, `soon`, empty) is ignored, like an unset variable.
    let timeout =
        timeout_ms.and_then(|ms| ms.trim().parse::<u64>().ok()).filter(|&ms| ms > 0).map_or(DEFAULT_TIMEOUT, Duration::from_millis);
    DelegateConfig { dirs, timeout, env: Vec::new() }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DelegateError {
    /// No `dc-<language>` executable was found.
    Missing { language: String },
    /// The delegate was found but could not be used: it crashed, hung, spoke garbage or reported an error.
    /// `replaceable`: it was found on `PATH` and never got past its hello, so a copy in one of the explicit
    /// directories, which are searched first, would be used instead.
    Failed { language: String, why: String, replaceable: bool },
}

/// The executable file name of a delegate on this platform, or `None` for a name that is not a valid language name
/// (so it can hold no path separator or `..`). The registry rejects such names already; this is the last line.
fn exe_name(name: &str) -> Option<String> {
    crate::registry::valid_name(name).then(|| format!("dc-{name}{}", std::env::consts::EXE_SUFFIX))
}

/// The first `dc-<name>[.exe]` in `cfg.dirs`, then in the absolute `PATH` directories.
pub fn find(name: &str, cfg: &DelegateConfig) -> Option<PathBuf> {
    find_in(name, cfg, std::env::var_os("PATH")).map(|(path, _)| path)
}

/// [`find`], also saying whether the executable came from `PATH` rather than from `cfg.dirs`.
fn find_in(name: &str, cfg: &DelegateConfig, path_var: Option<OsString>) -> Option<(PathBuf, bool)> {
    let file = exe_name(name)?;
    // An empty or relative `PATH` entry (such as `./node_modules/.bin`) would resolve against the working directory.
    let path_dirs = path_var.map(|p| std::env::split_paths(&p).filter(|d| d.is_absolute()).collect::<Vec<_>>()).unwrap_or_default();
    let dirs = cfg.dirs.iter().map(|d| (d, false)).chain(path_dirs.iter().map(|d| (d, true)));
    dirs.map(|(d, on_path)| (d.join(&file), on_path)).find(|(p, _)| p.is_file())
}

/// The wait for the reply to a request of `len` bytes: `base`, or one second per MiB if that is longer, so a huge file
/// is not cut off by a limit meant for ordinary ones.
fn request_timeout(base: Duration, len: usize) -> Duration {
    base.max(Duration::from_millis((len as u64).saturating_mul(1000) >> 20))
}

/// Why a request got no usable reply.
enum RequestError {
    /// The delegate hung or went away mid-request; the next file may be read by a fresh process.
    Lost(String),
    /// The delegate answered, but with an error or nonsense; it is not to be trusted with other files either.
    Broken(String),
}

/// Why [`Session::next_line`] got no line.
enum LineError {
    Timeout(String),
    Closed(String),
}

impl LineError {
    fn message(self) -> String {
        match self {
            LineError::Timeout(m) | LineError::Closed(m) => m,
        }
    }
}

/// One running delegate. Requests go to a writer thread and replies come back from a reader thread, so a large
/// request and a large reply can be in the pipes at once and every wait is bounded by the timeout.
struct Session {
    child: Child,
    requests: Option<Sender<String>>,
    replies: Receiver<String>,
    threads: Vec<JoinHandle<()>>,
    next_id: u64,
    /// Replies received so far. A delegate that dies before its first reply is broken, not unlucky.
    served: u64,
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
        let mut session =
            Session { child, requests: Some(req_tx), replies: reply_rx, threads: vec![writer, reader], next_id: 1, served: 0 };
        match session.hello(cfg.timeout) {
            Ok(()) => Ok(session),
            Err(why) => {
                session.kill();
                Err(why)
            }
        }
    }

    fn hello(&mut self, timeout: Duration) -> Result<(), String> {
        let line = self.next_line(timeout, "hello").map_err(LineError::message)?;
        let hello = serde_json::from_str::<HelloLine>(&line).map_err(|e| format!("bad hello {line:?}: {e}"))?.hello;
        if hello.protocol != PROTOCOL {
            return Err(format!("the delegate speaks protocol {}, dc speaks protocol {PROTOCOL}", hello.protocol));
        }
        Ok(())
    }

    /// The next non-blank line from the delegate, waiting at most `timeout`.
    fn next_line(&mut self, timeout: Duration, what: &str) -> Result<String, LineError> {
        let deadline = Instant::now() + timeout;
        loop {
            match self.replies.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(line) if line.trim().is_empty() => continue,
                Ok(line) => return Ok(line),
                Err(RecvTimeoutError::Timeout) => {
                    return Err(LineError::Timeout(format!("no {what} within {} ms", timeout.as_millis())));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(LineError::Closed(match self.exit_status() {
                        Some(status) => format!("the delegate exited ({status}) before its {what}"),
                        None => format!("the delegate closed its output before its {what}"),
                    }));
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

    fn scan(&mut self, filename: &str, text: &str, timeout: Duration) -> Result<Scan, RequestError> {
        let id = self.next_id;
        self.next_id += 1;
        let req = Request { id, filename: filename.into(), text: text.into() };
        let line = serde_json::to_string(&req).expect("a request always serializes");
        // If the writer has stopped, the pipe broke; the reader then sees the end of output, reported below.
        if let Some(tx) = &self.requests {
            let _ = tx.send(line);
        }
        // A broken pipe while writing also ends here: the writer stops, and the reader sees the output close.
        let line = match self.next_line(timeout, "reply") {
            Ok(line) => line,
            Err(LineError::Timeout(why)) => return Err(RequestError::Lost(why)),
            Err(LineError::Closed(why)) if self.served > 0 => return Err(RequestError::Lost(why)),
            Err(LineError::Closed(why)) => return Err(RequestError::Broken(why)),
        };
        let result = match serde_json::from_str::<Response>(&line) {
            Ok(Response::Scan { id: got, scan }) if got == id => Ok(scan),
            Ok(Response::Error { id: got, error }) if got == id => Err(format!("the delegate reported: {error}")),
            Ok(Response::Scan { id: got, .. } | Response::Error { id: got, .. }) => {
                Err(format!("expected a reply to request {id}, got one to {got}"))
            }
            Err(e) => Err(format!("bad reply {:?}: {e}", truncate(&line))),
        };
        self.served += 1;
        result.map_err(RequestError::Broken)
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
    Failed { why: String, replaceable: bool },
}

/// A pool of delegate sessions: at most one live process per language at a time. A delegate that could not start,
/// greeted badly or answered with an error or nonsense stays failed and is not started again. One that hung or died
/// mid-request is killed, and the next file of its language starts a fresh process, up to [`MAX_RESTARTS`] times in a
/// row without a good reply in between.
pub struct Delegates {
    cfg: DelegateConfig,
    slots: HashMap<String, Slot>,
    /// Per language, the requests lost in a row since its last good reply.
    lost: HashMap<String, u32>,
}

impl Delegates {
    pub fn new(cfg: DelegateConfig) -> Delegates {
        Delegates { cfg, slots: HashMap::new(), lost: HashMap::new() }
    }

    pub fn scan(&mut self, language: &str, filename: &str, text: &str) -> Result<Scan, DelegateError> {
        if !crate::registry::valid_name(language) {
            return Err(DelegateError::Failed {
                language: language.to_string(),
                why: format!("`{language}` is not a valid language name, so no delegate is looked for"),
                replaceable: false,
            });
        }
        let slot = self.slots.entry(language.to_string()).or_insert_with(|| {
            match find_in(language, &self.cfg, std::env::var_os("PATH")) {
                None => Slot::Missing,
                Some((path, on_path)) => match Session::start(&path, &self.cfg) {
                    Ok(session) => Slot::Live(session),
                    // A `PATH` hit is named, because the user did not choose it and may not know it is there.
                    Err(why) if on_path => {
                        let why = format!(
                            "dc-{language}: {why} (found on PATH: {}; a copy in --delegate-dir or DC_DELEGATE_DIR is used first)",
                            path.display()
                        );
                        Slot::Failed { why, replaceable: true }
                    }
                    Err(why) => Slot::Failed { why: format!("dc-{language}: {why}"), replaceable: false },
                },
            }
        });
        let result = match slot {
            Slot::Missing => return Err(DelegateError::Missing { language: language.to_string() }),
            Slot::Failed { why, replaceable } => {
                return Err(DelegateError::Failed { language: language.to_string(), why: why.clone(), replaceable: *replaceable });
            }
            Slot::Live(session) => session.scan(filename, text, request_timeout(self.cfg.timeout, text.len())),
        };
        // It greeted well enough to be asked, so whatever went wrong now is not for another copy to fix.
        let failed = |why: String| DelegateError::Failed { language: language.to_string(), why, replaceable: false };
        match result {
            Ok(scan) => {
                self.lost.remove(language);
                Ok(scan)
            }
            Err(RequestError::Broken(why)) => {
                let why = format!("dc-{language}: {why}");
                if let Slot::Live(mut session) = std::mem::replace(slot, Slot::Failed { why: why.clone(), replaceable: false }) {
                    session.kill();
                }
                Err(failed(why))
            }
            Err(RequestError::Lost(why)) => {
                let lost = self.lost.entry(language.to_string()).or_insert(0);
                *lost += 1;
                let why = if *lost >= MAX_RESTARTS {
                    let why = format!("dc-{language}: {why}; it hung or exited {lost} times in a row, so it is not started again");
                    if let Slot::Live(mut session) = std::mem::replace(slot, Slot::Failed { why: why.clone(), replaceable: false }) {
                        session.kill();
                    }
                    why
                } else {
                    // Only this file failed: the next one gets a fresh process.
                    if let Some(Slot::Live(mut session)) = self.slots.remove(language) {
                        session.kill();
                    }
                    format!("dc-{language}: {why}")
                };
                Err(failed(why))
            }
        }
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
        let root = std::env::current_dir().unwrap().join("root");
        let (a, b) = (root.join("a"), root.join("b c"));
        let list = std::env::join_paths([&a, &b]).unwrap();
        let cfg = from_parts(Some(root.join("flag")), Some(list), Some("250".into()));
        assert_eq!(cfg.dirs, vec![root.join("flag"), a, b]);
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
    fn explicit_relative_dirs_resolve_against_the_working_directory() {
        let cwd = std::env::current_dir().unwrap();
        let list = std::env::join_paths(["rel/list"]).unwrap();
        let cfg = from_parts(Some("rel-flag".into()), Some(list), None);
        assert_eq!(cfg.dirs, vec![cwd.join("rel-flag"), cwd.join("rel/list")]);
    }

    #[test]
    fn path_entries_that_are_not_absolute_are_skipped() {
        // Unit tests run in the package directory, so this relative directory is real.
        let rel = PathBuf::from("target").join(format!("dc-path-test-{}", std::process::id()));
        std::fs::create_dir_all(&rel).unwrap();
        std::fs::write(rel.join(exe_name("pathtest").unwrap()), "").unwrap();
        let cfg = DelegateConfig { dirs: vec![], timeout: DEFAULT_TIMEOUT, env: vec![] };
        let relative = std::env::join_paths([PathBuf::new(), rel.clone(), PathBuf::from(".")]).unwrap();
        assert_eq!(find_in("pathtest", &cfg, Some(relative)), None, "a relative PATH entry was searched");
        let absolute = std::env::join_paths([std::env::current_dir().unwrap().join(&rel)]).unwrap();
        assert!(find_in("pathtest", &cfg, Some(absolute)).is_some());
        let _ = std::fs::remove_dir_all(&rel);
    }

    #[test]
    fn exe_name_refuses_names_that_are_not_lowercase_words() {
        assert!(exe_name("rust").unwrap().starts_with("dc-rust"));
        for bad in ["../x", "a/b", "a\\b", "..", "", "A"] {
            let cfg = DelegateConfig { dirs: vec![PathBuf::from(".")], timeout: DEFAULT_TIMEOUT, env: vec![] };
            assert_eq!(find_in(bad, &cfg, None), None, "{bad:?}");
        }
    }

    #[test]
    fn a_zero_or_unreadable_timeout_means_the_default() {
        for bad in ["0", " 0 ", "-5", "soon", ""] {
            assert_eq!(from_parts(None, None, Some(bad.into())).timeout, DEFAULT_TIMEOUT, "{bad:?}");
        }
    }

    #[test]
    fn the_request_timeout_grows_with_the_text() {
        const MIB: usize = 1 << 20;
        assert_eq!(request_timeout(DEFAULT_TIMEOUT, 100), DEFAULT_TIMEOUT);
        assert_eq!(request_timeout(DEFAULT_TIMEOUT, 5 * MIB), DEFAULT_TIMEOUT);
        assert_eq!(request_timeout(DEFAULT_TIMEOUT, 16 * MIB), Duration::from_secs(16));
        assert_eq!(request_timeout(Duration::from_millis(300), 3 * MIB), Duration::from_secs(3));
        assert_eq!(request_timeout(Duration::from_millis(300), 0), Duration::from_millis(300));
    }

    #[test]
    fn truncate_keeps_short_lines_and_cuts_on_a_char_boundary() {
        assert_eq!(truncate("abc"), "abc");
        let long = "é".repeat(300);
        assert_eq!(truncate(&long).chars().count(), 200);
    }
}
