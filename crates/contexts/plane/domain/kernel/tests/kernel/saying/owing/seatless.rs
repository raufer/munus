// SPDX-License-Identifier: Apache-2.0
//! The scope's owner acting as no seat as a task's holder and on an ask (§1.1, §2, §4.5, §4.7): its
//! acts as a task's holder stop as not built, its answer of an ask is refused `not_custodian`, and
//! its addition to one is decided by the set, the members it adds and who asked; any other party
//! acting as no seat is refused `not_holder` first, in a capacity too; and the rounds of each.

use munus_kernel::acts::{Answering, Asking, Canceling, Releasing, Stated, Taking};
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::ask::{Addition, Answer, Member};
use munus_kernel::saying::on::{Refuse, Report};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::ledger::{Id, Time};
use munus_kernel::shape::machine::{Refusal, Values};
use munus_kernel::shape::parties::Capacity;
use munus_kernel::shape::saying::{ClosingRule, Rest};

use super::owner::{ask, id, spoken};
use crate::saying::acts::{AGENTS, one, refusal, send};
use crate::saying::world::{Came, World};
use crate::talk::{kinds, made, name, seat};

/// The words the scope's owner's act as a task's holder made as no seat stops with.
const HELD: NotBuilt = NotBuilt(
    "an act on a task as its holder made as no seat by the scope's owner, which the reference \
     model decides by whether the owner holds the task's seat",
);

/// The acts of a task's holder on `task`: its take, the take of its amendment, a report, a
/// completion report, an answer, a refuse and a release.
fn held(task: &Id) -> Vec<Stated> {
    let report = |completion| {
        Stated::Report(Report {
            task: task.clone(),
            completion,
        })
    };
    vec![
        Stated::Take(Taking::Task(task.clone())),
        Stated::Take(Taking::Amendment(task.clone())),
        report(false),
        report(true),
        Stated::Answer(Answering::Task(task.clone())),
        Stated::Refuse(Refuse {
            task: task.clone(),
            reason: None,
        }),
        Stated::Release(Releasing::Task(task.clone())),
    ]
}

/// An answer of the ask whose set is `set`.
fn answer(set: &str) -> Stated {
    Stated::Answer(Answering::Set(Answer {
        set: id(set),
        kind: name("answer"),
    }))
}

/// An addition of `members` to the ask whose set is `set`.
fn addition(set: &str, members: Vec<Member>) -> Stated {
    Stated::Ask(Asking::Addition(Addition {
        set: id(set),
        members,
    }))
}

/// An addition of `agent/di` to the ask whose set is `set`.
fn di_to(set: &str) -> Stated {
    addition(set, vec![Member::Seat(seat("agent", "di"))])
}

/// A space where cy sent `x` to `to` as `agent/cy`, opening `task-1`; the owner takes `agent/owner`
/// first.
fn to_seat(to: &str) -> World {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let take = Take {
        seat: seat("agent", "owner"),
        incarnation: None,
    };
    world.must("owner", None, Stated::Take(Taking::Seat(take)));
    world.must(
        "cy",
        Some(seat("agent", "cy")),
        Stated::Send(send(&seat("agent", to), Vec::new())),
    );
    world
}

/// What the owner's act and di's came to, each made as no seat, and whether the space recorded
/// nothing.
fn both(world: &mut World, stated: &Stated) -> (Came, Came, bool) {
    let before = world.state.entries.len();
    let owner = world.act("owner", None, stated.clone());
    let stranger = world.act("di", None, stated.clone());
    (owner, stranger, world.state.entries.len() == before)
}

/// The scope's owner, acting as no seat on a task as its holder, stops as not built: the reference
/// model decides it as the holder of the task's seat, refused where the owner holds none and
/// admitted at the owner's own agent's seat, and the kernel reads no hold of the owner's to tell
/// the two apart. Any other party acting as no seat is refused `not_holder`.
///
/// Scenario: ana and bo bind `review/space`; the owner takes `agent/owner`. In one space cy sends
/// `x` to bo, in another to `agent/owner`, opening `task-1`. In each, the owner, as no seat, takes
/// `task-1`, takes its amendment, reports on it, reports it complete, answers it, refuses it and
/// releases it; di, as no seat, does each too (§1.1, §2, §4.4, §4.5).
///
/// Expected behavior:
/// - each of the owner's acts stops as not built, naming an act on a task as its holder;
/// - each of di's is refused `not_holder`;
/// - nothing is recorded.
#[test]
fn the_scope_s_owner_acting_as_no_seat_as_a_task_s_holder_stops_as_not_built() {
    for to in ["bo", "owner"] {
        let mut world = to_seat(to);
        for stated in held(&one()) {
            let came = both(&mut world, &stated);

            assert_eq!(
                came,
                (Err(HELD), Ok(Err(refusal("not_holder"))), true),
                "{to}: {stated:?}"
            );
        }
    }
}

