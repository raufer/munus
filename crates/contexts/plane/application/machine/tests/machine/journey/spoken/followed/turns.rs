// SPDX-License-Identifier: Apache-2.0
//! The fix of the refusal `no_such_turn`: its words, and what comes of an agent that does what they
//! say in each case the kernel gives the code in, of an `attend` and of a `send` that names its
//! turn. It branches on the refused act's kind alone, since no read shows an agent its turns: what
//! it has at work is left as it was, the turn it has open first of all, which an `attend` of
//! another turn in place of the one refused would end, with tasks nobody was shown; and a `send`
//! made again in no turn opens a task under none, where one in a turn the agent believes open could
//! file it, for good, under a task it was never about. So too the fix of `turn_ended`, with the
//! cases the plane gives it in, in `turns/ended.rs`.

mod ended;

use kernel::project::{Seen, Thing};
use kernel::saying::task as read;
use kernel::shape::ledger::Id;
use munus_machine::Acted;
use wire::{Reason, Refusal};

use super::super::spoken;
use super::{His, assert_in_hand, assert_live, at_one_seat, his, ids, landed, refused_as};
use crate::space::{World, agent, attend, declare, register, send, take};

/// The message, the causes and the fix of `no_such_turn` are these words.
///
/// Scenario: the refusal `no_such_turn` as the wire makes it, and its reason. The tests below do
/// what the fix says, so a change to its words is a change to what those tests must do.
///
/// Expected behavior:
/// - its message, its reason's causes and its fix are the texts below, whole.
#[test]
fn the_texts_of_no_such_turn_are_these_words() {
    let refusal = Refusal::no_such_turn();

    assert_eq!(
        (
            refusal.message(),
            Reason::NoSuchTurn.causes(),
            refusal.fix()
        ),
        (
            "The act names a turn that the principal has not pulled, as the seat the act is made as, since it last took that seat, or that it has already attended.",
            "The turn was attended before, under another act's id; the seat was taken again since the pull, as by a session that started anew, which ends every turn open there; the turn was pulled as another seat, or by another principal; its pull was never made, or was refused; or its name was mistyped.",
            "Give an `attend` up. Make a `send` again, under a new id, with `turn` stated as `none`.",
        )
    );
}

/// The acts that name a turn, as the wire carries them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    /// An `attend`, which ends it.
    Attend,
    /// A `send`, made in it.
    Send,
}

/// The line of bo's act as `agent/bo`, under the id `id`, that names the turn `turn`: his `attend`
/// of it, or his `send` to `agent/cy` in it.
fn naming(act: Act, id: &str, turn: &str) -> String {
    match act {
        Act::Attend => format!(
            r#"{{"id":"{id}","act":"attend","as":{{"seat":"agent/bo"}},"declared":["{turn}"]}}"#
        ),
        Act::Send => format!(
            r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/bo"}},"declared":["agent/cy",["turn","{turn}"]],"content":"hi"}}"#
        ),
    }
}

/// Does what the fix says, as bo, whose `act` under the id `r1` was refused: he gives an `attend`
/// up, and makes a `send` again under the id `r2`, with `turn` stated as `none`, which lands.
/// Returns the entries the ledger gains by it, and the task the `send` opened, where it opened one.
fn follow(world: &World, act: Act) -> (Vec<String>, Option<String>) {
    match act {
        Act::Attend => (Vec::new(), None),
        Act::Send => {
            let again = spoken(world, "bo", &naming(act, "r2", "none"));
            let Ok(Acted::Receipt(receipt)) = again else {
                panic!("the send made again did not land: {again:?}");
            };
            let mut opened = (receipt.opened.iter()).map(|fact| fact.fact.as_str().to_owned());
            (vec!["r2".to_owned()], opened.next_back())
        }
    }
}

/// Holds that `task`, which bo's `send` opened, has no parent and was sent under no turn (§10): it
/// was filed under no task.
fn assert_under_none(world: &World, task: Option<&str>, case: &str) {
    let Some(task) = task else {
        return;
    };
    let seen = world.read("bo", agent("bo"), Thing::Task(Id(task.to_owned())));
    let Ok(Seen::Task { task: found, .. }) = seen else {
        panic!("{case}: bo reads {seen:?} of {task}");
    };
    let under = (
        &read::envelope(&found).source.parent,
        &read::history(&found).turn,
    );
    assert_eq!(under, (&None, &None), "{case}: {task}");
}

/// Makes bo pull into the turn `turn`, as and at `agent/<point>`, the task `task`, which he has
/// taken there.
fn pull(world: &World, point: &str, turn: &str, task: &str) {
    let pulled = world.pull("bo", agent(point), turn, &[task]).unwrap();
    assert!(pulled.kept.is_ok(), "{pulled:?}");
}

/// How bo came to name a turn that he may not, with a turn of his open.
#[derive(Clone, Copy, Debug)]
enum Named {
    /// He attended `u`, then pulled `task-3`, which ana sent him, into `v`.
    Attended,
    /// He took his seat again, and pulled `task-1`, in his hand still, into `v`.
    TakenAgain,
    /// He attends `agent/di` too, where he pulled `task-3` into `d`.
    AsAnother,
    /// He mistyped `u`.
    Mistyped,
}

