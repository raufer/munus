// SPDX-License-Identifier: Apache-2.0
//! What the scope's owner reads, as no seat (§1.1, §4.6, §8.3): every task of its scope, at the
//! grade of the envelope, and the head of the `owner` seat; no message, set, hold or turn, which
//! it does not see; and a principal that is not the owner, reading as the owner, sees nothing.

use munus_kernel::project::owner::{NOT_THE_OWNER, OwnerProject, OwnerRead, UNSEEN};
use munus_kernel::project::{Seen, Thing, unseen};
use munus_kernel::saying::task::Position;
use munus_kernel::shape::ask::{Answers, NotBuilt, kind};
use munus_kernel::shape::ledger::{Generation, Id, Meter, Space};
use munus_kernel::shape::parties::{Attributes, Credential};
use munus_kernel::shape::rules::Scope;
use munus_kernel::shape::seats::Seat;
use munus_kernel::shape::task::Task;
use munus_kernel::shape::turn::{Item, Served};

use super::{opened, reading};
use crate::talk::{converse, kinds, name, principal, scope, seat, space};

/// The scope's `owner` seat.
fn owner_seat() -> Seat {
    Seat {
        space: space(),
        role: name("owner"),
        point: space().0,
    }
}

/// What the owner seat's head was served: that `task-1` was set aside.
fn served() -> Vec<Served> {
    vec![Served {
        seat: owner_seat(),
        word: Item::Aside,
        fact: Id("task-1".to_owned()),
    }]
}

/// `task-1` as ana's send opened it, in the scope `scope`.
fn in_scope(scope: Scope) -> Task {
    let mut task = opened().task;
    if let Task::Waiting(waiting) = &mut task {
        waiting.envelope.scope = scope;
    }
    task
}

/// The world in which ana sent bo `task-1`, whose scope's owner is `owner`, and the owner seat's
/// head was served that `task-1` was set aside; `task-2` is a task of another space.
fn owned() -> Answers {
    let mut world = reading();
    world.put::<kind::Principal>(
        Credential("owner".to_owned()),
        (principal("owner"), Attributes::new()),
    );
    world.put::<kind::Owner>(scope(), Some(principal("owner")));
    world.put::<kind::Head>(owner_seat(), served());
    let elsewhere = Scope::Space(Space(name("elsewhere")));
    world.put::<kind::Task>(Id("task-2".to_owned()), Some(in_scope(elsewhere)));
    world.put::<kind::Shown>(Id("task-2".to_owned()), Vec::new());
    world
}

/// A read of `thing` by `who`, as the owner of the space.
fn as_owner(who: &str, thing: Thing) -> OwnerRead {
    OwnerRead {
        credential: Credential(who.to_owned()),
        space: space(),
        of: thing,
    }
}

/// The owner reads the `owner` seat's head, as no seat, in one round.
///
/// Scenario: the scope's owner reads the head of the seat `owner` of its space as the owner (§4.6:
/// `aside` is served to "the scope's `owner` seat, whose head is read as `owner`"; §12: the owner
/// holds that seat).
///
/// Expected behavior:
/// - the one round is, by kind, `Principal`, `Owner` and `Head`;
/// - it sees the head whole: that `task-1` was set aside.
#[test]
fn the_owner_reads_the_owner_seat_s_head_as_no_seat_in_one_round() {
    let (seen, rounds) =
        converse::<OwnerProject>(&as_owner("owner", Thing::Head(owner_seat())), &owned());

    assert_eq!(kinds(&rounds), ["Principal Owner Head"]);
    assert_eq!(seen, Ok(Seen::Head(served())));
}

