// SPDX-License-Identifier: Apache-2.0
//! The fix of the refusal `no_such_turn`: its words, and what comes of an agent that does what they
//! say in each case the kernel gives the code in, of an `attend` and of a `send` that names its
//! turn. It branches on the refused act's kind alone, since no read shows an agent its turns: what
//! it has at work is left as it was, the turn it has open first of all, which an `attend` of
//! another turn in place of the one refused would end, with tasks nobody was shown; and a `send`
//! made again in no turn opens a task under none, where one in a turn the agent believes open could
//! file it, for good, under a task it was never about. And the words of `turn_ended`, with the cases
//! the plane gives it in, apart from those of `no_such_turn` and `not_holder`.

use kernel::project::{Seen, Thing};
use kernel::saying::task as read;
use kernel::shape::ledger::Id;
use munus_machine::Acted;
use wire::{Open, Reason, Refusal};

use super::super::moved::lands;
use super::super::spoken;
use super::pulls::{at_work, pulled};
use super::{His, assert_in_hand, assert_live, at_one_seat, his, ids, landed, refused_as};
use crate::space::{World, agent, attend, declare, declare_for, register, send, take};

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

/// The message, the causes and the fix of `turn_ended` are these words.
///
/// Scenario: the refusal `turn_ended` as the wire makes it, and its reason. The test below holds
/// that the plane gives it in the cases its causes name, and gives another reason where a turn's
/// registration ended or started again.
///
/// Expected behavior:
/// - its message, its reason's causes and its fix are the texts below, whole.
#[test]
fn the_texts_of_turn_ended_are_these_words() {
    let refusal = Refusal::turn_ended();

    assert_eq!(
        (refusal.message(), Reason::TurnEnded.causes(), refusal.fix()),
        (
            "The act or the pull named a turn that has ended.",
            "The turn stayed open past its time, one hour by default from its first pull; or a pull, or an act made in it such as a `send`, named it after its `attend` ended it.",
            "Open another turn by a pull that names a turn not named before, and name that turn from then on.",
        )
    );
}

/// What became of bo's turn `u`, or of the registration that pulled it, before he names it.
#[derive(Clone, Copy, Debug)]
enum Since {
    /// He attended it.
    Attended,
    /// It stayed open for its hour.
    PastItsHour,
    /// He took his seat again, as a session that starts anew does.
    TakenAgain,
    /// He released his registration.
    Released,
    /// His registration ran out by its term.
    RanOut,
}

/// The space of [`at_work`], where bo's registration is `hold-1` and his turn `u` fetched `task-1`,
/// each act made through the wire, moved on as `since` says; or, for [`Since::RanOut`], which no
/// act of the wire declares, that of [`at_one_seat`] with holds that end 100 after their take.
fn since(place: &str, since: Since) -> World {
    let by_bo = |line: &str| {
        let world = at_work(place);
        lands(&world, "bo", line);
        world
    };
    match since {
        Since::Attended => by_bo(&naming(Act::Attend, "a1", "u")),
        Since::PastItsHour => {
            let world = at_work(place);
            world.at(3_600);
            world
        }
        Since::TakenAgain => {
            by_bo(r#"{"id":"s2","act":"take","as":{"seat":"agent/bo"},"declared":["agent/bo"]}"#)
        }
        Since::Released => by_bo(
            r#"{"id":"b8","act":"release","as":{"seat":"agent/bo"},"declared":[["hold","hold-1"]]}"#,
        ),
        Since::RanOut => {
            let world = at_one_seat(place, declare_for(Some(100)));
            world.at(200);
            world
        }
    }
}

/// What bo's `attend` of `u`, his `send` in it and his pull of `task-1` into it, made in that order
/// through the wire, are each answered: the name of the reason it is refused, by no guard, or
/// `kept` where the pull is kept.
fn answers(world: &World) -> [String; 3] {
    let act = |act: Act, id: &str| match spoken(world, "bo", &naming(act, id, "u")) {
        Ok(Acted::Refused {
            refusal,
            rule: None,
        }) => match refusal.reason() {
            Open::Known(reason) => reason.name().to_owned(),
            Open::Unknown(text) => text.as_str().to_owned(),
        },
        other => format!("{other:?}"),
    };
    let attended = act(Act::Attend, "r1");
    let sent = act(Act::Send, "r2");
    let pull = pulled(world, "u", &["task-1"]).map_or_else(Reason::name, |_| "kept");
    [attended, sent, pull.to_owned()]
}

/// The plane refuses a turn `turn_ended` in the cases its causes name, and a turn whose
/// registration ended or started again by another reason.
///
/// Scenario: bo attends `agent/bo`, with the turn `u` open, which fetched `task-1`, in his hand.
/// In a space of its own for each case of [`Since`], he attended `u`; its hour passed; he took his
/// seat again; he released his registration; or it ran out by its term (§3.3, §4.6, §10). Each
/// act is made through the wire, but in the space where a term is declared, as no form of the
/// wire states one. Then, through the wire, he attends `u`, sends in it, and pulls `task-1` into
/// it.
///
/// Expected behavior:
/// - once attended, the `attend` is refused `no_such_turn`, and the `send` and the pull
///   `turn_ended`;
/// - past its hour, each is refused `turn_ended`;
/// - once he took his seat again, the `attend` and the `send` are refused `no_such_turn`, and the
///   pull is kept, a turn of the new start under the same name;
/// - once his registration was released or ran out, each is refused `not_holder`.
#[test]
fn a_turn_is_refused_turn_ended_in_the_cases_its_causes_name_alone() {
    let cases = [
        (
            Since::Attended,
            ["no_such_turn", "turn_ended", "turn_ended"],
        ),
        (
            Since::PastItsHour,
            ["turn_ended", "turn_ended", "turn_ended"],
        ),
        (Since::TakenAgain, ["no_such_turn", "no_such_turn", "kept"]),
        (Since::Released, ["not_holder", "not_holder", "not_holder"]),
        (Since::RanOut, ["not_holder", "not_holder", "not_holder"]),
    ];

    for (at, (how, expected)) in cases.into_iter().enumerate() {
        let world = since(&format!("followed-turn-ended-{at}"), how);

        let answered = answers(&world);

        assert_eq!(answered, expected, "{how:?}");
    }
}
