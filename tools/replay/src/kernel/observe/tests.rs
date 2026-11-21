// SPDX-License-Identifier: Apache-2.0
//! How an entry's author is written in the kit's words.

use kernel::shape::ledger::{Id, Name, Space};
use kernel::shape::parties::{Author, Capacity, Principal};
use kernel::shape::seats::Seat;
use serde_json::json;

use super::author;

/// Returns the seat of `role` at `point`, in the kit's space.
fn seat(role: &str, point: &str) -> Seat {
    Seat {
        space: Space(Name("kit".to_owned())),
        role: Name(role.to_owned()),
        point: Name(point.to_owned()),
    }
}

/// An author's capacity is written as it was named: a hold or a grant by its id, a seat as
/// `<role>/<point>`.
///
/// Scenario: bo, acting as `agent/bo`, in four capacities: none; the hold `hold-5`; the seat
/// `team/x`; and the grant `grant-1` (§1.1, §2).
///
/// Expected behavior:
/// - each is written with bo as its principal and `agent/bo` as its seat;
/// - its capacity is `null`, `hold-5`, `team/x` and `grant-1`.
#[test]
fn an_author_s_capacity_is_written_as_it_was_named() {
    let by = |capacity: Option<Capacity>| {
        author(&Author::Principal {
            principal: Principal(Name("bo".to_owned())),
            seat: seat("agent", "bo"),
            capacity,
            chain: Vec::new(),
        })
    };
    let written = |capacity| json!({"principal": "bo", "seat": "agent/bo", "capacity": capacity});

    assert_eq!(by(None), written(json!(null)));
    assert_eq!(
        by(Some(Capacity::Hold(Id("hold-5".to_owned())))),
        written(json!("hold-5"))
    );
    assert_eq!(
        by(Some(Capacity::Seat(seat("team", "x")))),
        written(json!("team/x"))
    );
    assert_eq!(
        by(Some(Capacity::Grant(Id("grant-1".to_owned())))),
        written(json!("grant-1"))
    );
}
