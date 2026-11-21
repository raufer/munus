// SPDX-License-Identifier: Apache-2.0
//! The storage suite's harness that ends a process in the middle of a commit, on the store on a
//! file, and its two cases that must fail: a child that acknowledges a step before its commit,
//! and a store whose connections keep no journal, which only this crate's tests can open.
//!
//! The child is this test binary, started again with its test's exact name and the place in its
//! environment: each kill test first asks whether it is that child, and if so commits until it
//! is ended. The child says each word of the harness as a line on its standard output, which the
//! parent reads back through the harness's own parser; the binary's own lines are no word. The
//! parent ends the child with a signal it cannot catch, and checks the place with SQLite's own
//! check of the file.
//!
//! The run on every change is 60 kills, 30 on each place, at least half of them inside a step.
//! The long run is the same test with more kills, started by hand: `MUNUS_STORE_KILLS` gives
//! their count, as the store's hub says.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::pin::pin;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use kernel::shape::ledger::Time;
use rusqlite::{Connection, OpenFlags};
use store::Error;
use store_suite::Factory;
use store_suite::kills::{self, Acknowledges, Child, Ended, Ends, Harness, Word};

use crate::scratch::Scratch;
use crate::{Clock, Embedded, File};

/// The variable that names the place a child opens; a process started with it is a child.
const PLACE: &str = "MUNUS_STORE_CHILD_PLACE";

/// The variable that says when a child acknowledges a step: `after` or `before` its commit.
const ACKNOWLEDGES: &str = "MUNUS_STORE_CHILD_ACKNOWLEDGES";

/// The variable that gives the count of kills of a long run, started by hand.
const KILLS: &str = "MUNUS_STORE_KILLS";

/// The harness run on every change: 60 kills, 30 on each place, at least half inside a step,
/// the seed fixed; both cases that must fail break within it.
const EVERY_CHANGE: Harness = Harness {
    kills: 60,
    per_place: 30,
    spins: 20_000,
    inside: 30,
    seed: 1,
};

/// A clock that stands at one time: no clause of the harness reads the store's time.
struct Still;

impl Clock for Still {
    fn now(&self) -> Time {
        Time(1)
    }
}

/// Names how a place's connections are opened: as every store's, or with no journal.
#[derive(Clone, Copy, Debug)]
enum Journal {
    /// In the write-ahead log, as [`File::at`] opens them.
    Kept,
    /// With no journal: the case that must fail.
    Off,
}

/// A place on a file of the factory's folder.
struct Place {
    /// The file's path.
    path: PathBuf,
    /// The store made on it.
    file: File<Still>,
}

/// A factory of places on files in a folder of the test's own, whose children are this binary
/// running the test named.
struct Files {
    /// The folder the places are made in.
    scratch: Scratch,
    /// How many places it made.
    made: AtomicU64,
    /// How each connection on a place is opened.
    opened: Journal,
    /// The exact name of the test a child runs.
    test: &'static str,
}

impl Files {
    /// Returns a factory of places opened as `opened`, whose children run the test named.
    fn new(test: &'static str, opened: Journal) -> Self {
        Self {
            scratch: Scratch::new(test.trim_start_matches("kills::")),
            made: AtomicU64::new(0),
            opened,
            test,
        }
    }
}

/// Returns a handle on the store at `path`, opened as `opened` says.
fn handle(path: &std::path::Path, opened: Journal) -> Result<Embedded<Still>, Error> {
    match opened {
        Journal::Kept => File::at(path, Still)?.open(),
        Journal::Off => File::unjournalled(path, Still)?.open(),
    }
}

impl Factory for Files {
    type Place = Place;
    type Opened = Embedded<Still>;

    fn place(&self) -> impl Future<Output = Result<Place, Error>> + Send {
        let made = self.made.fetch_add(1, Ordering::SeqCst);
        let path = self.scratch.path(&format!("{made}.db"));
        let place = File::new(&path, Still).map(|file| Place { path, file });
        std::future::ready(place)
    }

    fn open(&self, place: &Place) -> impl Future<Output = Result<Self::Opened, Error>> + Send {
        std::future::ready(match self.opened {
            Journal::Kept => place.file.open(),
            Journal::Off => handle(&place.path, self.opened),
        })
    }

    fn apart<T, W>(&self, work: W) -> impl Future<Output = T> + Send
    where
        T: Send + 'static,
        W: Future<Output = T> + Send + 'static,
    {
        let running = thread::spawn(move || drive(work));
        async move { running.join().unwrap() }
    }
}

/// A child started on a place, with the words it said that are not read yet.
struct Running {
    /// The process.
    process: std::process::Child,
    /// Each word as its line is read, and none once its output has ended.
    words: Receiver<Word>,
}

