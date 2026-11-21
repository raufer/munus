// SPDX-License-Identifier: Apache-2.0
//! The proof of the courier's, the followers' and the operator's clauses and of the harness that
//! ends a process: every one fails against a store that has built nothing, and a store that lacks
//! a capability is not run on the clauses that need it and is asked nothing for them.

use munus_store_suite::{Run, courier};
use store::Capability;

use crate::ready;
use crate::unbuilt::Unbuilt;

/// Returns the name of every clause of these groups, in the order they run.
fn every_name() -> Vec<&'static str> {
    courier::Clause::ALL
        .iter()
        .map(|clause| clause.name())
        .collect()
}

/// Returns a run of every clause of these groups on the stores the factory makes.
fn every(factory: &Unbuilt) -> Run {
    ready(courier::every(factory))
}

/// Every clause of these groups fails against a store that has built nothing, and none holds.
///
/// Scenario: a factory of stores that answer every call of every group as not built and lack no
/// capability, run through every clause of the courier.
///
/// Expected behavior:
/// - no clause holds, and none is left unrun;
/// - every clause breaks, each once, in the order of the groups;
/// - each says that a call answered `not_built`.
#[test]
fn every_clause_of_these_groups_fails_against_a_store_that_has_built_nothing() {
    let factory = Unbuilt::lacking(&[]);

    let run = every(&factory);

    assert_eq!(run.held(), Vec::<&str>::new());
    assert_eq!(run.lacked(), Vec::new());
    let broken = run.broken();
    assert_eq!(
        broken
            .iter()
            .map(|broken| broken.clause)
            .collect::<Vec<_>>(),
        every_name()
    );
    assert!(
        broken
            .iter()
            .all(|broken| broken.found.ends_with("answered `not_built`")),
        "{run}"
    );
}

/// Each clause of these groups run alone by its member fails under its own name and sentence.
///
/// Scenario: a factory of stores that have built nothing, and each member of the closed sum of
/// the courier's clauses, run alone; what varies is the member.
///
/// Expected behavior:
/// - each breaks under the member's name and the sentence it holds;
/// - the names are each distinct.
#[test]
fn each_clause_of_these_groups_run_alone_fails_under_its_own_name_and_sentence() {
    let factory = Unbuilt::lacking(&[]);

    let couriers: Vec<_> = courier::Clause::ALL
        .iter()
        .map(|clause| (*clause, ready(courier::run(*clause, &factory))))
        .collect();

    for (clause, ran) in &couriers {
        let broken = ran.as_ref().map_err(|broken| (broken.clause, broken.holds));
        assert_eq!(broken, Err((clause.name(), clause.holds())));
    }
    let mut names = every_name();
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count);
}

/// A store that lacks every capability is still run on every clause of the courier.
///
/// Scenario: a factory of stores that have built nothing and say they lack durability,
/// failover, a backup and several writers at once, run through every clause of the courier.
///
/// Expected behavior:
/// - no clause is left unrun and none holds;
/// - every clause breaks.
#[test]
fn a_store_that_lacks_every_capability_is_still_run_on_every_clause_of_the_courier() {
    let factory = Unbuilt::lacking(Capability::ALL);

    let run = every(&factory);

    assert_eq!(run.lacked(), Vec::new());
    assert_eq!(run.held(), Vec::<&str>::new());
    assert_eq!(run.broken().len(), courier::Clause::ALL.len());
}
