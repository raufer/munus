// SPDX-License-Identifier: Apache-2.0
//! Each clause of the storage suite's group of a step on a real Postgres, a test of its own named
//! as its clause and run alone by its member, so that each is timed alone. That every member has
//! its test here is held by `clauses.rs`, which reads this file's text.

use store_suite::ledger::{self, Clause};
use store_suite::{Broken, Ran};

use crate::factory::{Schemas, runtime};

/// The text of this file, which `clauses.rs` reads to hold that every member has its test here.
pub const TEXT: &str = include_str!("ledger.rs");

/// Returns the word that opens the names of a clause's places: the group's, then the clause's
/// place in it.
pub fn word(clause: Clause) -> String {
    let place = Clause::ALL.iter().position(|member| *member == clause);
    format!("step{}", place.unwrap())
}

/// Returns how a clause of a step went on places that are each a schema of a real Postgres.
fn ran(clause: Clause) -> Result<Ran, Broken> {
    runtime().block_on(ledger::run(clause, &Schemas::named(word(clause))))
}

/// Each space has one ledger, and nothing is ordered across two (§1.1; §9, clause 1).
///
/// Scenario: the storage suite's clause `spaces_are_ordered_apart`, of its group of a step, run
/// alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn spaces_are_ordered_apart() {
    assert_eq!(ran(Clause::SpacesAreOrderedApart), Ok(Ran::Held));
}

/// Each entry takes the next revision, from 1, and an entry that leaves a gap or repeats a revision
/// is refused (§1.1).
///
/// Scenario: the storage suite's clause `revisions_are_contiguous_from_one`, of its group of a
/// step, run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn revisions_are_contiguous_from_one() {
    assert_eq!(ran(Clause::RevisionsAreContiguousFromOne), Ok(Ran::Held));
}

/// A step lands whole or not at all: a refused step writes none of its entries or facts and takes
/// no revision (§9, clauses 2 and 9).
///
/// Scenario: the storage suite's clause `a_step_lands_whole_or_not_at_all`, of its group of a step,
/// run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_step_lands_whole_or_not_at_all() {
    assert_eq!(ran(Clause::AStepLandsWholeOrNotAtAll), Ok(Ran::Held));
}

/// A commit lands only on the head it expects, and gives the head as it is now where it moved.
///
/// Scenario: the storage suite's clause `a_commit_on_a_moved_head_is_refused`, of its group of a
/// step, run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_commit_on_a_moved_head_is_refused() {
    assert_eq!(ran(Clause::ACommitOnAMovedHeadIsRefused), Ok(Ran::Held));
}

/// A step of an era not the store's is refused, the one after it and the one before.
///
/// Scenario: the storage suite's clause `a_step_of_another_era_is_refused`, of its group of a step,
/// run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_step_of_another_era_is_refused() {
    assert_eq!(ran(Clause::AStepOfAnotherEraIsRefused), Ok(Ran::Held));
}

/// A commit checks the era, then the head, then the step: no entry, an entry out of order, a time
/// behind, an id recorded, each check over the whole step.
///
/// Scenario: the storage suite's clause `the_commit_checks_in_the_port_s_order`, of its group of a
/// step, run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn the_commit_checks_in_the_port_s_order() {
    assert_eq!(ran(Clause::TheCommitChecksInThePortSOrder), Ok(Ran::Held));
}

/// Of writers that race on one head exactly one lands, and each other is told where the head moved
/// (§9, clause 2).
///
/// Scenario: the storage suite's clause `racing_connections_one_lands`, of its group of a step, run
/// alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn racing_connections_one_lands() {
    assert_eq!(ran(Clause::RacingConnectionsOneLands), Ok(Ran::Held));
}

/// Writers that retry on a moved head land each step once, at contiguous revisions (§9, clause 2).
///
/// Scenario: the storage suite's clause `retrying_writers_are_serialised`, of its group of a step,
/// run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn retrying_writers_are_serialised() {
    assert_eq!(ran(Clause::RetryingWritersAreSerialised), Ok(Ran::Held));
}

/// No reader sees part of a step: its facts and its entries appear with the head at its end (§9,
/// clause 2).
///
/// Scenario: the storage suite's clause `no_reader_sees_part_of_a_step`, of its group of a step,
/// run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn no_reader_sees_part_of_a_step() {
    assert_eq!(ran(Clause::NoReaderSeesPartOfAStep), Ok(Ran::Held));
}

/// Every read is at one revision: all it finds is of the head it gives.
///
/// Scenario: the storage suite's clause `a_reader_sees_one_revision_throughout`, of its group of a
/// step, run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_reader_sees_one_revision_throughout() {
    assert_eq!(ran(Clause::AReaderSeesOneRevisionThroughout), Ok(Ran::Held));
}

