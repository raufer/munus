// SPDX-License-Identifier: Apache-2.0
//! The scope's owner acting as no seat on a task, and cancelling the root of copies, a message or a
//! set (§1.1, §4.5, §4.7): refused `not_owed` on what another principal sent, and stopped as not
//! built on what it sent itself as one of its seats.

use munus_kernel::acts::{Canceling, Stated, Taking};
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::task;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::ledger::{Id, Time};
use munus_kernel::shape::saying::{ClosingRule, Rest};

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

/// Spaces where `sender` sent `x` to `review/space` in two copies as its agent's seat, one with no
/// line and one under the line `one`, each with the root a cancel of them names: the message, or
/// the set. The owner takes `agent/owner` first, where it is the sender.
fn roots(sender: &str) -> Vec<(World, Canceling)> {
    let review = crate::saying::acts::sets::review();
    let at = seat("agent", sender);
    let mut copied = send(&review, Vec::new());
    copied.copies = 2;
    let lined = crate::saying::acts::sets::lined(&review, 2, ClosingRule::One, Rest::Cancel);
    let mut made = Vec::new();
    for (stated, root) in [
        (Stated::Send(copied), Canceling::Message(id("message-1"))),
        (lined, Canceling::Set(id("set-1"))),
    ] {
        let mut world = World::new(&AGENTS, &AGENTS[..2]);
        if sender == "owner" {
            let take = Take {
                seat: at.clone(),
                incarnation: None,
            };
            world.must("owner", None, Stated::Take(Taking::Seat(take)));
        }
        world.must(sender, Some(at.clone()), stated);
        made.push((world, root));
    }
    made
}

/// The id `text`.
fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// The scope's owner, acting as no seat, cancels the root of copies another principal sent, the
/// message or the set under a line: each is refused `not_owed`, as the reference model refuses
/// it; any other party acting as no seat is refused `not_holder`.
///
/// Scenario: ana and bo bind `review/space`; cy sends `x` there in two copies, in one space with
/// no line and in another under the line `one`. In each, the owner, as no seat, cancels the root:
/// the message `message-1`, or the set `set-1`; and di, as no seat, cancels it too (§1.1, §4.5,
/// §4.7, §8.1).
///
/// Expected behavior:
/// - the owner's cancels are refused `not_owed`, and di's `not_holder`;
/// - nothing is recorded in either space.
#[test]
fn the_scope_s_owner_cancelling_as_no_seat_a_root_another_sent_is_refused_not_owed() {
    for (mut world, root) in roots("cy") {
        let before = world.state.entries.len();

        let owner = world.act("owner", None, Stated::Cancel(root.clone()));
        let stranger = world.act("di", None, Stated::Cancel(root.clone()));

        assert_eq!(
            (owner, stranger),
            (Ok(Err(refusal("not_owed"))), Ok(Err(refusal("not_holder")))),
            "{root:?}"
        );
        assert_eq!(world.state.entries.len(), before, "{root:?}");
    }
}

/// The scope's owner, acting as no seat, cancels the root of copies it sent itself as one of its
/// seats: the reference model admits it as the sender's own cancel; the kernel has not built that
/// act, and stops it as not built rather than refuse it.
///
/// Scenario: ana and bo bind `review/space`; the owner takes `agent/owner` and, as it, sends `x`
/// there in two copies, in one space with no line and in another under the line `one`. In each,
/// the owner, as no seat, cancels the root, the message `message-1` or the set `set-1` (§1.1,
/// §4.5, §4.7).
///
/// Expected behavior:
/// - each cancel stops as not built, naming the owner's cancel of a message or of a set it sent as
///   a seat;
/// - nothing is recorded in either space.
#[test]
fn the_scope_s_owner_cancelling_as_no_seat_a_root_it_sent_stops_as_not_built() {
    let words = [
        "a cancel of a message made as no seat by the scope's owner, who sent it as a seat",
        "a cancel of a set made as no seat by the scope's owner, who sent it as a seat",
    ];
    for ((mut world, root), words) in roots("owner").into_iter().zip(words) {
        let before = world.state.entries.len();

        let came = world.act("owner", None, Stated::Cancel(root.clone()));

        assert_eq!(came, Err(NotBuilt(words)), "{root:?}");
        assert_eq!(world.state.entries.len(), before, "{root:?}");
    }
}
