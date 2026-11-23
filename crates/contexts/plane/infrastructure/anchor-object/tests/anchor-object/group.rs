// SPDX-License-Identifier: Apache-2.0
//! The storage suite's group of the anchor, on a real server: each place a new anchor under a
//! prefix of the test's own, and each handle the anchor opened on it again.

use munus_anchor_object::ObjectAnchor;
use store::{Capability, Store};
use store_suite::anchor;

use crate::factory::{Objects, prefix, runtime, settings};

/// Every clause of the anchor holds on the anchor as an object.
///
/// Scenario: the storage suite's group of the anchor, run whole by its name on new anchors'
/// objects on a real server, each handle opened again on its object: a new anchor, the rule's
/// cases answered and kept, what reads back on another handle, and a number not below 2^63.
///
/// Expected behavior:
/// - no clause breaks;
/// - no clause is left unrun.
#[test]
fn every_clause_of_the_anchor_holds_on_an_object() {
    let objects = Objects::new("group");

    let run = runtime().block_on(anchor::every(&objects));

    assert!(run.broken().is_empty(), "{run}");
    assert_eq!(run.lacked(), [], "{run}");
}

/// The anchor as an object says it lacks failover and a backup, and nothing else.
///
/// Scenario: a new anchor's object on a real server, which outlives its process as the server
/// does and serves several writers on any host, and whose bucket's replication and versions it
/// cannot see.
///
/// Expected behavior:
/// - what it lacks is failover and a backup, in the order of the sum.
#[test]
fn the_anchor_as_an_object_lacks_failover_and_a_backup() {
    let place = prefix("lacks");
    let anchor = runtime()
        .block_on(ObjectAnchor::new(&settings(&place)))
        .unwrap();

    let lacks = anchor.lacks();

    assert_eq!(lacks, [Capability::Failover, Capability::Backup]);
}
