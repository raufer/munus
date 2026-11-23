// SPDX-License-Identifier: Apache-2.0
//! The reads of a fact in the kit's words, held one by one.

use kernel::shape::ledger::{Id, Name, Space, Time};
use kernel::shape::parties::Principal;
use kernel::shape::seats::Seat;
use serde_json::json;

/// Returns the seat the kit writes as `text`, in the kit's space.
fn seat(text: &str) -> Seat {
    crate::kernel::spell::seat(&json!(text), &Space(Name("kit".to_owned()))).unwrap()
}

/// A set over the addresses of a selection writes what it counted as `[seat, principal]` for each
/// address, in the order of their names.
///
/// Scenario: an open set `set-1` of two copies, at `agent/job/2` and `agent/job/1`, that counted
/// `engine` at `agent/job/2` and then at `agent/job/1`, each address apart (§4.7, §13's
/// `counted`).
///
/// Expected behavior:
/// - its read's `counted` is `[["agent/job/1", "engine"], ["agent/job/2", "engine"]]`.
#[test]
fn a_set_over_a_selection_writes_each_address_it_counted_with_its_principal() {
    use kernel::shape::saying::{Counted, Line, Open, Rest, Set, SetDefault, Tally};
    let engine = || Principal(Name("engine".to_owned()));
    let set = Set::Open(Open {
        id: Id("set-1".to_owned()),
        root: Id("message-1".to_owned()),
        sender: seat("agent/asker"),
        principal: Principal(Name("asker".to_owned())),
        line: Line::All,
        rest: Rest::Cancel,
        default: SetDefault::Stop,
        deadline: Time(100),
        copies: vec![Id("task-1".to_owned()), Id("task-2".to_owned())],
        tally: Tally {
            served: Vec::new(),
            counted: Counted::Addresses(vec![
                (seat("agent/job/2"), engine()),
                (seat("agent/job/1"), engine()),
            ]),
            late: Vec::new(),
        },
    });

    let read = super::set_read(&set);

    assert_eq!(
        read["counted"],
        json!([["agent/job/1", "engine"], ["agent/job/2", "engine"]])
    );
}