/// A take of the amendment of a task that does not exist, made as no seat, stops as not built,
/// whoever makes it: the reference model takes it as a take of a seat in its author's own name,
/// which the kernel's form of a take of an amendment never is. On a task that exists, any party but
/// the owner is refused `not_holder`.
///
/// Scenario: ana sends `x` to bo, opening `task-1`. The owner and di, each as no seat, take the
/// amendment of `task-9`, which names no task; di takes the amendment of `task-1` (§1.1, §7, §8.1).
///
/// Expected behavior:
/// - the takes of `task-9`'s amendment each stop as not built, naming a take of the amendment of a
///   task that does not exist;
/// - di's take of `task-1`'s amendment is refused `not_holder`;
/// - nothing is recorded.
#[test]
fn a_take_made_as_no_seat_of_the_amendment_of_a_task_that_does_not_exist_stops_as_not_built() {
    let mut world = crate::saying::acts::sent(&seat("agent", "bo"));
    let missing = Stated::Take(Taking::Amendment(id("task-9")));

    let came = both(&mut world, &missing);
    let held = world.act("di", None, Stated::Take(Taking::Amendment(one())));

    let unbuilt = NotBuilt(
        "a take of the amendment of a task that does not exist, made as no seat, which the \
         reference model takes as a take of a seat",
    );
    assert_eq!(came, (Err(unbuilt), Err(unbuilt), true));
    assert_eq!(held, Ok(Err(refusal("not_holder"))));
}

/// Spaces where an ask's set, `set-1`, is open or closed, or holds copies: cy's ask of bo,
/// expecting ana and bo, as `agent/cy`; the same ask canceled by cy; the owner's, as
/// `agent/owner`; and cy's two copies to `review/space` under the line `one`.
fn sets() -> Vec<(&'static str, World)> {
    let canceled = Stated::Cancel(Canceling::Set(id("set-1")));
    let review = crate::saying::acts::sets::review();
    let lined = crate::saying::acts::sets::lined(&review, 2, ClosingRule::One, Rest::Cancel);
    vec![
        ("cy's ask", spoken("cy", vec![ask()])),
        ("cy's ask, closed", spoken("cy", vec![ask(), canceled])),
        ("the owner's ask", spoken("owner", vec![ask()])),
        ("cy's copies", spoken("cy", vec![lined])),
    ]
}

/// The scope's owner, acting as no seat, answers no ask: no seat sees a set, so its answer naming
/// one is refused as an answer of a task it may not read (`not_custodian`), whoever asked, open or
/// closed, a set of copies and an id that names no set alike, as the reference model refuses it.
/// Any other party acting as no seat is refused `not_holder`.
///
/// Scenario: ana and bo bind `review/space`. In one space each, cy asks bo as `agent/cy`, expecting
/// ana and bo; cy asks the same and cancels it; the owner asks the same as `agent/owner`; cy sends
/// `x` to `review/space` in two copies under the line `one`. In each, the owner, as no seat,
/// answers `set-1` and `set-9`, which names no set; di, as no seat, does too (§4.7, §8.1, §8.3).
///
/// Expected behavior:
/// - each of the owner's answers is refused `not_custodian`;
/// - each of di's is refused `not_holder`;
/// - nothing is recorded.
#[test]
fn the_scope_s_owner_answering_an_ask_as_no_seat_is_refused_not_custodian() {
    for (shape, mut world) in sets() {
        for set in ["set-1", "set-9"] {
            let came = both(&mut world, &answer(set));

            assert_eq!(
                came,
                (
                    Ok(Err(refusal("not_custodian"))),
                    Ok(Err(refusal("not_holder"))),
                    true
                ),
                "{shape}: {set}"
            );
        }
    }
}