/// The space of [`at_one_seat`], moved on as `named` says, with the turn bo names, and the one he
/// has open as `agent/bo`.
fn named(place: &str, named: Named) -> (World, [&'static str; 2]) {
    let mut world = at_one_seat(place, declare());
    match named {
        Named::Attended => {
            landed(
                &mut world,
                vec![
                    ("bo", true, attend("u")),
                    ("ana", true, send(agent("bo"), "three")),
                    ("bo", true, take("task-3")),
                ],
            );
            pull(&world, "bo", "v", "task-3");
            (world, ["u", "v"])
        }
        Named::TakenAgain => {
            landed(&mut world, vec![("bo", false, register("bo"))]);
            pull(&world, "bo", "v", "task-1");
            (world, ["u", "v"])
        }
        Named::AsAnother => {
            landed(
                &mut world,
                vec![
                    ("bo", false, register("di")),
                    ("ana", true, send(agent("di"), "three")),
                ],
            );
            let taken = world.act("bo", Some(agent("di")), take("task-3"));
            assert!(taken.is_ok(), "{taken:?}");
            pull(&world, "di", "d", "task-3");
            (world, ["d", "u"])
        }
        Named::Mistyped => (world, ["uu", "u"]),
    }
}

/// An agent with a turn open, refused `no_such_turn`, does what the fix says and keeps it open.
///
/// Scenario: bo is at work at `agent/bo`, with a turn open that fetched a task in his hand, and
/// makes an act that names another turn, in a space of its own for each way he may have come to,
/// of [`Named`], and for an `attend` and a `send`: one he attended before, for the `attend` alone,
/// since a `send` in it is refused `turn_ended`; one pulled before he took his seat again; one he
/// pulled as `agent/di`, another seat of his; and one he mistyped (§4.6, §10). He does what the fix
/// says.
///
/// Expected behavior:
/// - the act is refused `no_such_turn`, by no guard;
/// - the ledger gains nothing for an `attend`, and the `send` alone for a `send`, which lands under
///   its new id;
/// - the task that `send` opens has no parent and no turn, though bo has a turn open that fetched
///   a task: it is filed under none;
/// - his registration, his turn, still open, and `task-1` read as they did before;
/// - he attends that turn, which ends then.
#[test]
fn an_agent_that_named_no_turn_of_its_own_does_what_the_fix_says_and_keeps_its_turn_open() {
    let cases = [
        (Named::Attended, Act::Attend),
        (Named::TakenAgain, Act::Attend),
        (Named::TakenAgain, Act::Send),
        (Named::AsAnother, Act::Attend),
        (Named::AsAnother, Act::Send),
        (Named::Mistyped, Act::Attend),
        (Named::Mistyped, Act::Send),
    ];

    for (at, (how, act)) in cases.into_iter().enumerate() {
        let case = format!("{how:?}, {act:?}");
        let (mut world, [turn, open]) = named(&format!("followed-turns-{at}"), how);
        let had = his(&world, "hold-2", open, None);
        let mut recorded = ids(&world);
        let line = naming(act, "r1", turn);

        refused_as(&world, "bo", &line, Refusal::no_such_turn());
        let (gained, opened) = follow(&world, act);

        recorded.extend(gained);
        assert_eq!(ids(&world), recorded, "{case}");
        assert_under_none(&world, opened.as_deref(), &case);
        let has = his(&world, "hold-2", open, None);
        assert!(is_open(&has), "{case}: {:?}", has.turn);
        assert_eq!(has, had, "{case}");
        landed(&mut world, vec![("bo", true, attend(open))]);
        assert!(!is_open(&his(&world, "hold-2", open, None)), "{case}");
    }
}

/// Returns whether the turn read is open.
fn is_open(his: &His) -> bool {
    matches!(his.turn, Seen::Turn { open: true, .. })
}

/// An agent with no turn open, refused `no_such_turn`, does what the fix says: its `send` lands in no
/// turn.
///
/// Scenario: bo, at work at `agent/bo` with the turn `u` open and `task-1` in hand, took his seat
/// again, as a session that starts anew does: that turn ended, and he has pulled nothing since
/// (§3.3, §10). In a space of its own each, he makes an `attend` of `u`, and a `send` in it, and does
/// what the fix says.
///
/// Expected behavior:
/// - each is refused `no_such_turn`, by no guard;
/// - the `attend` is given up, and the ledger gains nothing; the `send` lands under its new id,
///   and the ledger gains it alone;
/// - the task that `send` opens has no parent and no turn;
/// - his registration, live, and `task-1` read as they did before, and `task-1` is in his hand.
#[test]
fn an_agent_with_no_turn_open_does_what_the_fix_says_and_its_send_lands_in_none() {
    for act in [Act::Attend, Act::Send] {
        let mut world = at_one_seat(&format!("followed-no-turn-{act:?}"), declare());
        landed(&mut world, vec![("bo", false, register("bo"))]);
        let read = |thing: Thing| world.read("bo", agent("bo"), thing).unwrap();
        let reads = || {
            [
                read(Thing::Hold(Id("hold-2".to_owned()))),
                read(Thing::Task(Id("task-1".to_owned()))),
            ]
        };
        let had = reads();
        let mut recorded = ids(&world);
        let line = naming(act, "r1", "u");

        refused_as(&world, "bo", &line, Refusal::no_such_turn());
        let (gained, opened) = follow(&world, act);

        recorded.extend(gained);
        assert_eq!(ids(&world), recorded, "{act:?}");
        assert_under_none(&world, opened.as_deref(), &format!("{act:?}"));
        assert_eq!(reads(), had, "{act:?}");
        assert_live(&world, "bo", "bo", "hold-2");
        assert_in_hand(&world, "task-1", &line);
    }
}