/// The owner reads every task of its scope at the grade of the envelope, though no party of the
/// task's envelope names it; a task of another scope it does not see.
///
/// Scenario: the scope's owner reads as the owner `task-1`, which ana sent bo;
/// `task-9`, which names nothing; and `task-2`, a task of another space (§8.3, §8.1: the owner may
/// read every task of its scope, at the grade a task's stakeholders always see), in one round.
///
/// Expected behavior:
/// - the one round is, by kind, `Principal`, `Owner`, `Task` and `Shown`: no turn showed it, so
///   no hold is asked after;
/// - it sees `task-1` as its sender does: the task whole, waiting, unattended, shown in no turn;
/// - it sees nothing of `task-9`;
/// - `task-2` stops as a thing the owner does not see, which the projection answers as nothing.
#[test]
fn the_owner_reads_every_task_of_its_scope_at_the_grade_of_the_envelope() {
    let (seen, rounds) = converse::<OwnerProject>(
        &as_owner("owner", Thing::Task(Id("task-1".to_owned()))),
        &owned(),
    );
    let nothing = converse::<OwnerProject>(
        &as_owner("owner", Thing::Task(Id("task-9".to_owned()))),
        &owned(),
    )
    .0;
    let elsewhere = converse::<OwnerProject>(
        &as_owner("owner", Thing::Task(Id("task-2".to_owned()))),
        &owned(),
    )
    .0;

    assert_eq!(kinds(&rounds), ["Principal Owner Task Shown"]);
    assert_eq!(
        seen,
        Ok(Seen::Task {
            task: opened().task,
            position: Position::Waiting,
            unattended: true,
            showings: 0,
        })
    );
    assert_eq!(nothing, Ok(Seen::Nothing));
    assert_eq!(elsewhere, Err(NotBuilt(UNSEEN)));
    assert!(unseen(UNSEEN));
}

/// A principal that is not the scope's owner, reading as the owner, is stopped as one that may not
/// see, whatever it reads.
///
/// Scenario: ana, who is not the scope's owner, reads as the owner the owner seat's head, and
/// `task-1`, which she sent (§8.3).
///
/// Expected behavior:
/// - each stops as a reader as the owner that is not the scope's owner;
/// - that stop is one the projection answers as nothing, so the head's words reach no one else.
#[test]
fn a_principal_that_is_not_the_owner_reading_as_the_owner_sees_nothing() {
    let reads = [
        Thing::Head(owner_seat()),
        Thing::Task(Id("task-1".to_owned())),
    ];

    let stops: Vec<_> = (reads.into_iter())
        .map(|thing| converse::<OwnerProject>(&as_owner("ana", thing), &owned()).0)
        .collect();

    assert_eq!(
        stops,
        [Err(NotBuilt(NOT_THE_OWNER)), Err(NotBuilt(NOT_THE_OWNER))]
    );
    assert!(unseen(NOT_THE_OWNER));
}

/// As no seat the owner sees no message, set, hold or turn; its read of a seat, another seat's
/// head, a budget or a gated act stops as not built.
///
/// Scenario: the scope's owner reads as the owner `message-1`, the set `set-1`, ana's hold and a
/// turn of hers, which §8.3 shows to seats alone; then ana's seat, ana's head, `task-1`'s budget
/// on `money` and a gated act.
///
/// Expected behavior:
/// - each of the first four stops as a thing the owner does not see;
/// - each of the rest stops as not built, naming what this version does not build.
#[test]
fn as_no_seat_the_owner_sees_no_message_set_hold_or_turn() {
    let hold = Id("ana's hold".to_owned());
    let unseen_things = [
        Thing::Message(Id("message-1".to_owned())),
        Thing::Set(Id("set-1".to_owned())),
        Thing::Hold(hold.clone()),
        Thing::Turn(hold, Generation(2), name("u")),
    ];
    let unbuilt = [
        Thing::Seat(seat("agent", "ana")),
        Thing::Head(seat("agent", "ana")),
        Thing::Budget(Id("task-1".to_owned()), Meter(name("money"))),
        Thing::Gated(Id("gated-1".to_owned())),
    ];
    let read = |thing| converse::<OwnerProject>(&as_owner("owner", thing), &owned()).0;

    let unseen_stops: Vec<_> = unseen_things.into_iter().map(read).collect();
    let unbuilt_stops: Vec<_> = unbuilt.into_iter().map(read).collect();

    assert!(
        unseen_stops
            .iter()
            .all(|stop| *stop == Err(NotBuilt(UNSEEN))),
        "{unseen_stops:?}"
    );
    let not_built = |seen: &Result<Seen, NotBuilt>| matches!(seen, Err(NotBuilt(what)) if what.starts_with("a read made as the owner of a seat"));
    assert!(unbuilt_stops.iter().all(not_built), "{unbuilt_stops:?}");
}
