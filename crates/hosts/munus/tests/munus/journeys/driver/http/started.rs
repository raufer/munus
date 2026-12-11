// SPDX-License-Identifier: Apache-2.0
//! A start of `munus serve` for the driver, and the directory a run keeps its store in. The
//! directory is held from the moment it is made, so that it is removed however its driver ends:
//! dropped, a start or a relay that failed, or a panic. A start waits for the ready line as long as
//! the driver waits for any answer, since a start on a directory syncs it to a disk another build
//! may keep busy.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use super::{ANSWER, START};
use crate::serve::running::Running;

/// What starts the server for a driver: given the directory to keep its store in, or none for
/// memory, the running server, the token its ready line gives and the address it listens on.
pub type Start = dyn Fn(Option<&Path>) -> Result<(Running, String, SocketAddr), String>;

/// A directory of a run's own, removed with all it holds when it is dropped.
#[derive(Debug)]
pub struct Directory(PathBuf);

impl Directory {
    /// Makes a directory of the run's own for the server to keep its store in, open to its user
    /// alone, under the test's folder: the first of `kit-http-<process>-<n>` that is not there yet,
    /// made at once so that no other run takes it.
    pub fn made() -> std::io::Result<Self> {
        use std::os::unix::fs::DirBuilderExt as _;

        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
        let mut builder = std::fs::DirBuilder::new();
        builder.mode(0o700);
        let mut number = 0_u32;
        loop {
            let data = folder.join(format!("kit-http-{}-{number}", std::process::id()));
            match builder.create(&data) {
                Ok(()) => return Ok(Self(data)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => number += 1,
                Err(error) => return Err(error),
            }
        }
    }

    /// Returns its path.
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.0);
    }
}

/// Starts `munus serve` keeping its store in `data`, or in memory where none is given, and returns
/// it, the token its ready line gives and the address it listens on, once its ready line has come,
/// within the time the driver waits for any answer.
///
/// # Errors
///
/// What went wrong, in words, where no ready line came by then, or one that names no token or
/// address.
pub fn started(data: Option<&Path>) -> Result<(Running, String, SocketAddr), String> {
    let data = match data {
        Some(data) => Some(data.to_str().ok_or("a directory whose path is not text")?),
        None => None,
    };
    let kept = data.map(|data| ["--data", data]);
    let words: Vec<&str> = START
        .iter()
        .copied()
        .chain(kept.into_iter().flatten())
        .collect();
    let running = Running::start(&words);
    let Some(ready) = running.ready_within(ANSWER) else {
        return Err(format!(
            "the server printed no ready line: {}",
            running.err()
        ));
    };
    let token = ready["token"].as_str().map(str::to_owned);
    let api = ready["api"]
        .as_str()
        .and_then(|api| api.strip_prefix("http://"));
    match (token, api.map(str::parse::<SocketAddr>)) {
        (Some(token), Some(Ok(server))) => Ok((running, token, server)),
        _ => Err(format!(
            "the server's ready line names no token or address: {ready}"
        )),
    }
}

/// Whether the process `pid` is still running, as `kill -0` reads it.
pub fn running(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// A run whose start fails, or panics, leaves no directory: the driver holds the directory from
/// the moment it makes it, and every early return, and every panic, removes it.
///
/// Scenario: a driver that keeps its server's store on disk opens its space, with a start of its
/// own that notes the directory it is given and then fails, saying so; then another whose start
/// notes it and panics, the panic caught. After each, the directory noted is read.
///
/// Expected behavior:
/// - the first open fails with the start's words, and the second panics;
/// - each start was given a directory, made under the test's folder;
/// - neither directory is left.
#[test]
fn a_run_whose_start_fails_or_panics_leaves_no_directory() {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::{Arc, Mutex, PoisonError};

    use kit::{Answer, Driver as _};

    use super::Http;

    let given = Arc::new(Mutex::new(Vec::new()));
    let (noted, noting) = (Arc::clone(&given), Arc::clone(&given));
    let note = move |data: Option<&Path>, given: &Mutex<Vec<Option<PathBuf>>>| {
        let mut given = given.lock().unwrap_or_else(PoisonError::into_inner);
        given.push(data.map(Path::to_owned));
    };

    let failed = Http::kept()
        .starting(move |data| {
            note(data, &noted);
            Err("a start refused".to_owned())
        })
        .open();
    let panicked = catch_unwind(AssertUnwindSafe(|| {
        Http::kept()
            .starting(move |data| {
                note(data, &noting);
                panic!("a start that fails mid-way");
            })
            .open()
    }));

    let given = given.lock().unwrap_or_else(PoisonError::into_inner).clone();
    assert_eq!(failed, Answer::Failed("a start refused".to_owned()));
    assert!(panicked.is_err());
    assert_eq!(given.len(), 2);
    for data in given {
        let data = data.unwrap();
        assert!(data.starts_with(env!("CARGO_TARGET_TMPDIR")), "{data:?}");
        assert!(!data.exists(), "{data:?} is left");
    }
}

/// A restart kills the server and starts another over the same directory, which keeps what the
/// first kept.
///
/// Scenario: a driver that keeps its server's store on disk opens its space, where `ana` sends
/// `bo` a task open for an hour; the test reads the server's process, restarts it, and reads the
/// process again and whether the task still waits.
///
/// Expected behavior:
/// - the restart is done;
/// - the server's process after it is another;
/// - the first process is no longer running, and the second is;
/// - the task still waits at `bo`.
#[test]
fn a_restart_kills_the_server_and_starts_another_over_its_directory() {
    use kit::{Answer, Driver as _};

    use super::Http;

    let mut driver = Http::kept();
    let (ana, _, task) = kit::journey::sent(&mut driver, "status?", 3_600).unwrap();
    let first = driver.pid().unwrap();

    let restarted = driver.restart();

    let second = driver.pid().unwrap();
    assert_eq!(restarted, Answer::Done(()));
    assert_ne!(first, second);
    assert!(!running(first), "{first} still runs");
    assert!(running(second), "{second} does not run");
    assert_eq!(driver.waits(&ana, &task), Answer::Done(true));
}
