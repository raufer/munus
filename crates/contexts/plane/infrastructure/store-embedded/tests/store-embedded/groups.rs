// SPDX-License-Identifier: Apache-2.0
//! The storage suite's groups of a step, of what takes no revision and of followers, on the store
//! in memory and on a file, each called by its name and its run asserted whole: no clause broken
//! but the one on a follower's saved cursor, which the store has not built, and none left unrun,
//! since either store serves several writers and these groups need nothing else it lacks.

use store_suite::{Run, beside, followers, ledger};

use crate::factory::{Places, drive};
use crate::files::Files;

/// The one clause of followers that the store has not built: a follower's saved cursor.
const SAVED_CURSOR: &str = "a_follower_s_cursor_is_saved_and_read_back";

/// Returns each broken clause of a run with whether what it found was a call not built.
fn broken(run: &Run) -> Vec<(&'static str, bool)> {
    run.broken()
        .iter()
        .map(|broken| (broken.clause, broken.found.contains("`not_built`")))
        .collect()
}

/// Every clause of a step holds on the store on a file.
///
/// Scenario: the storage suite's group of a step, run whole by its name on places on files whose
/// clock runs back on every read: the reads, the store's time and the commit, several writers at
/// once among them, and an acknowledged commit outliving every connection on the file (§9,
/// clauses 1, 2, 3 and 10).
///
/// Expected behavior:
/// - no clause breaks;
/// - no clause is left unrun for a capability the store lacks.
#[test]
fn every_clause_of_a_step_holds_on_the_store_on_a_file() {
    let factory = Files::named("a step");

    let run = drive(ledger::every(&factory));

    assert!(run.broken().is_empty(), "{run}");
    assert_eq!(run.lacked(), [], "{run}");
}

/// Every clause of what takes no revision holds on the store on a file.
///
/// Scenario: the storage suite's group of what takes no revision, run whole by its name on
/// places on files: a signal's last value, a refusal's count, the last time the plane could
/// admit, a commit that rests on a signal, writers at once, and the bound on the numbers (§1.3;
/// §9, clause 7).
///
/// Expected behavior:
/// - no clause breaks;
/// - no clause is left unrun for a capability the store lacks.
#[test]
fn every_clause_of_what_takes_no_revision_holds_on_the_store_on_a_file() {
    let factory = Files::named("beside");

    let run = drive(beside::every(&factory));

    assert!(run.broken().is_empty(), "{run}");
    assert_eq!(run.lacked(), [], "{run}");
}

/// Every clause of followers but the saved cursor holds, in memory and on a file.
///
/// Scenario: the storage suite's group of followers, run whole by its name on places in memory
/// and on places on files: the feed in revision order, its content byte for byte, a cursor too
/// old, a follower beside a writer, and a follower's saved cursor, which the store has not built.
///
/// Expected behavior:
/// - in each, the one clause broken is the saved cursor's, on a call answered `not_built`;
/// - in each, no clause is left unrun.
#[test]
fn every_clause_of_followers_but_the_saved_cursor_holds_in_memory_and_on_a_file() {
    let (memory, file) = (Places::named("followers"), Files::named("followers"));

    let runs = [
        drive(followers::every(&memory)),
        drive(followers::every(&file)),
    ];

    for run in &runs {
        assert_eq!(broken(run), [(SAVED_CURSOR, true)], "{run}");
        assert_eq!(run.lacked(), [], "{run}");
    }
}

/// Every clause of a step holds on the store in memory.
///
/// Scenario: the storage suite's group of a step, run whole by its name on places in memory
/// whose clock runs back on every read: the reads by id, by party and by overlap of regions, the
/// store's time and the commit, a fact's due time and its regions among what it writes (§9,
/// clauses 1, 2, 3 and 10).
///
/// Expected behavior:
/// - no clause breaks;
/// - no clause is left unrun for a capability the store lacks, those of several writers at once
///   among them.
#[test]
fn every_clause_of_a_step_holds_on_the_store_in_memory() {
    let factory = Places::named("a step");

    let run = drive(ledger::every(&factory));

    assert!(run.broken().is_empty(), "{run}");
    assert_eq!(run.lacked(), [], "{run}");
}

/// Every clause of what takes no revision holds on the store in memory.
///
/// Scenario: the storage suite's group of what takes no revision, run whole by its name on
/// places in memory: a signal's last value, a refusal's count, the last time the plane could
/// admit, a commit that rests on a signal, and the bound on the numbers a step and a signal name
/// (§1.3; §9, clause 7).
///
/// Expected behavior:
/// - no clause breaks;
/// - no clause is left unrun for a capability the store lacks, that of several writers at once
///   among them.
#[test]
fn every_clause_of_what_takes_no_revision_holds_on_the_store_in_memory() {
    let factory = Places::named("beside");

    let run = drive(beside::every(&factory));

    assert!(run.broken().is_empty(), "{run}");
    assert_eq!(run.lacked(), [], "{run}");
}
