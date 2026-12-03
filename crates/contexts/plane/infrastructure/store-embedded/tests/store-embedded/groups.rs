// SPDX-License-Identifier: Apache-2.0
//! The storage suite's groups of a step, of what a step carries, of a measure over live facts, of what takes no revision, of
//! followers, of the courier and of the operator, on the store in memory and on a file, each called by its name and its run
//! asserted whole: no clause broken and none left unrun, since either store serves several writers
//! and takes a backup, and these groups need nothing else it lacks.

use store_suite::ledger::{carried, counted};
use store_suite::{beside, courier, followers, ledger, operator};

use crate::factory::{Places, drive};
use crate::files::Files;

/// Every clause of the operator holds, in memory and on a file.
///
/// Scenario: the storage suite's group of the operator, run whole by its name on places in memory
/// and on places on files: a backup at one revision, beside a writer among them; a restore that
/// begins its era, after which a step of the old era is refused and the order and the time go on;
/// an export and an import that keep revisions, generations, heads and ids; what takes no revision
/// across both, a count of refusals never going back; a signal decided at a place a restore lost;
/// and a place lost and restored into a new one, which goes on past the highest revision issued
/// that the plane keeps in its anchor (§9, clauses 3 and 4; §1.1).
///
/// Expected behavior:
/// - in each, no clause breaks;
/// - in each, no clause is left unrun.
#[test]
fn every_clause_of_the_operator_holds_in_memory_and_on_a_file() {
    let (memory, file) = (Places::named("operator"), Files::named("operator"));

    let runs = [
        drive(operator::every(&memory)),
        drive(operator::every(&file)),
    ];

    for run in &runs {
        assert!(run.broken().is_empty(), "{run}");
        assert_eq!(run.lacked(), [], "{run}");
    }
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

/// Every clause of followers holds, in memory and on a file.
///
/// Scenario: the storage suite's group of followers, run whole by its name on places in memory
/// and on places on files: the feed in revision order, its content byte for byte, a cursor too
/// old, a follower beside a writer, and a follower's saved cursor, for each follower and space.
///
/// Expected behavior:
/// - in each, no clause breaks;
/// - in each, no clause is left unrun.
#[test]
fn every_clause_of_followers_holds_in_memory_and_on_a_file() {
    let (memory, file) = (Places::named("followers"), Files::named("followers"));

    let runs = [
        drive(followers::every(&memory)),
        drive(followers::every(&file)),
    ];

    for run in &runs {
        assert!(run.broken().is_empty(), "{run}");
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

/// Every clause of the courier holds, in memory and on a file.
///
/// Scenario: the storage suite's group of the courier, run whole by its name on places in memory
/// and on places on files: what is due by the time asked across spaces, the earliest first and at
/// most a limit; each fact's one due time, which a step makes, moves or removes and a signal moves
/// only where it stands and the fact has not moved since the signal was decided; and the read by
/// due time (§8.2).
///
/// Expected behavior:
/// - in each, no clause breaks;
/// - in each, no clause is left unrun.
#[test]
fn every_clause_of_the_courier_holds_in_memory_and_on_a_file() {
    let (memory, file) = (Places::named("courier"), Files::named("courier"));

    let runs = [drive(courier::every(&memory)), drive(courier::every(&file))];

    for run in &runs {
        assert!(run.broken().is_empty(), "{run}");
        assert_eq!(run.lacked(), [], "{run}");
    }
}

/// Every clause of what a step carries holds, in memory and on a file.
///
/// Scenario: the storage suite's group of what a step carries, run whole by its name on places in
/// memory and on places on files: what a step serves to each seat's head, in order; the work
/// under a hold, which moves the hold's due time; the facts ever keyed at a region, each once; the
/// bound on the numbers a step's work names; and all three across an export and an import, and
/// across a backup and a restore (§3.2, §3.3, §4.6).
///
/// Expected behavior:
/// - in each, no clause breaks;
/// - in each, no clause is left unrun, since either store takes a backup.
#[test]
fn every_clause_of_what_a_step_carries_holds_in_memory_and_on_a_file() {
    let (memory, file) = (Places::named("carried"), Files::named("carried"));

    let runs = [drive(carried::every(&memory)), drive(carried::every(&file))];

    for run in &runs {
        assert!(run.broken().is_empty(), "{run}");
        assert_eq!(run.lacked(), [], "{run}");
    }
}

/// Every clause of a measure over live facts holds, in memory and on a file.
///
/// Scenario: the storage suite's group of a measure over live facts, run whole by its name on places
/// in memory and on places on files: what a fact states it counts in, the ids counted once and a
/// fact left out, the window, the bound, and all of it across an export and an import and across a
/// backup and a restore (§1.4).
///
/// Expected behavior:
/// - in each, no clause breaks;
/// - in each, no clause is left unrun, since either store takes a backup.
#[test]
fn every_clause_of_a_measure_over_live_facts_holds_in_memory_and_on_a_file() {
    let (memory, file) = (Places::named("counted"), Files::named("counted"));

    let runs = [drive(counted::every(&memory)), drive(counted::every(&file))];

    for run in &runs {
        assert!(run.broken().is_empty(), "{run}");
        assert_eq!(run.lacked(), [], "{run}");
    }
}
