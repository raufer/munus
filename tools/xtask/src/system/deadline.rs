// SPDX-License-Identifier: Apache-2.0
//! A program run to a deadline, and killed at it.
//!
//! On Unix the program is started in a process group of its own, so that
//! one signal to the group ends it with every program it started: a build
//! that outlived the hook that started it would keep the build folder's
//! lock against the next command. The group is killed by the program
//! `kill`, since the standard library signals one process and never a
//! group.
//!
//! Elsewhere the standard library gives no group, so the program is started
//! as any other is, and at the deadline it alone is ended, by Windows's own
//! `taskkill`: what it started may live on. The tool builds wherever it
//! built before; only the reach of the kill differs.
//!
//! The wait and the kill are written over [`Started`], which a test gives
//! without a process: the test holds that the kill comes when the wait runs
//! out, and not when the program ends in time.

use std::io::Read;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use super::{Ended, Output};

/// How long a killed group is given to end before what it printed is
/// returned without its end.
const GRACE: Duration = Duration::from_secs(5);

/// How long a program that ended is given to close what it printed on, which
/// a program it left behind may still hold open.
const DRAIN: Duration = Duration::from_secs(2);

/// Names what a wait for a program gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Waited {
    /// It ended: its exit code, `None` when a signal ended it.
    Ended(Option<i32>),
    /// The time ran out first, and it runs still.
    Running,
}

/// A program that was started, as the wait reaches it.
pub(super) trait Started {
    /// Waits at most `left` for the program's end.
    fn ended_within(&mut self, left: Duration) -> Waited;

    /// Kills the program, with every program of its group where it has one.
    fn kill(&mut self);

    /// Returns what it has printed so far: standard output, then standard
    /// error.
    fn printed(&self) -> (String, String);
}

/// Waits at most `left` for `started` to end, and kills it when it has
/// not.
pub(super) fn wait(started: &mut dyn Started, left: Duration) -> Ended {
    match started.ended_within(left) {
        Waited::Ended(code) => {
            let (stdout, stderr) = started.printed();
            return Ended::Exited(Output {
                code,
                stdout,
                stderr,
            });
        }
        Waited::Running => started.kill(),
    }
    // The end of what was killed is waited for, so that none of it still
    // holds the build folder's lock when the caller goes on.
    let _ = started.ended_within(GRACE);
    let (stdout, stderr) = started.printed();
    Ended::Cut(Output {
        code: None,
        stdout,
        stderr,
    })
}

/// The program that ends what was started: `kill` on Unix, which reaches a
/// group.
#[cfg(unix)]
const KILL: &str = "kill";

/// The program that ends what was started: elsewhere, Windows's own, which
/// is given the one program.
#[cfg(not(unix))]
const KILL: &str = "taskkill";

/// Returns the arguments of `kill` that end every program of the group
/// `id`.
#[cfg(unix)]
fn killer(id: u32) -> [String; 3] {
    ["-KILL".to_owned(), "--".to_owned(), format!("-{id}")]
}

/// Returns the arguments of `taskkill` that end the program `id`.
#[cfg(not(unix))]
fn killer(id: u32) -> [String; 3] {
    ["/F".to_owned(), "/PID".to_owned(), id.to_string()]
}

/// A program of the machine: on Unix, in a process group of its own.
pub(super) struct Process {
    /// The program's id, which on Unix is its group's too.
    id: u32,
    /// Gives the program's exit code once it has ended.
    ended: mpsc::Receiver<Option<i32>>,
    /// Gives one value for each of the two streams once it is closed.
    drained: mpsc::Receiver<()>,
    /// What it has printed on standard output.
    out: Arc<Mutex<Vec<u8>>>,
    /// What it has printed on standard error.
    err: Arc<Mutex<Vec<u8>>>,
}

impl Process {
    /// Starts `command`, on Unix in a group of its own, with no standard
    /// input, and reads what it prints as it prints it.
    ///
    /// # Errors
    ///
    /// Returns the system's reason when the program could not start.
    pub(super) fn start(mut command: Command) -> std::io::Result<Self> {
        #[cfg(unix)]
        command.process_group(0);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn()?;
        let (out, err) = (Arc::default(), Arc::default());
        let (done, drained) = mpsc::channel();
        if let Some(pipe) = child.stdout.take() {
            drain(pipe, Arc::clone(&out), done.clone());
        }
        if let Some(pipe) = child.stderr.take() {
            drain(pipe, Arc::clone(&err), done);
        }
        let id = child.id();
        let (sent, ended) = mpsc::channel();
        thread::spawn(move || {
            let code = child.wait().ok().and_then(|status| status.code());
            // The receiver is gone when the wait was given up.
            let _ = sent.send(code);
        });
        Ok(Self {
            id,
            ended,
            drained,
            out,
            err,
        })
    }
}

