// SPDX-License-Identifier: Apache-2.0
//! The round trips of what the kernel reads and writes in the kit's words, as the driver spells
//! them: a seat from its text and back.

use kernel::shape::ledger::{Name, Space};
use kernel::shape::seats::Seat;
use replay::kernel::spell::{seat, text};
use serde_json::json;

/// A seat's text read and written again is the text, and a seat written and read again is the
/// seat, the role up to the first `/` and the point all the rest.
///
/// Scenario: a table of seats as the kit writes them, `<role>/<point>`: `agent/k1`,
/// `review/space`, `edit//a`, whose point is `/a`, and `workflow/run/a`, whose point is `run/a`;
/// each read as a seat of the space `kit`, and written again (§3.1). What varies is the text.
///
/// Expected behavior:
/// - each reads as the seat of that role and point;
/// - each seat is written as its text, and read again as itself.
#[test]
fn a_seat_s_words_read_and_written_again_are_the_same() {
    let space = Space(Name("kit".to_owned()));
    for (written, role, point) in [
        ("agent/k1", "agent", "k1"),
        ("review/space", "review", "space"),
        ("edit//a", "edit", "/a"),
        ("workflow/run/a", "workflow", "run/a"),
    ] {
        let read = seat(&json!(written), &space);
        let wanted = Seat {
            space: space.clone(),
            role: Name(role.to_owned()),
            point: Name(point.to_owned()),
        };

        assert_eq!(read.as_ref(), Some(&wanted), "{written}");
        assert_eq!(text(&wanted), written);
        assert_eq!(
            seat(&json!(text(&wanted)), &space),
            Some(wanted),
            "{written}"
        );
    }
}
