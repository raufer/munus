// SPDX-License-Identifier: Apache-2.0
//! An export of a store that does not keep what this one does is refused, and writes nothing; this
//! store's own lacks nothing, and is taken.

use store::Error;
use store::kept::export::{Kind, Record, lacking};
use store::records::Field;

use super::super::{export, exported, imported};
use super::{memory, steps};

/// Returns the records of an export of a store in memory that holds one step.
fn plain() -> Vec<Record> {
    let store = memory("lacks, plain");
    steps(&store, 1);
    let (_, bytes) = exported(&mut store.connection(), &mut |_| Ok(())).unwrap();
    export::read(&bytes).unwrap()
}

/// An export of a store that does not keep what a step carries is refused as incomplete, by each
/// kind it lacks, and writes nothing.
///
/// Scenario: an export that says its store keeps no item served, one that says so of the work
/// under a hold, one of the holds begun at a region, and one of all three, as the store on Postgres
/// gives it; each imported into a new store in memory, which is then given the same export with
/// nothing said of what it lacks. What varies is what it lacks.
///
/// Expected behavior:
/// - each is refused as incomplete, with the kind, the items served where it lacks all three;
/// - nothing was written: the store then takes the whole export, at era 1.
#[test]
fn an_export_of_a_store_that_does_not_keep_what_a_step_carries_is_refused_and_writes_nothing() {
    let cases: [&[Kind]; 4] = [
        &[Kind::Served],
        &[Kind::Worked],
        &[Kind::Begun],
        &[Kind::Served, Kind::Worked, Kind::Begun],
    ];

    let answers = cases.map(|lacked| {
        let into = memory(&format!("lacks, into {lacked:?}"));
        let mut records = plain();
        records.extend(lacking(lacked));
        let refused = imported(&mut into.connection(), &records, 1);
        let taken = imported(&mut into.connection(), &plain(), 1).is_ok();
        (refused, taken)
    });

    let incomplete = |kind| (Err(Error::Incomplete(kind)), true);
    assert_eq!(
        answers,
        [
            incomplete(Kind::Served),
            incomplete(Kind::Worked),
            incomplete(Kind::Begun),
            incomplete(Kind::Served),
        ]
    );
}

/// A seat's head with no item served is refused, and never taken as an empty head.
///
/// Scenario: an export whose seat's head advanced twice and which holds no item served to it, as a
/// store that counted heads and kept no item gave one, imported into a new store in memory.
///
/// Expected behavior:
/// - it is refused as incomplete, with the items served.
#[test]
fn a_seat_s_head_with_no_item_served_is_refused_and_never_taken_as_empty() {
    let head = Record {
        kind: Kind::SeatHead,
        fields: vec![
            Field::Text("a".to_owned()),
            Field::Text("1:a5:agent1:p".to_owned()),
            Field::Number(2),
        ],
    };
    let mut records = plain();
    let after = records
        .iter()
        .position(|record| record.kind > Kind::SeatHead)
        .unwrap_or(records.len());
    records.insert(after, head);

    let refused = imported(&mut memory("lacks, a head").connection(), &records, 1);

    assert_eq!(refused, Err(Error::Incomplete(Kind::Served)));
}

/// This store's own export lacks nothing.
///
/// Scenario: the export of a store in memory that holds one step.
///
/// Expected behavior:
/// - no record of it says that the store does not keep a kind, so any store takes it whole or
///   refuses what it cannot keep.
#[test]
fn this_store_s_own_export_lacks_nothing() {
    let lacked = plain()
        .into_iter()
        .filter(|record| record.kind == Kind::Lacks)
        .collect::<Vec<_>>();

    assert_eq!(lacked, []);
}
