// SPDX-License-Identifier: Apache-2.0
//! The capabilities a store may lack, and the answer of what it lacks.

use munus_store::{Capability, MemoryAnchor, Store};

/// A type that meets every clause, as it says of itself.
struct Whole;

impl Store for Whole {
    fn lacks(&self) -> &[Capability] {
        &[]
    }
}

/// Returns the capability's place in the order of the sum; it names every member, so that a
/// member added to the sum stops this test's build until the list says it.
const fn place(capability: Capability) -> usize {
    match capability {
        Capability::Durability => 0,
        Capability::Failover => 1,
        Capability::Backup => 2,
        Capability::SeveralWriters => 3,
    }
}

/// The list of capabilities holds each member of the sum once, in its order.
///
/// Scenario: the closed sum of what a store may lack: durability, failover, a backup, and several
/// writers at once.
///
/// Expected behavior:
/// - the list of every member is exactly those four, in that order, each at its place.
#[test]
fn the_list_of_capabilities_holds_each_member_of_the_sum_once_in_its_order() {
    let all = Capability::ALL;

    assert_eq!(
        all,
        [
            Capability::Durability,
            Capability::Failover,
            Capability::Backup,
            Capability::SeveralWriters,
        ]
    );
    assert_eq!(
        all.iter()
            .map(|capability| place(*capability))
            .collect::<Vec<_>>(),
        [0, 1, 2, 3]
    );
}

/// The anchor in memory says it lacks every capability.
///
/// Scenario: an anchor kept in memory, which nothing outlives its process, with no replica and
/// no backup, written by its own process alone.
///
/// Expected behavior:
/// - what it lacks is every capability of the list, each once.
#[test]
fn the_anchor_in_memory_says_it_lacks_every_capability() {
    let anchor = MemoryAnchor::new();

    let lacks = anchor.lacks();

    assert_eq!(lacks, Capability::ALL);
}

/// A store that meets every clause says it lacks none.
///
/// Scenario: a type of these tests that says of itself that it meets every clause.
///
/// Expected behavior:
/// - what it lacks is empty.
#[test]
fn a_store_that_meets_every_clause_says_it_lacks_none() {
    let lacks = Whole.lacks();

    assert_eq!(lacks, &[] as &[Capability]);
}
