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
//! Each case's child holds itself inside its fault until it is ended, and the parent ends it
//! there: the child that acknowledges first once it has acknowledged the step it never commits,
//! the child with no journal once it says it holds inside its fourth step (`src/kills/held.rs`),
//! each saying so in the harness's one word for it. So
//! each breaks at its first kill on any machine, and proves that what the harness reads after a
//! kill finds its fault where a kill falls inside it; neither says where in a step the drawn kills
//! of the run that must hold land.
//!
//! The run on every change is 60 kills, 30 on each place, at least half of them inside a step.
//! The long run is the same test with more kills, started by hand: `MUNUS_STORE_KILLS` gives
//! their count, as the store's hub says.

mod held;
mod running;

use std::io::Write;
use std::path::PathBuf;
use std::pin::pin;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use kernel::shape::ledger::{Id, Measure, Name, Space, Time, Window};
use rusqlite::{Connection, OpenFlags};
use store::{By, Error, Ledger};
use store_suite::Factory;
use store_suite::kills::{self, Acknowledges, Ends, Harness, Word};

use self::held::Holding;
use self::running::{Fell, Holds, Running};
use crate::scratch::Scratch;
use crate::{Clock, Embedded, File};

/// The variable that names the place a child opens; a process started with it is a child.
const PLACE: &str = "MUNUS_STORE_CHILD_PLACE";

/// The variable that says when a child acknowledges a step: `after` or `before` its commit.
const ACKNOWLEDGES: &str = "MUNUS_STORE_CHILD_ACKNOWLEDGES";

/// The variable that gives the count of kills of a long run, started by hand.
const KILLS: &str = "MUNUS_STORE_KILLS";

/// The harness run on every change: 60 kills, 30 on each place, at least half inside a step,
/// the seed fixed.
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
    /// MEASURING: where each kill fell.
    fell: Fell,
}