/// Reads `pipe` to its end on a thread of its own, into `into`, and says so
/// on `done`.
fn drain(mut pipe: impl Read + Send + 'static, into: Arc<Mutex<Vec<u8>>>, done: mpsc::Sender<()>) {
    thread::spawn(move || {
        let mut chunk = [0_u8; 8192];
        while let Ok(read) = pipe.read(&mut chunk) {
            if read == 0 {
                break;
            }
            if let (Ok(mut held), Some(bytes)) = (into.lock(), chunk.get(..read)) {
                held.extend_from_slice(bytes);
            }
        }
        let _ = done.send(());
    });
}

/// Returns the text read so far, decoded as UTF-8 with replacement.
fn text(read: &Arc<Mutex<Vec<u8>>>) -> String {
    read.lock().map_or_else(
        |_| String::new(),
        |held| String::from_utf8_lossy(&held).into_owned(),
    )
}

impl Started for Process {
    fn ended_within(&mut self, left: Duration) -> Waited {
        let Ok(code) = self.ended.recv_timeout(left) else {
            return Waited::Running;
        };
        for _ in 0..2 {
            let _ = self.drained.recv_timeout(DRAIN);
        }
        Waited::Ended(code)
    }

    fn kill(&mut self) {
        // A kill that cannot start leaves the program running; the wait
        // that follows then runs out, and the caller is told of a cut run.
        let _ = Command::new(KILL)
            .args(killer(self.id))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    fn printed(&self) -> (String, String) {
        (text(&self.out), text(&self.err))
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::killer;
    use super::{Ended, GRACE, Output, Started, Waited, wait};
    use std::time::Duration;

    /// A program made for a test: it ends in time or never by itself, and
    /// counts each kill and each wait.
    struct Made {
        ends: bool,
        killed: u32,
        waits: Vec<Duration>,
    }

    impl Started for Made {
        fn ended_within(&mut self, left: Duration) -> Waited {
            self.waits.push(left);
            match (self.ends, self.killed) {
                (true, _) => Waited::Ended(Some(0)),
                (false, 0) => Waited::Running,
                (false, _) => Waited::Ended(None),
            }
        }

        fn kill(&mut self) {
            self.killed += 1;
        }

        fn printed(&self) -> (String, String) {
            ("out\n".to_owned(), "err\n".to_owned())
        }
    }

    /// A program that ends before its deadline is not killed.
    ///
    /// Scenario: a made program that ends with code 0 inside the time it is
    /// given, 90 seconds, having printed a line on each stream.
    ///
    /// Expected behavior:
    /// - the wait returns it as exited, with code 0 and both lines;
    /// - it is killed no time, and waited for once, for the 90 seconds.
    #[test]
    fn a_program_that_ends_before_its_deadline_is_not_killed() {
        let mut made = Made {
            ends: true,
            killed: 0,
            waits: Vec::new(),
        };

        let ended = wait(&mut made, Duration::from_secs(90));

        assert_eq!(
            ended,
            Ended::Exited(Output {
                code: Some(0),
                stdout: "out\n".to_owned(),
                stderr: "err\n".to_owned(),
            })
        );
        assert_eq!(made.killed, 0);
        assert_eq!(made.waits, [Duration::from_secs(90)]);
    }

    /// A program still running at its deadline is killed with its group, and
    /// what it printed is returned as cut.
    ///
    /// Scenario: a made program that never ends by itself, given 90 seconds,
    /// having printed a line on each stream; and, on Unix, the arguments of
    /// `kill` for the group 4242.
    ///
    /// Expected behavior:
    /// - the wait returns it as cut, with no exit code and both lines;
    /// - it is killed once, and waited for twice: the 90 seconds, then the
    ///   time a killed group is given to end;
    /// - on Unix, `kill` is given `-KILL`, `--` and `-4242`, the group and
    ///   not the one program.
    #[test]
    fn a_program_still_running_at_its_deadline_is_killed_with_its_group() {
        let mut made = Made {
            ends: false,
            killed: 0,
            waits: Vec::new(),
        };

        let ended = wait(&mut made, Duration::from_secs(90));

        assert_eq!(
            ended,
            Ended::Cut(Output {
                code: None,
                stdout: "out\n".to_owned(),
                stderr: "err\n".to_owned(),
            })
        );
        assert_eq!(made.killed, 1);
        assert_eq!(made.waits, [Duration::from_secs(90), GRACE]);
        #[cfg(unix)]
        assert_eq!(killer(4242), ["-KILL", "--", "-4242"]);
    }
}
