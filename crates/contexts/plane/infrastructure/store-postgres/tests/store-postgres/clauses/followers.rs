// SPDX-License-Identifier: Apache-2.0
//! Each clause of the storage suite's group of followers on a real Postgres, a test of its own,
//! named as its clause, that runs it alone by its member through the suite's `followers::run`, so
//! that each is timed alone. That every member has its test here, in that one form, is held by
//! `clauses.rs`, which reads this file's text.

use store_suite::Ran;
use store_suite::followers::{self, Clause};

use crate::factory::{Schemas, runtime};

/// The text of this file, which `clauses.rs` reads to hold that every member has its test here.
pub const TEXT: &str = include_str!("followers.rs");

/// Returns the word that opens the names of a clause's places: the group's, then the clause's
/// place in it.
pub fn word(clause: Clause) -> String {
    let place = Clause::ALL.iter().position(|member| *member == clause);
    format!("followers{}", place.unwrap())
}

/// The feed gives a space's entries after a cursor, in revision order, at most the limit, and none
/// only at the head (§9, clause 2).
///
/// Scenario: the storage suite's clause
/// `the_feed_gives_a_space_s_entries_after_a_cursor_in_revision_order`, of its group of followers,
/// run alone by its member through `followers::run` on places that are each a schema of a real
/// Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn the_feed_gives_a_space_s_entries_after_a_cursor_in_revision_order() {
    let factory = Schemas::named(word(
        Clause::TheFeedGivesASpaceSEntriesAfterACursorInRevisionOrder,
    ));

    let ran = runtime().block_on(followers::run(
        Clause::TheFeedGivesASpaceSEntriesAfterACursorInRevisionOrder,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// The feed gives back what the plane wrote of each entry and its content, byte for byte (§9,
/// clause 10).
///
/// Scenario: the storage suite's clause `the_feed_reads_content_back_byte_for_byte`, of its group
/// of followers, run alone by its member through `followers::run` on places that are each a schema
/// of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn the_feed_reads_content_back_byte_for_byte() {
    let factory = Schemas::named(word(Clause::TheFeedReadsContentBackByteForByte));

    let ran = runtime().block_on(followers::run(
        Clause::TheFeedReadsContentBackByteForByte,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A cursor that is not the empty cursor and names no entry of the space is too old, and one that
/// is or names one is not.
///
/// Scenario: the storage suite's clause `a_cursor_that_names_no_entry_is_too_old`, of its group of
/// followers, run alone by its member through `followers::run` on places that are each a schema of
/// a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_cursor_that_names_no_entry_is_too_old() {
    let factory = Schemas::named(word(Clause::ACursorThatNamesNoEntryIsTooOld));

    let ran = runtime().block_on(followers::run(
        Clause::ACursorThatNamesNoEntryIsTooOld,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A follower beside a writer is served every entry once, in order, and nothing is visible behind
/// one already served (§9, clause 2).
///
/// Scenario: the storage suite's clause
/// `the_feed_beside_a_writer_serves_every_entry_once_in_order`, of its group of followers, run
/// alone by its member through `followers::run` on places that are each a schema of a real
/// Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn the_feed_beside_a_writer_serves_every_entry_once_in_order() {
    let factory = Schemas::named(word(
        Clause::TheFeedBesideAWriterServesEveryEntryOnceInOrder,
    ));

    let ran = runtime().block_on(followers::run(
        Clause::TheFeedBesideAWriterServesEveryEntryOnceInOrder,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}

/// A follower's cursor is kept in place of the one before, whatever it is, the empty cursor among
/// them, for each follower and each space, one past 2^63 is refused whole, and it takes no
/// revision.
///
/// Scenario: the storage suite's clause `a_follower_s_cursor_is_saved_and_read_back`, of its group
/// of followers, run alone by its member through `followers::run` on places that are each a schema
/// of a real Postgres.
///
/// Expected behavior:
/// - the clause holds: it neither breaks nor is left unrun for a capability the store lacks.
#[test]
fn a_follower_s_cursor_is_saved_and_read_back() {
    let factory = Schemas::named(word(Clause::AFollowerSCursorIsSavedAndReadBack));

    let ran = runtime().block_on(followers::run(
        Clause::AFollowerSCursorIsSavedAndReadBack,
        &factory,
    ));

    assert_eq!(ran, Ok(Ran::Held));
}