impl Files {
    /// Returns a factory of places opened as `opened`, whose children run the test named.
    fn new(test: &'static str, opened: Journal) -> Self {
        Self {
            scratch: Scratch::new(test.trim_start_matches("kills::")),
            made: AtomicU64::new(0),
            opened,
            test,
            fell: Fell::default(),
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
        let holds = match self.opened {
            Journal::Kept => Holds::Never,
            Journal::Off => Holds::InsideAStep,
        };
        let fell = Arc::clone(&self.fell);
        let running = started.map(|process| Running::new(process, holds, fell));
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
fn say(word: &Word) {
    line(&word.line());
}

/// MEASURING: writes one line of the child to its standard output.
#[expect(
    clippy::disallowed_methods,
    reason = "OUT-001: the harness's child speaks to its parent through its standard output alone"
)]
fn line(said: &str) {
    let mut out = std::io::stdout().lock();
    // A line the parent cannot read is lost with the child, which is being ended.
    let _ = writeln!(out, "{said}").and_then(|()| out.flush());
}

/// Runs as the harness's child when this process was started as one, opening its place as
/// `opened` says and committing until it is ended, held inside its fourth step where it keeps no
/// journal; returns whether it was a child.
fn child(opened: Journal) -> bool {
    let holds = match opened {
        Journal::Kept => Holds::Never,
        Journal::Off => Holds::InsideAStep,
    };
    child_held(opened, holds)
}

/// Runs as the harness's child as [`child`] does, held inside its fourth step where `holds`
/// says, whatever its journal; returns whether it was a child.
fn child_held(opened: Journal, holds: Holds) -> bool {
    let Some(path) = std::env::var_os(PLACE) else {
        return false;
    };
    let acknowledges = match std::env::var(ACKNOWLEDGES).as_deref() {
        Ok("before") => Acknowledges::BeforeTheCommit,
        _ => Acknowledges::AfterTheCommit,
    };
    match handle(PathBuf::from(path).as_path(), opened) {
        // Whatever stopped the child, it has said why.
        Ok(store) if holds == Holds::InsideAStep => {
            let holding = Holding::new(&store);
            let says = |word| {
                holding.heard(&word);
                say(&word);
            };
            let _ = drive(kills::child(&holding, acknowledges, says));
        }
        Ok(store) if matches!(opened, Journal::Kept) => {
            let _ = drive(kills::child(
                &Holding::marking(&store),
                acknowledges,
                |word| {
                    say(&word);
                },
            ));
        }
        Ok(store) => {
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
    let fell = factory
        .fell
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let count = |what: &str| fell.iter().filter(|each| **each == what).count();
    let each: String = fell
        .iter()
        .map(|each| each.chars().next().unwrap_or('?'))
        .collect();
    let measured = format!(
        "MEASURE fell kills={} nothing={} opened={} begun={} written={} acknowledged={} each={each}",
        fell.len(),
        count("nothing"),
        count("opened"),
        count("begun"),
        count("written"),
        count("acknowledged"),
    );
    assert_eq!(measured, "", "{measured}");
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

/// A child that acknowledges a step before its commit breaks the kill harness at its first kill.
///
/// Scenario: the run on every change, 60 kills with the seed 1, on a store on a file whose child
/// acknowledges its first three steps after their commits, then acknowledges the fourth, never
/// commits it, says that it holds there and waits; the harness ends it once it has said so: one of the suite's two cases
/// that must fail. It proves that what the harness reads after a kill finds a step acknowledged
/// and not kept, where a kill falls inside that fault; it says nothing of where in a step the
/// drawn kills of the run that must hold land.
///
/// Expected behavior:
/// - the harness's clause breaks at its first kill, aimed at the fourth step;
/// - the child's last words are `acknowledged 4` and `held 4`, and it said nothing after them;
/// - what it found is that the store holds step 3, where step 4 was acknowledged.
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

    assert_eq!(
        broke(&run).unwrap_or_default(),
        "kill 0 of 60, seed 1, aimed at step 4 with 15804 spins, after the child said \
         [`acknowledged 3`, `begun 4`, `acknowledged 4`, `held 4`]: the store holds step 3, where \
         step 4 was acknowledged",
        "{run}"
    );
}

/// A store whose connections keep no journal breaks the kill harness at its first kill.
///
/// Scenario: the run on every change, 60 kills, on a store on a file whose child and checks open
/// each connection with its journal off and a page cache of one page that spills at once, by an
/// opener only this crate's tests have: the other of the suite's two cases that must fail. The
/// child commits its first three steps through the one write, and inside its fourth, once the
/// step's rows are written and before the space's head moves, says that it holds and waits; the harness
/// ends it once it has said so. It runs with the seed 1, whose first kill waits for step 40, and
/// with the seed 6, whose first kill spins from the child's start, so that the parent's wait for
/// it to say so is what ends the child there. It proves that what the harness reads after a kill finds
/// a step half-written, where a kill falls inside it; it says nothing of where in a step the
/// drawn kills of the run that must hold land. A connection of that opener is read first.
///
/// Expected behavior:
/// - the opener's connection keeps no journal, a cache of one page, and spills its cache;
/// - under each seed the harness's clause breaks at its first kill, the child's last words
///   `begun 4` and `held 4`;
/// - what each found is the place's own: SQLite's check of the file, or a read by party that is no
///   whole step, as the page SQLite still keeps decides.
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

    let found: Vec<String> = [1, 6]
        .map(|seed| {
            let harness = Harness {
                seed,
                ..EVERY_CHANGE
            };
            broke(&drive(kills::every(
                &factory,
                &harness,
                Acknowledges::AfterTheCommit,
            )))
            .unwrap_or_default()
        })
        .into();

    assert_eq!(settings, ["off", "1", "1"]);
    let said = "after the child said [`begun 3`, `acknowledged 3`, `begun 4`, `held 4`";
    let kills = [
        format!("kill 0 of 60, seed 1, aimed at step 40 with 15804 spins, {said}"),
        format!("kill 0 of 60, seed 6, aimed at step 0 with 12143 spins, {said}"),
    ];
    for (found, kill) in found.iter().zip(kills) {
        let (at, why) = found.split_once("]: ").unwrap_or_default();
        assert_eq!(at, kill, "{found}");
        let unsound = why == "`sound` answered `unreadable`";
        let not_whole = why.starts_with("a read of the workload's facts by party saw ")
            && why.ends_with(", which is no whole step");
        assert!(unsound || not_whole, "{found}");
    }
}

/// A child of the store with no journal that ends, or begins a step past the one it holds
/// inside, before it says that it holds is judged so.
///
/// Scenario: the run on every change on a store on a file whose connections keep no journal, its
/// children ended only once they say that they hold: in one, the children are this binary asked for a
/// test of no name it holds, so each runs no test and its output ends at once; in the other they
/// are this test's own, which commit through the store itself and so never hold. What varies is
/// the child.
///
/// Expected behavior:
/// - each breaks at its first kill, saying that the child stopped before it was ended;
/// - the first, that its output ended before it said that it holds;
/// - the second, that it began step 40 without saying that it holds inside step 4.
#[test]
fn a_child_with_no_journal_that_never_holds_is_judged_so() {
    if child_held(Journal::Off, Holds::Never) {
        return;
    }
    let found: Vec<String> = [
        "kills::no test of this name",
        "kills::a_child_with_no_journal_that_never_holds_is_judged_so",
    ]
    .into_iter()
    .map(|test| {
        let factory = Files::new(test, Journal::Off);
        let run = drive(kills::every(
            &factory,
            &EVERY_CHANGE,
            Acknowledges::AfterTheCommit,
        ));
        broke(&run).unwrap_or_default()
    })
    .collect();

    let ends = [
        "the child stopped before it was ended: the child's output ended before it said that it \
         holds",
        "the child stopped before it was ended: the child began step 40 without saying that it \
         holds inside step 4",
    ];
    for (found, end) in found.iter().zip(ends) {
        assert!(found.starts_with("kill 0 of 60"), "{found}");
        assert!(found.ends_with(end), "{found}");
    }
}

/// The handle the child with no journal commits through passes every other call of the port to
/// the store.
///
/// Scenario: an empty store in memory, and the handle the child with no journal commits through,
/// made on a handle of it; each is asked a read by the id of a fact, the sum of a measure over a
/// rolling window, and the store's time.
///
/// Expected behavior:
/// - the store answers each, none as not built;
/// - the handle answers each as the store does.
#[test]
fn the_child_with_no_journal_passes_every_other_call_of_the_port_to_the_store() {
    let place = crate::Memory::new("the child's handle", Still).unwrap();
    let store = place.open().unwrap();
    let holding = Holding::new(&store);
    let space = Space(Name("a".to_owned()));
    let measure = Measure {
        name: Name("sends".to_owned()),
    };

    let by_store = (
        drive(store.read(&space, By::Fact(Id("f".to_owned())))),
        drive(store.sum(&space, &measure, &[], Window::Rolling(Time(10)), Time(1))),
        drive(store.time()),
    );
    let by_holding = (
        drive(holding.read(&space, By::Fact(Id("f".to_owned())))),
        drive(holding.sum(&space, &measure, &[], Window::Rolling(Time(10)), Time(1))),
        drive(holding.time()),
    );

    assert!(
        by_store.0.is_ok() && by_store.1.is_ok() && by_store.2.is_ok(),
        "{by_store:?}"
    );
    assert_eq!(by_holding, by_store);
}

mod measure;
