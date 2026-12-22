//! The delegate client against `dc-fake-delegate`, copied into a temporary directory as `dc-fake`.

use dc::delegate::{DelegateConfig, DelegateError, Delegates, find};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const EXE: &str = std::env::consts::EXE_SUFFIX;
/// Generous, so the ok path never flakes on a slow or busy machine.
const OK_TIMEOUT: Duration = Duration::from_secs(30);

/// The built fake delegate, next to the `dc` binary cargo built for this test.
fn fake_bin() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_BIN_EXE_dc")).parent().unwrap().to_path_buf();
    let path = dir.join(format!("dc-fake-delegate{EXE}"));
    assert!(path.exists(), "{} is missing: run `cargo build --workspace` first", path.display());
    path
}

/// A temporary directory removed on drop.
struct Tmp(PathBuf);

impl Tmp {
    fn new(test: &str) -> Tmp {
        let dir = std::env::temp_dir().join(format!("dc-client-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Tmp(dir)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Copies the fake delegate into `dir` as `dc-fake[.exe]`.
fn install(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::copy(fake_bin(), dir.join(format!("dc-fake{EXE}"))).unwrap();
}

fn config(dir: &Path, mode: &str, timeout: Duration, count_file: Option<&Path>) -> DelegateConfig {
    let mut env = vec![("FAKE_MODE".to_string(), mode.to_string())];
    if let Some(f) = count_file {
        env.push(("FAKE_COUNT_FILE".to_string(), f.to_string_lossy().into_owned()));
    }
    DelegateConfig { dirs: vec![dir.to_path_buf()], timeout, env }
}

/// The process ids the fake wrote to its count file, one per start.
fn starts(file: &Path) -> Vec<u32> {
    std::fs::read_to_string(file).unwrap_or_default().lines().map(|l| l.trim().parse().unwrap()).collect()
}

fn alive(pid: u32) -> bool {
    if cfg!(windows) {
        let out = Command::new("tasklist").args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
    } else {
        Command::new("kill").args(["-0", &pid.to_string()]).status().unwrap().success()
    }
}

fn failed_why(r: Result<dc_protocol::Scan, DelegateError>) -> String {
    match r {
        Err(DelegateError::Failed { language, why, replaceable }) => {
            assert_eq!(language, "fake");
            // These delegates come from an explicit directory, so no other copy would be preferred.
            assert!(!replaceable, "{why}");
            why
        }
        other => panic!("expected Failed, got {other:?}"),
    }
}

/// Starts and stops one ok session, so the first launch of a freshly copied binary (antivirus scans) does not count
/// against a short timeout later in the test.
fn warm_up(dir: &Path) {
    let mut pool = Delegates::new(config(dir, "ok", OK_TIMEOUT, None));
    pool.scan("fake", "a.txt", "x\n").unwrap();
}

#[test]
fn ok_round_trip() {
    let tmp = Tmp::new("ok");
    install(&tmp.0);
    let mut pool = Delegates::new(config(&tmp.0, "ok", OK_TIMEOUT, None));
    let scan = pool.scan("fake", "a.txt", "one\ntwo\nthree\n").unwrap();
    assert_eq!(scan.comments.len(), 1);
    assert_eq!((scan.comments[0].text.as_str(), scan.comments[0].start_line), ("ok", 1));
    assert_eq!(scan.first_code_col, vec![None, None, None]);
    let again = pool.scan("fake", "b.txt", "x\n").unwrap();
    assert_eq!(again.first_code_col.len(), 1);
}

#[test]
fn missing_delegate_is_missing() {
    let tmp = Tmp::new("missing");
    // An empty directory, and a name no PATH entry carries.
    let cfg = DelegateConfig { dirs: vec![tmp.0.clone()], timeout: OK_TIMEOUT, env: vec![] };
    let name = "no_such_language_for_dc_tests";
    assert_eq!(find(name, &cfg), None);
    let mut pool = Delegates::new(cfg);
    match pool.scan(name, "a.x", "x\n") {
        Err(DelegateError::Missing { language }) => assert_eq!(language, name),
        other => panic!("expected Missing, got {other:?}"),
    }
}

#[test]
fn a_hostile_name_is_never_looked_up_or_started() {
    let tmp = Tmp::new("hostile");
    // A `dc-x` that a traversal through the name could reach: `dc-x/../../dc-fake` from `sub/` reaches `dc-fake`.
    install(&tmp.0);
    let sub = tmp.0.join("sub");
    std::fs::create_dir_all(sub.join("dc-x")).unwrap();
    let count = tmp.0.join("count.txt");
    let cfg = config(&sub, "ok", OK_TIMEOUT, Some(&count));
    for name in ["x/../../dc-fake", "x\\..\\..\\dc-fake", "..", "", "Fake", "a b", "x/y"] {
        assert_eq!(find(name, &cfg), None, "{name:?}");
        match Delegates::new(cfg.clone()).scan(name, "a.rs", "x\n") {
            Err(DelegateError::Failed { why, .. }) => assert!(why.contains("not a valid language name"), "{name:?}: {why}"),
            other => panic!("{name:?}: expected Failed, got {other:?}"),
        }
    }
    assert!(starts(&count).is_empty(), "a delegate was started for a hostile name");
}

#[test]
fn bad_protocol_is_failed_and_names_both_numbers() {
    let tmp = Tmp::new("bad-protocol");
    install(&tmp.0);
    let mut pool = Delegates::new(config(&tmp.0, "bad-protocol", OK_TIMEOUT, None));
    let why = failed_why(pool.scan("fake", "a.txt", "x\n"));
    let expected = format!("the delegate speaks protocol 99, dc speaks protocol {}", dc_protocol::PROTOCOL);
    assert!(why.contains(&expected), "{why}");
}

#[test]
fn garbage_is_failed() {
    let tmp = Tmp::new("garbage");
    install(&tmp.0);
    let mut pool = Delegates::new(config(&tmp.0, "garbage", OK_TIMEOUT, None));
    let why = failed_why(pool.scan("fake", "a.txt", "x\n"));
    assert!(why.contains("this is not json"), "{why}");
}

#[test]
fn hang_times_out() {
    let tmp = Tmp::new("hang");
    install(&tmp.0);
    warm_up(&tmp.0);
    let count = tmp.0.join("count.txt");
    let mut pool = Delegates::new(config(&tmp.0, "hang", Duration::from_millis(300), Some(&count)));
    let start = Instant::now();
    let why = failed_why(pool.scan("fake", "a.txt", "x\n"));
    // The time includes starting the process, which can take seconds while the other tests start theirs; the bound only
    // has to show that the hang did not run on.
    assert!(start.elapsed() < Duration::from_secs(8), "took {:?}", start.elapsed());
    assert!(why.contains("300 ms"), "{why}");
    let pids = starts(&count);
    assert_eq!(pids.len(), 1);
    assert!(!alive(pids[0]), "the hung delegate {} is still running", pids[0]);
}

#[test]
fn exit_early_is_failed() {
    let tmp = Tmp::new("exit-early");
    install(&tmp.0);
    let mut pool = Delegates::new(config(&tmp.0, "exit-early", OK_TIMEOUT, None));
    let why = failed_why(pool.scan("fake", "a.txt", "x\n"));
    assert!(why.contains("exited"), "{why}");
}

#[test]
fn error_reply_is_failed_with_the_message() {
    let tmp = Tmp::new("error-reply");
    install(&tmp.0);
    let count = tmp.0.join("count.txt");
    let mut pool = Delegates::new(config(&tmp.0, "error-reply", OK_TIMEOUT, Some(&count)));
    let why = failed_why(pool.scan("fake", "a.txt", "x\n"));
    assert!(why.contains("boom"), "{why}");
    let pids = starts(&count);
    assert!(!alive(pids[0]), "the delegate {} that answered an error is still running", pids[0]);
}

#[test]
fn one_process_for_many_files() {
    let tmp = Tmp::new("count");
    install(&tmp.0);
    let count = tmp.0.join("count.txt");
    let mut pool = Delegates::new(config(&tmp.0, "count", OK_TIMEOUT, Some(&count)));
    for i in 0..200 {
        let text = "x\n".repeat(i % 7 + 1);
        let scan = pool.scan("fake", &format!("f{i}.txt"), &text).unwrap();
        assert_eq!(scan.first_code_col.len(), i % 7 + 1, "reply {i} belongs to another request");
    }
    let pids = starts(&count);
    assert_eq!(pids.len(), 1, "started {} processes", pids.len());
    assert!(alive(pids[0]));
    drop(pool);
    assert!(!alive(pids[0]), "dropping the pool left {} running", pids[0]);
}

#[test]
fn large_input_does_not_deadlock() {
    let tmp = Tmp::new("large");
    install(&tmp.0);
    // 3 MB of short lines: the reply carries one `null` per line, so it is larger than the request.
    let text = "x\n".repeat(1_500_000);
    let cfg = config(&tmp.0, "ok", OK_TIMEOUT, None);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut pool = Delegates::new(cfg);
        tx.send(pool.scan("fake", "big.txt", &text).map(|s| s.first_code_col.len())).unwrap();
    });
    let got = rx.recv_timeout(Duration::from_secs(60)).expect("a 3 MB request deadlocked");
    assert_eq!(got.unwrap(), 1_500_000);
}

#[test]
fn failed_language_stays_failed_without_respawn() {
    let tmp = Tmp::new("stays-failed");
    install(&tmp.0);
    let count = tmp.0.join("count.txt");
    let mut pool = Delegates::new(config(&tmp.0, "exit-early", OK_TIMEOUT, Some(&count)));
    let first = failed_why(pool.scan("fake", "a.txt", "x\n"));
    for name in ["b.txt", "c.txt"] {
        assert_eq!(failed_why(pool.scan("fake", name, "x\n")), first);
    }
    assert_eq!(starts(&count).len(), 1, "a failed delegate was started again");
}

#[test]
fn directory_with_spaces_and_non_ascii() {
    let tmp = Tmp::new("odd-dir");
    let dir = tmp.0.join("dé lé gates");
    install(&dir);
    let cfg = config(&dir, "ok", OK_TIMEOUT, None);
    assert_eq!(find("fake", &cfg), Some(dir.join(format!("dc-fake{EXE}"))));
    let mut pool = Delegates::new(cfg);
    assert_eq!(pool.scan("fake", "a.txt", "x\n").unwrap().comments[0].text, "ok");
}

#[test]
fn dirs_are_searched_in_order() {
    let tmp = Tmp::new("order");
    let (a, b) = (tmp.0.join("a"), tmp.0.join("b"));
    install(&a);
    install(&b);
    let cfg = DelegateConfig { dirs: vec![tmp.0.join("none"), b.clone(), a], timeout: OK_TIMEOUT, env: vec![] };
    assert_eq!(find("fake", &cfg), Some(b.join(format!("dc-fake{EXE}"))));
}

#[cfg(windows)]
#[test]
fn exe_suffix_is_found() {
    let tmp = Tmp::new("exe");
    let (with, without) = (tmp.0.join("with"), tmp.0.join("without"));
    install(&with);
    std::fs::create_dir_all(&without).unwrap();
    std::fs::copy(fake_bin(), without.join("dc-fake")).unwrap();
    let only_bare = DelegateConfig { dirs: vec![without.clone()], timeout: OK_TIMEOUT, env: vec![] };
    assert_eq!(find("fake", &only_bare), None, "a file without .exe is not a Windows delegate");
    let cfg = config(&with, "ok", OK_TIMEOUT, None);
    assert_eq!(find("fake", &cfg), Some(with.join("dc-fake.exe")));
    assert_eq!(Delegates::new(cfg).scan("fake", "a.txt", "x\n").unwrap().comments[0].text, "ok");
}

#[test]
fn a_timeout_restarts_the_delegate_for_the_next_file() {
    let tmp = Tmp::new("hang-once");
    install(&tmp.0);
    warm_up(&tmp.0);
    let count = tmp.0.join("count.txt");
    let mut cfg = config(&tmp.0, "hang-once", Duration::from_millis(500), Some(&count));
    cfg.env.push(("FAKE_MARKER".into(), tmp.0.join("marker").to_string_lossy().into_owned()));
    let mut pool = Delegates::new(cfg);
    let why = failed_why(pool.scan("fake", "slow.txt", "x\n"));
    assert!(why.contains("500 ms"), "{why}");
    // The next file of the same language gets a fresh process, which answers.
    let next = pool.scan("fake", "next.txt", "x\ny\n").expect("the language stayed failed after one timeout");
    assert_eq!(next.first_code_col.len(), 2);
    let pids = starts(&count);
    assert_eq!(pids.len(), 2, "{pids:?}");
    assert!(!alive(pids[0]), "the hung delegate {} is still running", pids[0]);
    // And it keeps serving.
    assert!(pool.scan("fake", "third.txt", "x\n").is_ok());
    assert_eq!(starts(&count).len(), 2);
}

#[test]
fn a_delegate_that_always_hangs_is_given_up_after_a_few_restarts() {
    let tmp = Tmp::new("always-hangs");
    install(&tmp.0);
    warm_up(&tmp.0);
    let count = tmp.0.join("count.txt");
    let mut pool = Delegates::new(config(&tmp.0, "hang", Duration::from_millis(200), Some(&count)));
    let whys: Vec<String> = (0..6).map(|i| failed_why(pool.scan("fake", &format!("f{i}.txt"), "x\n"))).collect();
    let pids = starts(&count);
    assert_eq!(pids.len(), 3, "{whys:?}");
    assert!(pids.iter().all(|&p| !alive(p)), "{pids:?}");
    assert!(whys[5].contains("not started again"), "{whys:?}");
}

#[test]
fn start_bad_hello_protocol_and_garbage_failures_stay_failed() {
    for mode in ["bad-hello", "bad-protocol", "garbage", "exit-early"] {
        let tmp = Tmp::new(&format!("sticky-{mode}"));
        install(&tmp.0);
        let count = tmp.0.join("count.txt");
        let mut pool = Delegates::new(config(&tmp.0, mode, OK_TIMEOUT, Some(&count)));
        let first = failed_why(pool.scan("fake", "a.txt", "x\n"));
        for name in ["b.txt", "c.txt"] {
            assert_eq!(failed_why(pool.scan("fake", name, "x\n")), first, "{mode}");
        }
        assert_eq!(starts(&count).len(), 1, "{mode}: a failed delegate was started again");
    }
    // A file that is not a program cannot be started; that is not retried either.
    let tmp = Tmp::new("sticky-not-a-program");
    std::fs::write(tmp.0.join(format!("dc-fake{EXE}")), "not a program").unwrap();
    let mut pool = Delegates::new(config(&tmp.0, "ok", OK_TIMEOUT, None));
    let first = failed_why(pool.scan("fake", "a.txt", "x\n"));
    assert!(first.contains("could not start"), "{first}");
    assert_eq!(failed_why(pool.scan("fake", "b.txt", "x\n")), first);
}
