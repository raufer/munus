// SPDX-License-Identifier: Apache-2.0
//! The machine speaks the wire for waits: a wait as the wire carries it is held as the kernel's
//! read held open is, and answered in the wire's words: `ended`, `not_ended` at its deadline, or
//! `nothing`, each with what the waiter sees; what a wait is made as, and what stops. Each wait
//! through the wire is held beside the same wait made as the machine's own, on one machine, and
//! the two answers compared.

use std::pin::pin;
use std::task::Poll;

use kernel::project::Thing;
use kernel::saying::task::Position;
use kernel::shape::ledger::Time;
use kernel::shape::task::{By, Ending};
use munus_machine::{Failed, follow};
use wire::Read;

use crate::journey::wait::{Told, act, follows, message, once, poll, reading, sent, task_1, told};
use crate::showing::{id, landed};
use crate::space::{agent, answer, principal, register, take};

/// The wire's read the line `line` carries, written back byte for byte.
fn wire_read(line: &str) -> Read {
    let read: Read = serde_json::from_str(line).unwrap();
    assert_eq!(serde_json::to_string(&read).unwrap(), line);
    read
}

/// The line of what a wait through the wire answered; none while it is held.
fn line(polled: Poll<Result<wire::Waited, Failed>>) -> Option<Result<String, Failed>> {
    match polled {
        Poll::Pending => None,
        Poll::Ready(waited) => Some(waited.map(|waited| {
            let line = serde_json::to_string(&waited).unwrap();
            assert_eq!(serde_json::from_str::<wire::Waited>(&line).unwrap(), waited);
            line
        })),
    }
}

/// Ana's wait on `message-1`, as `agent/ana`, as the wire writes it.
const ON_THE_MESSAGE: &str = r#"{"as":{"seat":"agent/ana"},"of":{"message":"message-1"}}"#;