impl Child for Running {
    fn said(&mut self) -> impl Future<Output = Result<Option<Word>, Error>> + Send {
        std::future::ready(Ok(self.words.recv().ok()))
    }

    fn end(mut self, spins: u64) -> impl Future<Output = Result<Ended, Error>> + Send {
        let mut spun = 0_u64;
        for _ in 0..spins {
            spun = std::hint::black_box(spun.wrapping_add(1));
        }
        let ended = self.process.kill().and_then(|()| {
            let said = self.words.iter().collect();
            // A process ended by a signal has no code of its own.
            self.process.wait().map(|status| Ended {
                said,
                killed: status.code().is_none(),
            })
        });
        std::future::ready(ended.map_err(|_| Error::Unavailable))
    }
}

impl Ends for Files {
    type Child = Running;

    fn start(
        &self,
        place: &Place,
        acknowledges: Acknowledges,
    ) -> impl Future<Output = Result<Running, Error>> + Send {
        let when = match acknowledges {
            Acknowledges::AfterTheCommit => "after",
            Acknowledges::BeforeTheCommit => "before",
        };
        let started = std::env::current_exe().and_then(|binary| {
            Command::new(binary)
                .args(["--exact", self.test, "--nocapture"])
                .env(PLACE, &place.path)
                .env(ACKNOWLEDGES, when)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
        });
        let running = started.map(|mut process| {
            let (heard, words) = channel();
            let out = process.stdout.take();
            thread::spawn(move || {
                let lines = out.into_iter().flat_map(|out| BufReader::new(out).lines());
                for word in lines
                    .map_while(Result::ok)
                    .filter_map(|line| Word::parse(&line))
                {
                    if heard.send(word).is_err() {
                        break;
                    }
                }
            });
            Running { process, words }
        });
        std::future::ready(running.map_err(|_| Error::Unavailable))
    }

    fn sound(&self, place: &Place) -> impl Future<Output = Result<(), Error>> + Send {
        let checked = Connection::open_with_flags(
            &place.path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .and_then(|connection| {
            connection.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
        });
        std::future::ready(match checked {
            Ok(said) if said == "ok" => Ok(()),
            Ok(_) | Err(_) => Err(Error::Unreadable),
        })
    }
}

/// Writes one word of the child to its standard output, as the one line the parent reads.
#[expect(
    clippy::disallowed_methods,
    reason = "OUT-001: the harness's child speaks to its parent through its standard output alone, one word a line, which the parent reads back as words"
)]
fn say(word: &Word) {
    let mut out = std::io::stdout().lock();
    // A word the parent cannot read is lost with the child, which is being ended.
    let _ = writeln!(out, "{}", word.line()).and_then(|()| out.flush());
}

/// Runs as the harness's child when this process was started as one, opening its place as
/// `opened` says and committing until it is ended; returns whether it was a child.
fn child(opened: Journal) -> bool {
    let Some(path) = std::env::var_os(PLACE) else {
        return false;
    };
    let acknowledges = match std::env::var(ACKNOWLEDGES).as_deref() {
        Ok("before") => Acknowledges::BeforeTheCommit,
        _ => Acknowledges::AfterTheCommit,
    };
    match handle(PathBuf::from(path).as_path(), opened) {
        Ok(store) => {
            // Whatever stopped the child, it has said why.
            let _ = drive(kills::child(&store, acknowledges, |word| say(&word)));
        }
        Err(error) => say(&Word::Stopped(format!(
            "`open` answered `{}`",
            error.code()
        ))),
    }
    true
}

/// Drives a future on the current thread to its end, parking the thread until it is woken.
fn drive<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut context = Context::from_waker(&waker);
    loop {
        if let Poll::Ready(given) = future.as_mut().poll(&mut context) {
            return given;
        }
        thread::park();
    }
}

/// A waker that unparks the thread that drives a future.
struct Unpark(Thread);

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// The kill harness holds on the store on a file.
///
/// Scenario: a child process commits workload steps on a store on a file, and is ended with a
/// signal it cannot catch, again and again, on a new place every 30 kills; after each kill
/// SQLite's check of the file runs and the store is read on a new handle (§9, clause 2). On every
/// change it is 60 kills with the seed 1, at least 30 of them inside a step; a long run started by
/// hand gives the count in `MUNUS_STORE_KILLS`, half of them due inside a step.
///
/// Expected behavior:
/// - the harness's one clause holds: every acknowledged step is there, nothing half-written is,
///   and enough kills fell inside a step;
/// - no clause is left unrun: a store on a file keeps what it commits.
#[test]
fn the_kill_harness_holds_on_a_file() {
    if child(Journal::Kept) {
        return;
    }
    let factory = Files::new("kills::the_kill_harness_holds_on_a_file", Journal::Kept);
    let kills = std::env::var(KILLS)
        .ok()
        .and_then(|count| count.parse().ok())
        .unwrap_or(EVERY_CHANGE.kills);
    let harness = Harness {
        kills,
        inside: kills * EVERY_CHANGE.inside / EVERY_CHANGE.kills,
        ..EVERY_CHANGE
    };

    let run = drive(kills::every(
        &factory,
        &harness,
        Acknowledges::AfterTheCommit,
    ));

    assert!(run.broken().is_empty(), "{run}");
    assert_eq!(run.lacked(), [], "{run}");
}

