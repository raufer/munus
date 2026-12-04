// SPDX-License-Identifier: Apache-2.0
//! A send through the machine meets the lines its space's setting holds: a task with no parent
//! is never past the line on hops.

use kernel::shape::rules::{Bound, Line};
use munus_machine::{Admission, Standing};

use crate::space::{World, agent, declare, name, register, send};

/// A send under no turn passes the line on hops, at a line of 1.
///
/// Scenario: a space whose setting holds the line on hops at 1 alone (§6.7); through the machine,
/// the owner declares `agent`, bo and ana take their seats, and ana sends `x` to `agent/bo` under
/// no turn, which opens a task with no parent (§10).
///
/// Expected behavior:
/// - each act before the send lands;
/// - ana's send lands: a task with no parent is never past the line.
#[test]
fn a_send_under_no_turn_passes_the_line_on_hops() {
    let mut world = World::new(
        "hops",
        vec![Standing {
            guard: name("hops"),
            line: Line {
                bound: Bound::Count(1),
            },
        }],
    );
    let before: Vec<_> = [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ]
    .into_iter()
    .map(|(who, stated)| world.act(who, None, stated))
    .collect();

    let sent = world.act("ana", Some(agent("ana")), send(agent("bo"), "x"));

    assert!(
        before
            .iter()
            .all(|landed| matches!(landed, Ok(Admission::Landed { .. }))),
        "{before:?}"
    );
    assert!(matches!(sent, Ok(Admission::Landed { .. })), "{sent:?}");
}