/// The scope's owner, acting as no seat, adds to an ask another principal made: it is refused
/// `not_owed`, before and after the ask's close, since whose it is comes before whether it is open,
/// as the reference model refuses it. Any other party acting as no seat is refused `not_holder`.
///
/// Scenario: ana and bo bind `review/space`. In one space cy asks bo as `agent/cy`, expecting ana
/// and bo, opening `set-1`; in another cy does the same and cancels it. In each, the owner, as no
/// seat, adds `agent/di` to `set-1`; di, as no seat, does too (§1.1, §4.7, §8.1).
///
/// Expected behavior:
/// - the owner's additions are refused `not_owed`;
/// - di's are refused `not_holder`;
/// - nothing is recorded.
#[test]
fn the_scope_s_owner_adding_as_no_seat_to_an_ask_another_made_is_refused_not_owed() {
    for (shape, mut world) in sets().into_iter().take(2) {
        let came = both(&mut world, &di_to("set-1"));

        assert_eq!(
            came,
            (
                Ok(Err(refusal("not_owed"))),
                Ok(Err(refusal("not_holder"))),
                true
            ),
            "{shape}"
        );
    }
}

/// The scope's owner, acting as no seat, adds to an ask it made itself as one of its seats: the
/// reference model decides it as that asker's addition, admitted while the ask is open and refused
/// `closed` after; the kernel has not built that act, and stops it as not built.
///
/// Scenario: ana and bo bind `review/space`. In one space the owner asks bo as `agent/owner`,
/// expecting ana and bo, opening `set-1`; in another it does the same and cancels it as
/// `agent/owner`. In each, the owner, as no seat, adds `agent/di` to `set-1` (§1.1, §4.7).
///
/// Expected behavior:
/// - each addition stops as not built, naming the owner's addition to an ask it asked as a seat;
/// - nothing is recorded.
#[test]
fn the_scope_s_owner_adding_as_no_seat_to_an_ask_it_made_as_a_seat_stops_as_not_built() {
    let canceled = Stated::Cancel(Canceling::Set(id("set-1")));
    for mut world in [
        spoken("owner", vec![ask()]),
        spoken("owner", vec![ask(), canceled]),
    ] {
        let before = world.state.entries.len();

        let came = world.act("owner", None, di_to("set-1"));

        assert_eq!(
            came,
            Err(NotBuilt(
                "an addition to an ask made as no seat by the scope's owner, who asked it as a seat"
            ))
        );
        assert_eq!(world.state.entries.len(), before);
    }
}

/// The scope's owner's addition to an ask made as no seat looks up what it names before whose the
/// ask is, in the reference model's order: an id that names no set is a lookup that missed
/// (`no_such_fact`), a set of copies has no expected set (`not_an_ask`), and each member it adds is
/// looked up in turn, a name that is no seat `undeclared` with no nearest value and a seat of a
/// role not declared `undeclared` with the nearest declared roles, to another's ask and to its own.
///
/// Scenario: ana and bo bind `review/space`. In one space each, cy asks bo as `agent/cy`; the owner
/// asks the same as `agent/owner`; cy sends `x` to `review/space` in two copies under the line
/// `one`. The owner, as no seat, adds `agent/di` to `set-9` and to the set of copies, and adds to
/// each ask the seat `agnet/x`, whose role is not declared, and the name `di`, which is no seat
/// (§4.7, §6.6, §8.1).
///
/// Expected behavior:
/// - the addition to `set-9` is refused `no_such_fact`, and to the set of copies `not_an_ask`;
/// - each addition of `agnet/x` is refused `undeclared`, naming `agent`, and of `di` `undeclared`,
///   naming nothing, to cy's ask and to the owner's alike;
/// - nothing is recorded.
#[test]
fn the_scope_s_owner_adding_as_no_seat_looks_up_the_set_and_its_members_first() {
    let undeclared = |nearest: &[&str]| -> Came {
        Ok(Err(Refusal {
            values: Values::Nearest(nearest.iter().map(|value| name(value)).collect()),
            ..refusal("undeclared")
        }))
    };
    let mut copies = sets()
        .pop()
        .map(|(_, world)| world)
        .expect("the set of copies");
    let came = [
        copies.act("owner", None, di_to("set-9")),
        copies.act("owner", None, di_to("set-1")),
    ];
    assert_eq!(
        came,
        [
            Ok(Err(refusal("no_such_fact"))),
            Ok(Err(refusal("not_an_ask")))
        ]
    );
    for asker in ["cy", "owner"] {
        let mut world = spoken(asker, vec![ask()]);
        let before = world.state.entries.len();

        let came = [
            world.act(
                "owner",
                None,
                addition("set-1", vec![Member::Seat(seat("agnet", "x"))]),
            ),
            world.act(
                "owner",
                None,
                addition("set-1", vec![Member::Name(name("di"))]),
            ),
        ];

        assert_eq!(came, [undeclared(&["agent"]), undeclared(&[])], "{asker}");
        assert_eq!(world.state.entries.len(), before, "{asker}");
    }
}

