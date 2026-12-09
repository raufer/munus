// SPDX-License-Identifier: Apache-2.0
//! The storage suite's clauses of a step on the embedded store, on a file and in memory, each a
//! test of its own, so that each is timed alone and nextest runs them side by side; the test that
//! the list is whole, read from the two modules' own text by the suite's `census`; and the test
//! that no two clauses name their places alike, so that tests in one process never meet.
//!
//! | Module | Its tests |
//! |---|---|
//! | `on_a_file` | one for each member of `store_suite::ledger::Clause`, on places on files |
//! | `in_memory` | one for each member of `store_suite::ledger::Clause`, on places in memory |
//!
//! A test of these modules is named as its clause, its doc opens with the clause's sentence, and
//! its body is one form: it runs the clause by its member through `ledger::run`, on places named
//! by the clause's word, driving its future on the test's own thread, and asserts that the clause
//! held. The suite's other groups run whole, in `groups.rs`.

mod in_memory;
mod on_a_file;

use std::collections::BTreeSet;

use store_suite::census::{Form, Group, Sum};
use store_suite::ledger::Clause;

/// The group of a step, as the two modules run its clauses alone.
const STEP: Sum<Clause> = Sum {
    group: "a step",
    runner: "ledger::run",
    all: Clause::ALL,
    name: Clause::name,
    holds: Clause::holds,
};

/// How `on_a_file` writes the one form: places that are each a file.
const ON_A_FILE: Form = Form {
    on: "on a file",
    factory: "Files::named",
    drive: "drive",
};

/// How `in_memory` writes the one form: places that are each a database in memory.
const IN_MEMORY: Form = Form {
    on: "in memory",
    factory: "Places::named",
    drive: "drive",
};

/// Returns the word that opens the names of a clause's places, on a file and in memory: the
/// group's, then the clause's place in it.
pub fn word(clause: Clause) -> String {
    let place = Clause::ALL.iter().position(|member| *member == clause);
    format!("step{}", place.unwrap())
}

/// Every clause of a step has its test on a file and in memory under its name, and every test
/// names one.
///
/// Scenario: the members of the storage suite's closed sum of the clauses of a step, each with its
/// clause's name and sentence; and the tests of the modules `on_a_file` and `in_memory` as the
/// crate holds them, each read as its name, its body and its doc's first paragraph.
///
/// Expected behavior:
/// - each member has a test in each module, named as its clause, whose body runs it through
///   `ledger::run` on that module's places and asserts that it held;
/// - each test is named as a clause of the group, and its body is that one form;
/// - each test's doc opens with its clause's sentence.
#[test]
fn every_clause_of_a_step_has_its_test_on_a_file_and_in_memory_and_every_test_names_one() {
    let groups = [
        Group::new(ON_A_FILE, STEP, "clauses/on_a_file.rs", on_a_file::TEXT),
        Group::new(IN_MEMORY, STEP, "clauses/in_memory.rs", in_memory::TEXT),
    ];

    let untested: Vec<String> = groups.iter().flat_map(Group::untested).collect();
    let unnamed: Vec<String> = groups.iter().flat_map(Group::unnamed).collect();
    let unsaid: Vec<String> = groups.iter().flat_map(Group::unsaid).collect();

    assert_eq!(untested, Vec::<String>::new());
    assert_eq!(unnamed, Vec::<String>::new());
    assert_eq!(unsaid, Vec::<String>::new());
}

/// Each clause's places are named by a word that no other clause's are.
///
/// Scenario: every member of the group of a step, and the word that opens the name of each place
/// its tests make, on a file and in memory, as when every test runs in one process at once.
///
/// Expected behavior:
/// - no two members have one word.
#[test]
fn each_clause_s_places_are_named_by_a_word_that_no_other_clause_s_are() {
    let words: Vec<String> = Clause::ALL.iter().map(|clause| word(*clause)).collect();

    let distinct: BTreeSet<&String> = words.iter().collect();

    assert_eq!(distinct.len(), words.len(), "{words:?}");
}
