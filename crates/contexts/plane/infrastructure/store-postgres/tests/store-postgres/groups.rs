// SPDX-License-Identifier: Apache-2.0
//! The storage suite's groups of a step and of what takes no revision on a real Postgres, each
//! called by its name and its run asserted whole: no clause broken and none left unrun, since the
//! store serves several writers and these groups need nothing else it lacks. The store builds no
//! other group, and the suite's other groups do not compile for it.

use store_suite::{beside, ledger};

use crate::factory::{Schemas, runtime};

/// Every clause of a step holds on Postgres.
///
/// Scenario: the storage suite's group of a step, run whole by its name on places that are each a
/// new schema of a real Postgres: the reads by id, by party and by overlap of regions, the read of
/// a measure over a window, the store's time and the commit, several writers at once among them,
/// and an acknowledged commit outliving its connection (§9, clauses 1, 2, 3 and 10).
///
/// Expected behavior:
/// - no clause breaks;
/// - no clause is left unrun for a capability the store lacks.
#[test]
fn every_clause_of_a_step_holds_on_postgres() {
    let factory = Schemas::named("step");

    let run = runtime().block_on(ledger::every(&factory));

    assert!(run.broken().is_empty(), "{run}");
    assert_eq!(run.lacked(), [], "{run}");
}

/// Every clause of what takes no revision holds on Postgres.
///
/// Scenario: the storage suite's group of what takes no revision, run whole by its name on places
/// that are each a new schema of a real Postgres: a signal's last value, a refusal's count, the
/// last time the plane could admit, a commit that rests on a signal, writers at once, and the
/// bound on the numbers a step and a signal name (§1.3; §9, clause 7).
///
/// Expected behavior:
/// - no clause breaks;
/// - no clause is left unrun for a capability the store lacks.
#[test]
fn every_clause_of_what_takes_no_revision_holds_on_postgres() {
    let factory = Schemas::named("beside");

    let run = runtime().block_on(beside::every(&factory));

    assert!(run.broken().is_empty(), "{run}");
    assert_eq!(run.lacked(), [], "{run}");
}
