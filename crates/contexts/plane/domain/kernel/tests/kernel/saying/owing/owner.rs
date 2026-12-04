// SPDX-License-Identifier: Apache-2.0
//! The scope's owner acting as no seat on a task (§1.1, §4.5): refused `not_owed` on a task another
//! principal sent, and stopped as not built on one it sent itself as one of its seats.

use munus_kernel::acts::{Canceling, Stated, Taking};
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::task;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::ledger::Time;

use crate::saying::acts::{AGENTS, one, refusal, send, sent};
use crate::saying::world::World;
use crate::talk::seat;

/// The scope's owner, acting as no seat, on a task another principal sent: its cancel and its
/// amend are refused `not_owed`; any other party acting as no seat is refused `not_holder`.
///
/// Scenario: ana sends `x` to bo, opening `task-1` (§1.1, §4.5, §8.1; the text's table of the
/// places that read two ways: "the scope's owner's `cancel` of a task | refused `not_owed`"). The
/// owner, as no seat, cancels `task-1` and amends it; cy, as no seat, cancels it.
///
/// Expected behavior:
/// - the owner's cancel and amend are refused `not_owed`;
/// - cy's cancel is refused `not_holder`;
/// - `task-1` stays waiting.
#[test]
fn the_scope_s_owner_acting_as_no_seat_is_refused_not_owed() {
    let mut world = sent(&seat("agent", "bo"));

    let canceled = world.act("owner", None, Stated::Cancel(Canceling::Task(one())));
    let amended = world.act(
        "owner",
        None,
        Stated::Amend(Amend {
            task: one(),
            deadline: Time(10),
        }),
    );
    let stranger = world.act("cy", None, Stated::Cancel(Canceling::Task(one())));

    assert_eq!(
        (canceled, amended, stranger),
        (
            Ok(Err(refusal("not_owed"))),
            Ok(Err(refusal("not_owed"))),
            Ok(Err(refusal("not_holder"))),
        )
    );
    assert_eq!(
        world.task(&one()).map(task::position),
        Some(task::Position::Waiting)
    );
}

/// The scope's owner, acting as no seat, on a task it sent itself as one of its seats, is no
/// stranger to it: the reference model decides its cancel and its amend as the sender's own acts,
/// and admits them. The kernel has not built that act, and stops it as not built rather than
/// refuse it `not_owed`.
///
/// Scenario: the owner takes `agent/owner` and, as it, sends `x` to bo, opening `task-1`; then, as
/// no seat, cancels `task-1` and amends its deadline (§1.1, §4.5, §7).
///
/// Expected behavior:
/// - the cancel and the amend each stop as not built, naming the owner's act on a task it sent as
///   a seat;
/// - `task-1` stays waiting.
#[test]
fn the_scope_s_owner_acting_as_no_seat_on_a_task_it_sent_stops_as_not_built() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let take = Take {
        seat: seat("agent", "owner"),
        incarnation: None,
    };
    world.must("owner", None, Stated::Take(Taking::Seat(take)));
    world.must(
        "owner",
        Some(seat("agent", "owner")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );

    let canceled = world.act("owner", None, Stated::Cancel(Canceling::Task(one())));
    let amended = world.act(
        "owner",
        None,
        Stated::Amend(Amend {
            task: one(),
            deadline: Time(10),
        }),
    );

    let unbuilt =
        NotBuilt("an act on a task made as no seat by the scope's owner, who sent it as a seat");
    assert_eq!((canceled, amended), (Err(unbuilt), Err(unbuilt)));
    assert_eq!(
        world.task(&one()).map(task::position),
        Some(task::Position::Waiting)
    );
}