/// Returns what broke the harness's one clause in a run, or none where nothing broke.
fn broke(run: &store_suite::Run) -> Option<String> {
    run.broken().first().map(|broken| broken.found.clone())
}

/// A child that ends by itself is judged so, and not as ended by the signal.
///
/// Scenario: the run on every change on a store on a file whose children are this binary asked
/// for a test of no name it holds, so each runs no test and ends by itself at once.
///
/// Expected behavior:
/// - the harness's clause breaks at its first kill;
/// - what it found is that the child ended by itself before it was ended.
#[test]
fn a_child_that_ends_by_itself_is_judged_so() {
    let factory = Files::new("kills::no test of this name", Journal::Kept);

    let run = drive(kills::every(
        &factory,
        &EVERY_CHANGE,
        Acknowledges::AfterTheCommit,
    ));

    let found = broke(&run).unwrap_or_default();
    assert!(found.starts_with("kill 0 of 60"), "{run}");
    assert!(
        found.ends_with("the child ended by itself before it was ended"),
        "{run}"
    );
}

/// A child that acknowledges a step before its commit breaks the kill harness within its count.
///
/// Scenario: the run on every change, 60 kills, on a store on a file whose child says each step
/// acknowledged before it commits it: one of the suite's two cases that must fail.
///
/// Expected behavior:
/// - the harness's clause breaks, within the 60 kills;
/// - what it found is a step acknowledged that the store does not hold.
#[test]
fn a_child_that_acknowledges_before_its_commit_breaks_the_kill_harness() {
    if child(Journal::Kept) {
        return;
    }
    let factory = Files::new(
        "kills::a_child_that_acknowledges_before_its_commit_breaks_the_kill_harness",
        Journal::Kept,
    );

    let run = drive(kills::every(
        &factory,
        &EVERY_CHANGE,
        Acknowledges::BeforeTheCommit,
    ));

    let found = broke(&run).unwrap_or_default();
    assert!(found.starts_with("kill "), "{run}");
    assert!(found.ends_with(" was acknowledged"), "{run}");
}

/// A store whose connections keep no journal breaks the kill harness within its count.
///
/// Scenario: the run on every change, 60 kills, on a store on a file whose child and checks open
/// each connection with its journal off and a page cache of one page that spills at once, by an
/// opener only this crate's tests have, so that a step's pages reach the file all through it:
/// the other of the suite's two cases that must fail. A connection of that opener is read first.
///
/// Expected behavior:
/// - the opener's connection keeps no journal, a cache of one page, and spills its cache;
/// - the harness's clause breaks, within the 60 kills;
/// - what it found is in what the place holds after a kill, not in starting, saying, ending or
///   opening the child's store.
#[test]
fn a_store_that_keeps_no_journal_breaks_the_kill_harness() {
    if child(Journal::Off) {
        return;
    }
    let factory = Files::new(
        "kills::a_store_that_keeps_no_journal_breaks_the_kill_harness",
        Journal::Off,
    );
    let place = drive(factory.place()).unwrap();
    let opened = crate::file::unjournalled(&place.path).unwrap();
    let setting = |name: &str| -> String {
        opened
            .query_row(
                &format!("SELECT CAST({name} AS TEXT) FROM pragma_{name}"),
                [],
                |row| row.get(0),
            )
            .unwrap()
    };
    let settings = ["journal_mode", "cache_size", "cache_spill"].map(setting);
    drop((opened, place));

    let run = drive(kills::every(
        &factory,
        &EVERY_CHANGE,
        Acknowledges::AfterTheCommit,
    ));

    assert_eq!(settings, ["off", "1", "1"]);
    let found = broke(&run).unwrap_or_default();
    assert!(found.starts_with("kill "), "{run}");
    let elsewhere = [
        "`start`",
        "`said`",
        "`end`",
        "`open`",
        "stopped",
        "by itself",
    ];
    assert!(elsewhere.iter().all(|word| !found.contains(word)), "{run}");
}

mod measure;
