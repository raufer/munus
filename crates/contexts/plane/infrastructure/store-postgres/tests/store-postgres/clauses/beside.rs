// SPDX-License-Identifier: Apache-2.0
//! Each clause of the storage suite's group of what takes no revision on a real Postgres, a test
//! of its own named as its clause and run alone by its member, so that each is timed alone. That
//! every member has its test here is held by `clauses.rs`, which reads this file's text.

use store_suite::beside::{self, Clause};
use store_suite::{Broken, Ran};

use crate::factory::{Schemas, runtime};

/// The text of this file, which `clauses.rs` reads to hold that every member has its test here.
pub const TEXT: &str = include_str!("beside.rs");

/// Returns the word that opens the names of a clause's places: the group's, then the clause's
/// place in it.
pub fn word(clause: Clause) -> String {
    let place = Clause::ALL.iter().position(|member| *member == clause);
    format!("beside{}", place.unwrap())
}

/// Returns how a clause of what takes no revision went on places that are each a schema of a
/// real Postgres.
fn ran(clause: Clause) -> Result<Ran, Broken> {
    runtime().block_on(beside::run(clause, &Schemas::named(word(clause))))
}

/// A signal's last value is kept in place of the one before, whatever its time, for each signal,
/// each thing it names and each space (§1.3).
///
/// Scenario: the storage suite's clause `a_signal_keeps_its_last_value`, of its group of what takes
/// no revision, run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_signal_keeps_its_last_value() {
    assert_eq!(ran(Clause::ASignalKeepsItsLastValue), Ok(Ran::Held));
}

/// A signal takes no revision (§1.3; §9, clause 7).
///
/// Scenario: the storage suite's clause `a_signal_takes_no_revision`, of its group of what takes no
/// revision, run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_signal_takes_no_revision() {
    assert_eq!(ran(Clause::ASignalTakesNoRevision), Ok(Ran::Held));
}

/// A refusal is counted by its code, its rule and its author, the principal and the seat it named,
/// and takes no revision (§9, clause 7).
///
/// Scenario: the storage suite's clause `a_refusal_is_counted_and_takes_no_revision`, of its group
/// of what takes no revision, run alone by its member on places that are each a schema of a real
/// Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_refusal_is_counted_and_takes_no_revision() {
    assert_eq!(
        ran(Clause::ARefusalIsCountedAndTakesNoRevision),
        Ok(Ran::Held)
    );
}

/// A commit that rests on a signal lands only while the value it was read at is the last, and names
/// each signal that changed, in the order of its guards (§1.3).
///
/// Scenario: the storage suite's clause
/// `a_commit_that_rests_on_a_signal_lands_only_while_it_is_unchanged`, of its group of what takes
/// no revision, run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_commit_that_rests_on_a_signal_lands_only_while_it_is_unchanged() {
    assert_eq!(
        ran(Clause::ACommitThatRestsOnASignalLandsOnlyWhileItIsUnchanged),
        Ok(Ran::Held)
    );
}

/// The last time the plane could admit anything for a space is kept in place of the one before,
/// whatever its time, and takes no revision.
///
/// Scenario: the storage suite's clause
/// `the_last_time_the_plane_could_admit_is_kept_beside_the_ledger`, of its group of what takes no
/// revision, run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn the_last_time_the_plane_could_admit_is_kept_beside_the_ledger() {
    assert_eq!(
        ran(Clause::TheLastTimeThePlaneCouldAdmitIsKeptBesideTheLedger),
        Ok(Ran::Held)
    );
}

/// Refusals counted and signals kept by several writers at once are each kept, none lost and none
/// counted twice.
///
/// Scenario: the storage suite's clause `refusals_and_signals_from_writers_at_once_are_each_kept`,
/// of its group of what takes no revision, run alone by its member on places that are each a schema
/// of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn refusals_and_signals_from_writers_at_once_are_each_kept() {
    assert_eq!(
        ran(Clause::RefusalsAndSignalsFromWritersAtOnceAreEachKept),
        Ok(Ran::Held)
    );
}

/// A step or a signal that names a generation, a revision, a time or an era not below 2^63 is
/// refused whole as `too_large`, before a stale era or a moved head, and writes nothing, and one
/// just below it is kept.
///
/// Scenario: the storage suite's clause `a_number_past_a_store_s_integer_is_refused_whole`, of its
/// group of what takes no revision, run alone by its member on places that are each a schema of a
/// real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_number_past_a_store_s_integer_is_refused_whole() {
    assert_eq!(
        ran(Clause::ANumberPastAStoreSIntegerIsRefusedWhole),
        Ok(Ran::Held)
    );
}