/// The store's time never runs back, and neither does an entry's time or its pair of generation and
/// revision (§1.1; P8, §11).
///
/// Scenario: the storage suite's clause `time_and_pairs_never_run_back`, of its group of a step,
/// run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn time_and_pairs_never_run_back() {
    assert_eq!(ran(Clause::TimeAndPairsNeverRunBack), Ok(Ran::Held));
}

/// An author holds an id once, another author may hold it too, and a writer whose commit went
/// unanswered finds by the id what was recorded (§9, clause 3; P7, §11).
///
/// Scenario: the storage suite's clause `an_id_is_held_once_per_author`, of its group of a step,
/// run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_id_is_held_once_per_author() {
    assert_eq!(ran(Clause::AnIdIsHeldOncePerAuthor), Ok(Ran::Held));
}

/// An entry never changes, whatever is committed after it (§1.1).
///
/// Scenario: the storage suite's clause `an_entry_never_changes`, of its group of a step, run alone
/// by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_entry_never_changes() {
    assert_eq!(ran(Clause::AnEntryNeverChanges), Ok(Ran::Held));
}

/// What the plane wrote of an entry or a fact reads back byte for byte, on every handle (§9,
/// clause 10).
///
/// Scenario: the storage suite's clause `entries_read_back_byte_for_byte`, of its group of a step,
/// run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn entries_read_back_byte_for_byte() {
    assert_eq!(ran(Clause::EntriesReadBackByteForByte), Ok(Ran::Held));
}

/// An entry's content is kept apart, and the entry reads whole without it.
///
/// Scenario: the storage suite's clause `an_entry_reads_whole_without_its_content`, of its group of
/// a step, run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_entry_reads_whole_without_its_content() {
    assert_eq!(
        ran(Clause::AnEntryReadsWholeWithoutItsContent),
        Ok(Ran::Held)
    );
}

/// Each entry reads back as committed, with its link to the entry before it, so a chain written
/// whole reads back whole.
///
/// Scenario: the storage suite's clause `the_chain_reads_back_whole`, of its group of a step, run
/// alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn the_chain_reads_back_whole() {
    assert_eq!(ran(Clause::TheChainReadsBackWhole), Ok(Ran::Held));
}

/// A commit acknowledged outlives the handle that made it, while its place stands (§9, clause 2).
///
/// Scenario: the storage suite's clause `acknowledged_commits_outlive_their_connection`, of its
/// group of a step, run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn acknowledged_commits_outlive_their_connection() {
    assert_eq!(
        ran(Clause::AcknowledgedCommitsOutliveTheirConnection),
        Ok(Ran::Held)
    );
}

/// The store ends no fact by itself, one whose due time has passed included (§9, clause 10).
///
/// Scenario: the storage suite's clause `the_store_ends_no_fact_by_itself`, of its group of a step,
/// run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn the_store_ends_no_fact_by_itself() {
    assert_eq!(ran(Clause::TheStoreEndsNoFactByItself), Ok(Ran::Held));
}

/// A read by id answers a fact at its last state, or every entry under the id, and nothing for an
/// id under which nothing is written.
///
/// Scenario: the storage suite's clause `a_read_by_id_answers_the_fact_or_the_entries_under_it`, of
/// its group of a step, run alone by its member on places that are each a schema of a real
/// Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_read_by_id_answers_the_fact_or_the_entries_under_it() {
    assert_eq!(
        ran(Clause::AReadByIdAnswersTheFactOrTheEntriesUnderIt),
        Ok(Ran::Held)
    );
}

/// A read by party answers each fact whose envelope names the party, once.
///
/// Scenario: the storage suite's clause `a_read_by_party_answers_the_facts_that_name_it`, of its
/// group of a step, run alone by its member on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_read_by_party_answers_the_facts_that_name_it() {
    assert_eq!(
        ran(Clause::AReadByPartyAnswersTheFactsThatNameIt),
        Ok(Ran::Held)
    );
}

/// A read by region answers each fact one of whose regions overlaps it, as the kernel's `overlaps`
/// says, for every pair of a fixed set of seats, prefixes, intervals and every seat of a role, and
/// after each fact moves.
///
/// Scenario: the storage suite's clause `a_read_by_region_answers_the_facts_whose_regions_overlap`,
/// of its group of a step, run alone by its member on places that are each a schema of a real
/// Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_read_by_region_answers_the_facts_whose_regions_overlap() {
    assert_eq!(
        ran(Clause::AReadByRegionAnswersTheFactsWhoseRegionsOverlap),
        Ok(Ran::Held)
    );
}

/// An amount a step adds to one group of a measure reads back in the sum over every window that
/// holds the step's time and in none that does not, and not by another group or another measure
/// (§1.4).
///
/// Scenario: the storage suite's clause `an_amount_reads_back_in_every_window_that_holds_its_step`,
/// of its group of a step, run alone by its member on places that are each a schema of a real
/// Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn an_amount_reads_back_in_every_window_that_holds_its_step() {
    assert_eq!(
        ran(Clause::AnAmountReadsBackInEveryWindowThatHoldsItsStep),
        Ok(Ran::Held)
    );
}
