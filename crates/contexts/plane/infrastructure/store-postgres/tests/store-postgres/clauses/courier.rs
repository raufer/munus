// SPDX-License-Identifier: Apache-2.0
//! Each clause of the storage suite's group of the courier on a real Postgres, a test of its own,
//! named as its clause, that runs it alone by its member through the suite's `courier::run`, so
//! that each is timed alone. That every member has its test here, in that one form, is held by
//! `clauses.rs`, which reads this file's text.

use store_suite::Ran;
use store_suite::courier::{self, Clause};

use crate::factory::{Schemas, runtime};

/// The text of this file, which `clauses.rs` reads to hold that every member has its test here.
pub const TEXT: &str = include_str!("courier.rs");

/// Returns the word that opens the names of a clause's places: the group's, then the clause's
/// place in it.
pub fn word(clause: Clause) -> String {
    let place = Clause::ALL.iter().position(|member| *member == clause);
    format!("courier{}", place.unwrap())
}

/// What is due is what falls due at or before the time asked, earlier or later than the store's own
/// clock, and a time past 2^63 is too large (§8.2).
///
/// Scenario: the storage suite's clause
/// `what_is_due_is_read_by_the_time_asked_and_never_the_store_s_clock`, of its group of the
/// courier, run alone by its member through `courier::run` on places that are each a schema of a
/// real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn what_is_due_is_read_by_the_time_asked_and_never_the_store_s_clock() {
    let factory = Schemas::named(word(
        Clause::WhatIsDueIsReadByTheTimeAskedAndNeverTheStoreSClock,
    ));

    let ran = runtime().block_on(courier::run(
        Clause::WhatIsDueIsReadByTheTimeAskedAndNeverTheStoreSClock,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// What is due comes from every space, the earliest first, at most the limit asked.
///
/// Scenario: the storage suite's clause
/// `what_is_due_comes_earliest_first_across_spaces_at_most_the_limit`, of its group of the courier,
/// run alone by its member through `courier::run` on places that are each a schema of a real
/// Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn what_is_due_comes_earliest_first_across_spaces_at_most_the_limit() {
    let factory = Schemas::named(word(
        Clause::WhatIsDueComesEarliestFirstAcrossSpacesAtMostTheLimit,
    ));

    let ran = runtime().block_on(courier::run(
        Clause::WhatIsDueComesEarliestFirstAcrossSpacesAtMostTheLimit,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// What is due comes in the order of due time, then space, then id, each by its bytes, from the
/// start and after an item, whether the list holds the item or not, at most the limit asked, and
/// an item's time past 2^63 is too large (§8.2).
///
/// Scenario: the storage suite's clause
/// `what_is_due_is_read_on_after_an_item_in_the_order_of_due_time_space_and_id`, of its group of
/// the courier, run alone by its member through `courier::run` on places that are each a schema of
/// a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn what_is_due_is_read_on_after_an_item_in_the_order_of_due_time_space_and_id() {
    let factory = Schemas::named(word(
        Clause::WhatIsDueIsReadOnAfterAnItemInTheOrderOfDueTimeSpaceAndId,
    ));

    let ran = runtime().block_on(courier::run(
        Clause::WhatIsDueIsReadOnAfterAnItemInTheOrderOfDueTimeSpaceAndId,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// What is due follows each step that makes, moves or removes a fact's due time, a refused step
/// moves none, and nothing reserves or expires an item (§9, clause 10).
///
/// Scenario: the storage suite's clause
/// `what_is_due_follows_each_step_that_moves_it_and_nothing_reserves_it`, of its group of the
/// courier, run alone by its member through `courier::run` on places that are each a schema of a
/// real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn what_is_due_follows_each_step_that_moves_it_and_nothing_reserves_it() {
    let factory = Schemas::named(word(
        Clause::WhatIsDueFollowsEachStepThatMovesItAndNothingReservesIt,
    ));

    let ran = runtime().block_on(courier::run(
        Clause::WhatIsDueFollowsEachStepThatMovesItAndNothingReservesIt,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A signal moves its fact's due time, earlier or later, where the fact's last step is at or before
/// the bookmark it was decided at, and otherwise is kept and moves nothing (§1.3).
///
/// Scenario: the storage suite's clause
/// `a_signal_moves_its_fact_s_due_time_where_the_fact_has_not_moved_since_it_was_decided`, of its
/// group of the courier, run alone by its member through `courier::run` on places that are each a
/// schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_signal_moves_its_fact_s_due_time_where_the_fact_has_not_moved_since_it_was_decided() {
    let factory = Schemas::named(word(
        Clause::ASignalMovesItsFactSDueTimeWhereTheFactHasNotMovedSinceItWasDecided,
    ));

    let ran = runtime().block_on(courier::run(
        Clause::ASignalMovesItsFactSDueTimeWhereTheFactHasNotMovedSinceItWasDecided,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A signal never makes or removes a fact's due time: one that states none, one about a fact with
/// none or about no fact, and a late one about a fact a step cleared move nothing (§1.3).
///
/// Scenario: the storage suite's clause `a_signal_never_makes_or_removes_a_fact_s_due_time`, of its
/// group of the courier, run alone by its member through `courier::run` on places that are each a
/// schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_signal_never_makes_or_removes_a_fact_s_due_time() {
    let factory = Schemas::named(word(Clause::ASignalNeverMakesOrRemovesAFactSDueTime));

    let ran = runtime().block_on(courier::run(
        Clause::ASignalNeverMakesOrRemovesAFactSDueTime,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// Every kind of signal about one fact moves its one item of the due list, the last kept standing
/// (§1.3).
///
/// Scenario: the storage suite's clause `every_kind_of_signal_about_one_fact_moves_its_one_item`,
/// of its group of the courier, run alone by its member through `courier::run` on places that are
/// each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn every_kind_of_signal_about_one_fact_moves_its_one_item() {
    let factory = Schemas::named(word(Clause::EveryKindOfSignalAboutOneFactMovesItsOneItem));

    let ran = runtime().block_on(courier::run(
        Clause::EveryKindOfSignalAboutOneFactMovesItsOneItem,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A read by due time answers each fact of the space whose due time has come by the time, and no
/// other, and a time past 2^63 is too large.
///
/// Scenario: the storage suite's clause
/// `a_read_by_due_time_answers_the_facts_of_the_space_due_by_it`, of its group of the courier, run
/// alone by its member through `courier::run` on places that are each a schema of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_read_by_due_time_answers_the_facts_of_the_space_due_by_it() {
    let factory = Schemas::named(word(Clause::AReadByDueTimeAnswersTheFactsOfTheSpaceDueByIt));

    let ran = runtime().block_on(courier::run(
        Clause::AReadByDueTimeAnswersTheFactsOfTheSpaceDueByIt,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}
