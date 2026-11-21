// SPDX-License-Identifier: Apache-2.0
//! A run of clauses, and a clause that broke: what each says of itself.

use munus_store_suite::{Broken, Ran, Run};
use store::Capability;

/// Returns a broken clause of the given name, which found what is given.
fn broken(clause: &'static str, found: &str) -> Broken {
    Broken {
        clause,
        holds: "a commit lands only on the head it expects",
        found: found.to_owned(),
    }
}

/// A run says what held, what was not run and with which capability lacked, and what broke.
///
/// Scenario: a run of four clauses, one held, one not run because the store lacks several writers
/// at once, and two broken, followed by a run of one clause that held.
///
/// Expected behavior:
/// - what held is the first and the last, in their order;
/// - what was not run is the second, with the capability;
/// - what broke is the two broken, in their order;
/// - the run's text gives a line for each clause, in the order they ran, saying how it went.
#[test]
fn a_run_says_what_held_what_was_not_run_and_what_broke() {
    let mut first = Run::default();
    first.push("held", Ok(Ran::Held));
    first.push("unrun", Ok(Ran::Lacked(Capability::SeveralWriters)));
    first.push(
        "moved",
        Err(broken("moved", "`read` answered `unavailable`")),
    );
    first.push(
        "other",
        Err(broken("other", "`commit` answered `not_built`")),
    );
    let mut second = Run::default();
    second.push("later", Ok(Ran::Held));

    let run = first.and(second);

    assert_eq!(run.held(), ["held", "later"]);
    assert_eq!(run.lacked(), [("unrun", Capability::SeveralWriters)]);
    assert_eq!(
        run.broken(),
        [
            &broken("moved", "`read` answered `unavailable`"),
            &broken("other", "`commit` answered `not_built`"),
        ]
    );
    assert_eq!(
        run.to_string(),
        "held: `held`\n\
         not run: `unrun`, because the store lacks SeveralWriters\n\
         broken: `moved`: a commit lands only on the head it expects, but `read` answered `unavailable`\n\
         broken: `other`: a commit lands only on the head it expects, but `commit` answered `not_built`\n\
         held: `later`\n"
    );
}

/// A broken clause says its name, the sentence it holds, and what the store answered.
///
/// Scenario: a clause that a store broke by answering a commit as not built.
///
/// Expected behavior:
/// - its text is its name in backticks, the sentence, and what was found after "but".
#[test]
fn a_broken_clause_says_its_name_what_it_holds_and_what_the_store_answered() {
    let found = broken(
        "a_commit_on_a_moved_head_is_refused",
        "`commit` answered `not_built`",
    );

    let text = found.to_string();

    assert_eq!(
        text,
        "`a_commit_on_a_moved_head_is_refused`: a commit lands only on the head it expects, but \
         `commit` answered `not_built`"
    );
}
