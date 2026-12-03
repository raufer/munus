// SPDX-License-Identifier: Apache-2.0
//! What a step carries is written in the step's own transaction, read at the two points inside it
//! and after one that fails.

use kernel::shape::ledger::{Grouped, Id, Measure, Name, Time};
use kernel::shape::parties::Party;
use kernel::shape::seats::{Region, Worked};
use rusqlite::Connection;
use store::{Commit, Counts, Error, Step};

use super::super::{commit, committed};
use super::{EMPTY, at, seat, step, table};
use crate::schema;

/// Returns the step of one entry that serves an item to the seat's head, is work under `h` at 1,
/// keys the fact `f` at the seat and states that `f` counts once as `o` in the seat's group of `m`.
fn carrying() -> Step {
    let mut one = step(EMPTY, "one", b"");
    one.facts[0].keys.regions = vec![Region::Seat(seat())];
    one.facts[0].keys.counts = vec![Counts {
        measure: Measure {
            name: Name("m".to_owned()),
        },
        group: vec![Grouped::Party(Party::Seat(seat()))],
        once: Id("o".to_owned()),
        since: Time(1),
    }];
    one.worked = Some(Worked {
        hold: Id("h".to_owned()),
        at: Time(1),
        due: None,
    });
    one
}

/// Returns a row for each table that holds something of what a step carried, in one order.
fn kept(open: &Connection) -> Vec<String> {
    table(
        open,
        "SELECT 'served ' || fact FROM served UNION ALL SELECT 'worked ' || hold FROM worked
         UNION ALL SELECT 'begun ' || fact FROM begun UNION ALL SELECT 'counted ' || fact FROM counted",
    )
}

/// What a step carries is written inside its own transaction, all of it before the head moves.
///
/// Scenario: on a schema in memory, a step that serves an item, is work under a hold, keys a fact
/// at a region and states what the fact counts in lands, with both points inside the commit
/// reading, in the commit's transaction, the tables of what a step carries (§9, clause 2).
///
/// Expected behavior:
/// - at the point after the check of the era, the tables hold nothing, so nothing of it was written
///   before the transaction;
/// - at the point after the step's rows, they hold the item, the work, the fact at its region and
///   what it counts in, so nothing of it waits for a transaction of its own;
/// - the step lands, and they hold the same after it.
#[test]
fn what_a_step_carries_is_written_inside_its_own_transaction() {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();
    let (mut inside, mut written) = (vec!["unread".to_owned()], Vec::new());

    let landed = committed(
        &mut connection,
        &carrying(),
        |open| {
            inside = kept(open);
            Ok(())
        },
        |open| {
            written = kept(open);
            Ok(())
        },
    );

    let whole = ["served f", "worked h", "begun f", "counted f"];
    assert_eq!(landed, Ok(Commit::Landed(at(1))));
    assert_eq!(inside, Vec::<String>::new());
    assert_eq!(written, whole);
    assert_eq!(kept(&connection), whole);
}

/// A step that fails after its rows are written keeps nothing of what it carries.
///
/// Scenario: on a schema in memory, a step that serves an item, is work under a hold, keys a fact
/// at a region and states what the fact counts in meets a fault at the point after its rows,
/// before the head moves; then the same step is committed with no fault (§9, clause 2).
///
/// Expected behavior:
/// - the faulted step answers `unavailable`, and the tables of what a step carries hold nothing;
/// - the step committed after lands, and they hold its item, its work, its fact and what it counts
///   in.
#[test]
fn a_step_that_fails_after_its_rows_keeps_nothing_of_what_it_carries() {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();

    let faulted = committed(
        &mut connection,
        &carrying(),
        |_| Ok(()),
        |_| Err(Error::Unavailable),
    );
    let after_the_fault = kept(&connection);
    let after = commit(&mut connection, &carrying());

    assert_eq!(
        (faulted, after_the_fault),
        (Err(Error::Unavailable), Vec::<String>::new())
    );
    assert_eq!(after, Ok(Commit::Landed(at(1))));
    assert_eq!(
        kept(&connection),
        ["served f", "worked h", "begun f", "counted f"]
    );
}