/// An act made as no seat in a capacity it names, as a task's holder or on an ask, is refused
/// `not_holder` by any party but the scope's owner, before anything else, as the reference model
/// refuses every act made as no seat by another; the owner's stops as not built, as an act in a
/// capacity does.
///
/// Scenario: ana and bo bind `review/space`; cy sends `x` to bo, opening `task-1`, and in another
/// space asks bo as `agent/cy`, opening `set-1`. The owner and di, each as no seat and naming the
/// capacity of `review/space`, make each act of a task's holder on `task-1`, and answer `set-1` and
/// add `agent/di` to it (§1.1, §2, §8.1).
///
/// Expected behavior:
/// - the owner's acts stop as not built, naming an act in a capacity;
/// - di's are refused `not_holder`;
/// - nothing is recorded.
#[test]
fn an_act_made_as_no_seat_in_a_capacity_is_refused_not_holder_but_by_the_owner() {
    let mut cases: Vec<(World, Stated)> = held(&one())
        .into_iter()
        .map(|stated| (to_seat("bo"), stated))
        .collect();
    cases.push((spoken("cy", vec![ask()]), answer("set-1")));
    cases.push((spoken("cy", vec![ask()]), di_to("set-1")));
    for (mut world, stated) in cases {
        let before = world.state.entries.len();
        let came: Vec<Came> = ["owner", "di"]
            .into_iter()
            .map(|who| {
                let mut act = made(who, None, &format!("in-capacity-{who}"), stated.clone());
                act.capacity = Some(Capacity::Seat(crate::saying::acts::sets::review()));
                world.decided(&act)
            })
            .collect();

        assert_eq!(
            came,
            [
                Err(NotBuilt(
                    "an act in a capacity it names, on a task or a turn"
                )),
                Ok(Err(refusal("not_holder"))),
            ],
            "{stated:?}"
        );
        assert_eq!(world.state.entries.len(), before, "{stated:?}");
    }
}

/// An act made as no seat that the scope's owner's rule decides names the owner in its third round,
/// ahead of what that rule reads of what it names, and nothing more: an amend, the task; an act of a
/// task's holder and an answer of an ask, nothing; a take of an amendment, the task; an addition,
/// the set and the role of each member it adds, and every role's name in a fourth where one is not
/// declared (the kernel's two halves; §1.1, §8.1).
///
/// Scenario: ana and bo bind `review/space`; cy sends `x` to bo, opening `task-1`, and in another
/// space asks bo as `agent/cy`, opening `set-1`. The owner, as no seat, amends `task-1`, makes each
/// act of a task's holder on it, answers `set-1`, adds `agent/di` to it and adds `agnet/x`, and the
/// rounds of each are read.
///
/// Expected behavior:
/// - each asks the principal, then the entry under its id, then the owner with what it reads;
/// - the addition of `agnet/x` asks every role's name in a fourth round, and no act asks more.
#[test]
fn an_act_made_as_no_seat_names_the_owner_and_what_its_rule_reads_alone() {
    let tasked = to_seat("bo");
    let asked = spoken("cy", vec![ask()]);
    let amend = Stated::Amend(Amend {
        task: one(),
        deadline: Time(10),
    });
    let rounds = |world: &World, stated: Stated| kinds(&world.rounds("owner", None, stated));
    let third = |kinds: &str| vec!["Principal".to_owned(), "Entry".to_owned(), kinds.to_owned()];

    let mut holders: Vec<Vec<String>> = held(&one())
        .into_iter()
        .map(|stated| rounds(&tasked, stated))
        .collect();

    let amendment = holders.remove(1);
    assert_eq!(holders, vec![third("Owner"); 6]);
    assert_eq!(amendment, third("Owner Task"));
    assert_eq!(rounds(&tasked, amend), third("Owner Task"));
    assert_eq!(rounds(&asked, answer("set-1")), third("Owner"));
    assert_eq!(rounds(&asked, di_to("set-1")), third("Owner Set Role"));
    let undeclared = addition("set-1", vec![Member::Seat(seat("agnet", "x"))]);
    let mut four = third("Owner Set Role");
    four.push("Roles".to_owned());
    assert_eq!(rounds(&asked, undeclared), four);
}