/// A wait in the wire's words that ends is answered `ended`, with what the waiter sees, when the
/// kernel's wait is.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`, opening `task-1` of `message-1`; the follower
/// runs; ana waits on `message-1` through the wire, as `{"seat":"agent/ana"}`, and as the
/// machine's own wait, each with no length stated; bo takes `task-1`, then answers it, the
/// follower polled after each.
///
/// Expected behavior:
/// - both are held after they begin and after the take;
/// - after the answer, the wire's is answered
///   `{"waited":"ended","seen":[{"task":{"position":"closed","ending":"completed","detail":"answer","unattended":false}}]}`,
///   and the kernel's ended: `task-1` closed, ended `completed` by `answer`.
#[test]
fn a_wait_in_the_wire_s_words_that_ends_is_answered_ended() {
    let (_world, machine, bells) = sent("spoken wait ends", None);
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let (read, kernel_read) = (wire_read(ON_THE_MESSAGE), reading("ana", message()));
    let (wire_ana, ana) = (super::who("ana"), principal("ana"));
    let mut wired = pin!(machine.waited(&wire_ana, &read, None));
    let mut in_process = pin!(machine.wait(&ana, &kernel_read, None));

    let begun = (line(poll(wired.as_mut())), told(poll(in_process.as_mut())));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    follows(follower.as_mut());
    let after_the_take = (line(poll(wired.as_mut())), told(poll(in_process.as_mut())));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "answer",
        answer("task-1"),
    ));
    follows(follower.as_mut());
    let after_the_answer = (line(poll(wired.as_mut())), told(poll(in_process.as_mut())));

    assert_eq!(begun, (None, Told::Held));
    assert_eq!(after_the_take, (None, Told::Held));
    assert_eq!(
        after_the_answer,
        (
            Some(Ok(r#"{"waited":"ended","seen":[{"task":{"position":"closed","ending":"completed","detail":"answer","unattended":false}}]}"#.to_owned())),
            Told::Ended(vec![task_1(Position::Closed, Some(Ending::Completed(By::Answer)))])
        )
    );
}

/// A wait in the wire's words whose deadline passes first is answered `not_ended`, with what the
/// waiter sees as it stands, when the kernel's wait is, and not before.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`; the follower runs; at 0 ana waits on
/// `message-1` through the wire and as the machine's own wait, each for 30 seconds; the clock
/// moves to 30, then to 31, the second past them, the follower polled after each.
///
/// Expected behavior:
/// - both are held at 0 and at 30;
/// - at 31 the wire's is answered
///   `{"waited":"not_ended","seen":[{"task":{"position":"waiting","unattended":true}}]}`, and the
///   kernel's not ended: `task-1` waiting.
#[test]
fn a_wait_in_the_wire_s_words_past_its_deadline_is_answered_not_ended() {
    let (world, machine, bells) = sent("spoken wait not ended", None);
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let (read, kernel_read) = (wire_read(ON_THE_MESSAGE), reading("ana", message()));
    let (wire_ana, ana) = (super::who("ana"), principal("ana"));
    let mut wired = pin!(machine.waited(&wire_ana, &read, Some(30)));
    let mut in_process = pin!(machine.wait(&ana, &kernel_read, Some(Time(30))));

    let begun = (line(poll(wired.as_mut())), told(poll(in_process.as_mut())));
    world.at(30);
    follows(follower.as_mut());
    let before = (line(poll(wired.as_mut())), told(poll(in_process.as_mut())));
    world.at(31);
    follows(follower.as_mut());
    let at_its_deadline = (line(poll(wired.as_mut())), told(poll(in_process.as_mut())));

    assert_eq!((begun, before), ((None, Told::Held), (None, Told::Held)));
    assert_eq!(
        at_its_deadline,
        (
            Some(Ok(r#"{"waited":"not_ended","seen":[{"task":{"position":"waiting","unattended":true}}]}"#.to_owned())),
            Told::NotEnded(vec![task_1(Position::Waiting, None)])
        )
    );
}

/// A wait in the wire's words on what its waiter sees nothing of is answered `nothing` at once, as
/// the kernel's wait is.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`; `cy` takes the seat `agent/cy`; no follower
/// runs. Through the wire and as the machine's own wait, each polled once: `cy`, as `agent/cy`,
/// waits on `message-1`, on `task-1`, and on `task-9`, which names nothing; ana, as `agent/ana`,
/// on `task-9`.
///
/// Expected behavior:
/// - each wire wait is answered at its first poll `{"waited":"nothing","seen":[]}`;
/// - each kernel wait is answered nothing at its first poll.
#[test]
fn a_wait_in_the_wire_s_words_on_nothing_it_sees_is_answered_nothing_at_once() {
    let (_world, machine, _bells) = sent("spoken wait nothing", None);
    landed(act(&machine, "cy", None, "cy's seat", register("cy")));
    let cases = [
        (
            "cy",
            r#"{"as":{"seat":"agent/cy"},"of":{"message":"message-1"}}"#,
            message(),
        ),
        (
            "cy",
            r#"{"as":{"seat":"agent/cy"},"of":{"task":"task-1"}}"#,
            Thing::Task(id("task-1")),
        ),
        (
            "cy",
            r#"{"as":{"seat":"agent/cy"},"of":{"task":"task-9"}}"#,
            Thing::Task(id("task-9")),
        ),
        (
            "ana",
            r#"{"as":{"seat":"agent/ana"},"of":{"task":"task-9"}}"#,
            Thing::Task(id("task-9")),
        ),
    ];

    let answers: Vec<_> = (cases.into_iter())
        .map(|(who, line_of, thing)| {
            let wired = line(once(machine.waited(
                &super::who(who),
                &wire_read(line_of),
                None,
            )));
            let in_process = told(once(machine.wait(
                &principal(who),
                &reading(who, thing),
                None,
            )));
            (wired, in_process)
        })
        .collect();

    let nothing = || {
        (
            Some(Ok(r#"{"waited":"nothing","seen":[]}"#.to_owned())),
            Told::Nothing,
        )
    };
    assert_eq!(answers, [nothing(), nothing(), nothing(), nothing()]);
}

/// A wait is made as a seat, and one on a set, on a seat, or made as the owner stops as not built,
/// at once.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`. Through the wire, each polled once: ana
/// waits on `message-1` made as `"owner"`; on the set `set-1` and on the seat `agent/ana`, as
/// `{"seat":"agent/ana"}`; the last also as the machine's own wait.
///
/// Expected behavior:
/// - made as the owner, it stops as not built: the kernel's projection reads as a seat;
/// - on a set, it stops as not built, saying the wire's `Seen` names no set;
/// - on a seat, it stops as not built as the kernel's wait does, in the same words.
#[test]
fn a_wait_is_made_as_a_seat_and_one_of_a_set_or_a_seat_stops() {
    let (_world, machine, _bells) = sent("spoken wait stops", None);
    let ana = super::who("ana");

    let owner = line(once(machine.waited(
        &ana,
        &wire_read(r#"{"as":"owner","of":{"message":"message-1"}}"#),
        None,
    )));
    let of_a_set = line(once(machine.waited(
        &ana,
        &wire_read(r#"{"as":{"seat":"agent/ana"},"of":{"set":"set-1"}}"#),
        None,
    )));
    let at_a_seat_s_counts = line(once(machine.waited(
        &ana,
        &wire_read(r#"{"as":{"seat":"agent/ana"},"of":{"seat":"agent/ana"}}"#),
        None,
    )));
    let in_process = told(once(machine.wait(
        &principal("ana"),
        &reading("ana", Thing::Seat(agent("ana"))),
        None,
    )));

    let not_built = |what: &str| Some(Err(Failed::NotBuilt(what.to_owned())));
    assert_eq!(
        owner,
        not_built(
            "the kernel's projection reads as a seat (§8.3), and a read made as the owner holds none"
        )
    );
    assert_eq!(
        of_a_set,
        not_built("a wait on a set: the wire's `Seen` names no set in this version")
    );
    let Told::Failed(Failed::NotBuilt(words)) = in_process else {
        panic!("the kernel's wait on a seat came to {in_process:?}");
    };
    assert_eq!(at_a_seat_s_counts, not_built(&words));
}
