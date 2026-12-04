// SPDX-License-Identifier: Apache-2.0
//! A send through the machine meets the lines its space's setting holds: a task with no parent
//! is never past the line on hops; and an owner's line, once its limit lands, in their place.

use kernel::acts::Stated;
use kernel::acts::rule::{Limited, Rule};
use kernel::shape::ledger::Time;
use kernel::shape::rules::{Bound, Line};
use munus_machine::{Admission, Standing};

use crate::space::{World, agent, declare, lines, name, register, send};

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

/// The owner's limit lands through the machine, and the repeats guard then counts over the
/// owner's window, not the setting's day.
///
/// Scenario: the journey's space, whose `repeats` line counts over a day (§6.7); the owner, with
/// no seat, sets `repeats` to a length of 10; `ana` sends `status?` to `agent/bo` at 0, again at
/// 9, while the first waits unattended, and again at 10 (§6.2: "less than that length before").
///
/// Expected behavior:
/// - the limit lands;
/// - the send at 9 is refused `repeat`, under `repeats`;
/// - the send at 10 lands: the first was recorded no less than 10 seconds before it.
#[test]
fn the_owner_s_limit_lands_and_the_repeats_guard_counts_over_the_owner_s_window() {
    let mut world = World::new("limited", lines());
    let limit = Stated::Rule(Rule::Limit {
        lines: vec![Limited::Line {
            name: name("repeats"),
            line: Line {
                bound: Bound::Length(Time(10)),
            },
        }],
    });
    for (who, stated) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        assert!(
            matches!(world.act(who, None, stated), Ok(Admission::Landed { .. })),
            "{who}'s act did not land"
        );
    }
    let again =
        |world: &mut World| world.act("ana", Some(agent("ana")), send(agent("bo"), "status?"));

    let limited = world.act("owner", None, limit);
    let first = again(&mut world);
    world.at(9);
    let within = again(&mut world);
    world.at(10);
    let past = again(&mut world);

    let code = |came: &Result<Admission, munus_machine::Failed>| match came {
        Ok(Admission::Refused { verdict, .. }) => verdict.act.as_ref().err().map(|refusal| {
            (
                refusal.code.0.clone(),
                refusal.rule.clone().map(|rule| rule.0),
            )
        }),
        Ok(Admission::Landed { .. }) | Err(_) => None,
    };
    assert!(
        matches!(limited, Ok(Admission::Landed { .. })),
        "{limited:?}"
    );
    assert!(matches!(first, Ok(Admission::Landed { .. })), "{first:?}");
    assert_eq!(
        code(&within),
        Some(("repeat".to_owned(), Some("repeats".to_owned())))
    );
    assert!(matches!(past, Ok(Admission::Landed { .. })), "{past:?}");
}
