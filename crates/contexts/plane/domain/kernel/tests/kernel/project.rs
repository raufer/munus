// SPDX-License-Identifier: Apache-2.0
//! What a reader sees (§8.3): a stakeholder reads a task, a message, a hold, a seat and its
//! head at the grade of the envelope; any other reader stops as not built.

use munus_kernel::project::{Project, Read, Reader, Seen, Thing};
use munus_kernel::saying::send::{self, Send, Sent};
use munus_kernel::saying::task::Position;
use munus_kernel::shape::ask::{Answers, NotBuilt, kind};
use munus_kernel::shape::ledger::{Digest, Grouped, Id, Measure, Time};
use munus_kernel::shape::parties::{Author, Chain, Credential, Party};
use munus_kernel::shape::seats::Hold;
use munus_kernel::shape::turn::{Item, Served};

use crate::talk::{agent, converse, kinds, name, principal, registration, seat, world};

mod budget;

/// What ana's send of `x` to bo opened.
fn opened() -> send::Opened {
    send::opened(
        &Send {
            to: seat("agent", "bo"),
            content: Digest("x".to_owned()),
            deadline: None,
            budget: Vec::new(),
        },
        Sent {
            act: Id("s1".to_owned()),
            author: Author::Principal {
                principal: principal("ana"),
                seat: seat("agent", "ana"),
                capacity: None,
                chain: Vec::new(),
            },
            sender: seat("agent", "ana"),
            message: Id("message-1".to_owned()),
            task: Id("task-1".to_owned()),
            budgets: Vec::new(),
        },
        Time(0),
    )
}

/// A world in which ana and cy each attend their agent's seat, ana's send to bo opened
/// `message-1` and `task-1`, and bo's head was served it.
fn reading() -> Answers {
    let (ana, cy) = (seat("agent", "ana"), seat("agent", "cy"));
    let opened = opened();
    let mut world = world(&["ana", "cy"], "none", &[]);
    for (who, at) in [("ana", &ana), ("cy", &cy)] {
        world.put::<kind::Chain>(
            (principal(who), at.clone(), None),
            Some(Chain {
                registration: registration(who, at, 2),
                binding: None,
                custody: None,
            }),
        );
    }
    world.put::<kind::Chain>((principal("cy"), ana.clone(), None), None);
    world.put::<kind::Task>(Id("task-1".to_owned()), Some(opened.task));
    world.put::<kind::Task>(Id("task-9".to_owned()), None);
    world.put::<kind::Message>(Id("message-1".to_owned()), Some(opened.message));
    world.put::<kind::Hold>(
        Id("ana's hold".to_owned()),
        Some(Hold::Live(registration("ana", &ana, 2))),
    );
    world.put::<kind::Head>(ana.clone(), vec![opened.served]);
    world.put::<kind::Holders>(ana.clone(), vec![Hold::Live(registration("ana", &ana, 2))]);
    world.put::<kind::Role>(name("agent"), Some(agent()));
    for (measure, count) in [("unattended", 1), ("gated", 0)] {
        world.put::<kind::Measure>(
            (
                Measure {
                    name: name(measure),
                },
                vec![Grouped::Party(Party::Seat(ana.clone()))],
                Time(0),
            ),
            count,
        );
    }
    world
}

/// A read of `thing` by `who`, as its agent's seat.
fn read(who: &str, thing: Thing) -> Read {
    Read {
        reader: Reader {
            credential: Credential(who.to_owned()),
            seat: seat("agent", who),
        },
        of: thing,
    }
}

/// A task's sender sees it, waiting and unattended, in two rounds.
///
/// Scenario: ana, the sender of `task-1`, a stakeholder its envelope names, reads it as
/// `agent/ana` (§8.3).
///
/// Expected behavior:
/// - the rounds are, by kind, `Principal`, then `Chain` and `Task`;
/// - she sees the task whole, its position `waiting`, unattended.
#[test]
fn a_task_s_sender_sees_it_waiting_and_unattended_in_two_rounds() {
    let (seen, rounds) = converse::<Project>(
        &read("ana", Thing::Task(Id("task-1".to_owned()))),
        &reading(),
    );

    assert_eq!(kinds(&rounds), ["Principal", "Chain Task"]);
    assert_eq!(
        seen,
        Ok(Seen::Task {
            task: opened().task,
            position: Position::Waiting,
            unattended: true,
        })
    );
}

/// A stakeholder sees a message, a hold with its token, a seat's counts and its head, and
/// nothing of a thing that does not exist.
///
/// Scenario: ana reads, as `agent/ana`: `message-1`, which she said; her own registration,
/// with its token of revision 2; her seat, at which one task is unattended and none gated;
/// her seat's head, served one task; and `task-9`, which does not exist.
///
/// Expected behavior:
/// - she sees the message whole;
/// - she sees her hold, with her token, the space's generation 1 and the revision 2;
/// - she sees her seat with 1 unattended task, 0 gated, and not vacant;
/// - she sees her head, with `task-1` served as a `task`;
/// - of `task-9` she sees nothing.
#[test]
fn a_stakeholder_sees_a_message_a_hold_a_seat_and_its_head_and_nothing_of_what_is_not() {
    let world = reading();
    let seen = |thing| converse::<Project>(&read("ana", thing), &world).0.unwrap();
    let hold = registration("ana", &seat("agent", "ana"), 2);

    assert_eq!(
        seen(Thing::Message(Id("message-1".to_owned()))),
        Seen::Message(opened().message)
    );
    assert_eq!(
        seen(Thing::Hold(Id("ana's hold".to_owned()))),
        Seen::Hold {
            hold: Hold::Live(hold.clone()),
            tokens: vec![(principal("ana"), hold.token)],
        }
    );
    assert_eq!(
        seen(Thing::Seat(seat("agent", "ana"))),
        Seen::Seat {
            unattended: 1,
            gated: 0,
            vacant: false,
        }
    );
    assert_eq!(
        seen(Thing::Head(seat("agent", "ana"))),
        Seen::Head(vec![Served {
            seat: seat("agent", "bo"),
            word: Item::Task,
            fact: Id("task-1".to_owned()),
        }])
    );
    assert_eq!(seen(Thing::Task(Id("task-9".to_owned()))), Seen::Nothing);
}

/// A reader that does not attend the seat it reads as, that is no stakeholder of what it
/// reads, or that reads a seat other than its own, stops as not built.
///
/// Scenario: a table of reads: cy reads `task-1` as `agent/ana`, which cy does not attend;
/// cy reads `task-1` as `agent/cy`, though the task names ana and bo alone; and cy reads the
/// head of `agent/ana`. What varies is the read.
///
/// Expected behavior:
/// - each stops as not built, in the specification's words, and sees nothing.
#[test]
fn a_reader_that_is_no_stakeholder_of_what_it_reads_stops_as_not_built() {
    let world = reading();
    let mut as_ana = read("cy", Thing::Task(Id("task-1".to_owned())));
    as_ana.reader.seat = seat("agent", "ana");
    let cases = [
        (as_ana, "a reader that does not attend the seat it reads as"),
        (
            read("cy", Thing::Task(Id("task-1".to_owned()))),
            "a reader that is no stakeholder of what it reads",
        ),
        (
            read("cy", Thing::Head(seat("agent", "ana"))),
            "a reader that reads a seat other than its own",
        ),
    ];

    for (read, why) in cases {
        assert_eq!(
            converse::<Project>(&read, &world).0,
            Err(NotBuilt(why)),
            "{why}"
        );
    }
}
