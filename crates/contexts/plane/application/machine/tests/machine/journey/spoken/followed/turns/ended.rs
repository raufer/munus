// SPDX-License-Identifier: Apache-2.0
//! The refusal `turn_ended`: its words, the cases the plane gives it in, apart from those of
//! `no_such_turn` and `not_holder`, and what comes of an agent that does what its fix says. The fix
//! branches on the refused act's kind alone, as `no_such_turn`'s does: an `attend` and a pull are
//! given up, since the turn has ended, what it fetched stays in hand, and a pull made again in a new
//! turn would open one that nothing attends, which ends unfinished at its hour and counts a showing
//! of each task it fetched; a `send` is made again in no turn, so it never lands under a task that a
//! turn fetched, and needs no task in hand. Once the turn has ended, the duty a pull's `tasks`
//! states before an `attend` is met, and a long session goes on to its next turn.

use kernel::shape::turn::Turn;
use munus_machine::{Acted, Failed};
use store_suite::Point as Lost;
use wire::{Open, Reason, Refusal};

use super::super::super::moved::{acting, lands, position};
use super::super::super::signals::{showing, signalled};
use super::super::super::spoken;
use super::super::pulls::{at_work, line, pulled, turns_of};
use super::super::{assert_in_hand, assert_live, at_one_seat, ids, refused_as};
use super::{Act, assert_under_none, follow, naming};
use crate::space::{World, declare_for};

/// The message, the causes and the fix of `turn_ended` are these words.
///
/// Scenario: the refusal `turn_ended` as the wire makes it, and its reason. The tests below hold
/// that the plane gives it in the cases its causes name, and do what its fix says, so a change to
/// its words is a change to what those tests must do.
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
            "Give an `attend` or a pull up. Make a `send` again, under a new id, with `turn` stated as `none`.",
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

/// What bo makes, naming the turn `u`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Making {
    /// An `attend` of it, under the id `r1`.
    Attend,
    /// A `send` in it to `agent/cy`, under the id `r1`.
    Send,
    /// A pull of `task-1` into it.
    Pull,
}

/// Makes bo's `making` through the wire, which the plane refuses `turn_ended`, by no guard.
fn refused(world: &World, making: Making) {
    match making {
        Making::Attend => refused_as(
            world,
            "bo",
            &naming(Act::Attend, "r1", "u"),
            Refusal::turn_ended(),
        ),
        Making::Send => refused_as(
            world,
            "bo",
            &naming(Act::Send, "r1", "u"),
            Refusal::turn_ended(),
        ),
        Making::Pull => assert_eq!(pulled(world, "u", &["task-1"]), Err(Reason::TurnEnded)),
    }
}

/// Does what the fix says, as bo, whose `making` was refused: he gives an `attend` or a pull up,
/// and makes a `send` again under the id `r2`, with `turn` stated as `none` ([`follow`]). Returns
/// the entries the ledger gains, and the task the `send` opened.
fn does(world: &World, making: Making) -> (Vec<String>, Option<String>) {
    match making {
        Making::Attend | Making::Pull => (Vec::new(), None),
        Making::Send => follow(world, Act::Send),
    }
}

/// The two tasks bo has in hand.
const BOTH: [&str; 2] = ["task-1", "task-2"];

/// The positions of `task-1` and `task-2` as ana, who sent them, reads them.
fn positions(world: &World) -> [String; 2] {
    BOTH.map(|task| position(world, task))
}

/// An agent at work, refused `turn_ended`, does what the fix says for the act it made, and keeps
/// all it has; its `send` lands under no task, though a turn of its has fetched one.
///
/// Scenario: through the wire, bo is at work at `agent/bo`, with `task-1` and `task-2` in hand, and
/// his turn `u` fetched `task-1`. In a space of its own each time, `u` has ended: he attended it,
/// or its hour passed (§4.6); and he names it, in an `attend`, a `send` or a pull of `task-1`; in
/// two of them after he opened the turn `w` by a pull of `task-2`, which is open when he sends.
/// Each is refused, and he does what the fix says for the act he made.
///
/// Expected behavior:
/// - each is refused `turn_ended`, by no guard;
/// - the ledger gains nothing for an `attend` or a pull, and the `send` alone for a `send`, which
///   lands under its new id;
/// - the task that `send` opens has no parent and no turn, `w` open or not: it is filed under no
///   task, never under `task-2`;
/// - no turn fetches either task but those that had;
/// - his registration is live, both tasks read as they did, and `task-2` is in his hand.
#[test]
fn an_agent_refused_turn_ended_does_what_the_fix_says_and_keeps_all_it_has() {
    let cases = [
        (Since::Attended, Making::Send, false),
        (Since::Attended, Making::Send, true),
        (Since::Attended, Making::Pull, false),
        (Since::PastItsHour, Making::Attend, false),
        (Since::PastItsHour, Making::Send, false),
        (Since::PastItsHour, Making::Send, true),
        (Since::PastItsHour, Making::Pull, false),
    ];

    for (at, (how, making, in_w)) in cases.into_iter().enumerate() {
        let case = format!("{how:?}, {making:?}, `w` open: {in_w}");
        let world = since(&format!("followed-ended-{at}"), how);
        if in_w {
            assert!(pulled(&world, "w", &["task-2"]).is_ok(), "{case}");
        }
        let had = positions(&world);
        let fetched = BOTH.map(|task| turns_of(&world, task));
        let mut recorded = ids(&world);

        refused(&world, making);
        let (gained, opened) = does(&world, making);

        recorded.extend(gained);
        assert_eq!(ids(&world), recorded, "{case}");
        assert_under_none(&world, opened.as_deref(), &case);
        assert_eq!(BOTH.map(|task| turns_of(&world, task)), fetched, "{case}");
        assert_live(&world, "bo", "bo", "hold-1");
        assert_eq!(positions(&world), had, "{case}");
        assert_in_hand(&world, "task-2", &case);
    }
}

/// An agent with nothing in hand, refused `turn_ended`, does what the fix says, and opens no turn:
/// its `send` lands in none, and its pull is given up.
///
/// Scenario: through the wire, bo's turn `u` fetched `task-1`, and ana canceled `task-1` and
/// `task-2`, so he has nothing in hand. In a space of its own each time, `u` has ended: he attended
/// it, or its hour passed; and he names it, in an `attend` where its hour passed, a `send` and a
/// pull of `task-1`. Each is refused, and he does what the fix says for the act he made.
///
/// Expected behavior:
/// - each is refused `turn_ended`, by no guard;
/// - the `send` made again lands under its new id, with no parent and no turn, and the ledger gains
///   it alone; it gains nothing for an `attend` or a pull;
/// - no turn has fetched `task-1` but `u`;
/// - his registration is live.
#[test]
fn an_agent_with_nothing_in_hand_does_what_the_fix_says_and_opens_no_turn() {
    let cases = [
        (Since::Attended, Making::Send),
        (Since::Attended, Making::Pull),
        (Since::PastItsHour, Making::Attend),
        (Since::PastItsHour, Making::Send),
        (Since::PastItsHour, Making::Pull),
    ];

    for (at, (how, making)) in cases.into_iter().enumerate() {
        let case = format!("{how:?}, {making:?}");
        let world = at_work(&format!("followed-ended-empty-{at}"));
        for (id, task) in [("x1", "task-1"), ("x2", "task-2")] {
            lands(&world, "ana", &acting("ana", id, "cancel", task, ""));
        }
        match how {
            Since::Attended => lands(&world, "bo", &naming(Act::Attend, "a1", "u")),
            Since::PastItsHour | Since::TakenAgain | Since::Released | Since::RanOut => {
                world.at(3_600);
            }
        }
        let mut recorded = ids(&world);

        refused(&world, making);
        let (gained, opened) = does(&world, making);

        recorded.extend(gained);
        assert_eq!(ids(&world), recorded, "{case}");
        assert_under_none(&world, opened.as_deref(), &case);
        assert_eq!(turns_of(&world, "task-1"), ["u"], "{case}");
        assert_live(&world, "bo", "bo", "hold-1");
    }
}

/// A long session of bo's in the turn `turn`, at `at` and through its hour: he pulls both tasks
/// into it, and the answer is lost; the clock passes the turn's hour; and before he attends it, he
/// keeps the duty a pull's `tasks` states, pulling both again into it. That pull is refused, and he
/// gives it up, as the fix says, the turn having ended; so is his `attend` of it, under the id `id`.
/// Returns what the pull made again and the `attend` are answered.
fn a_long_session(
    world: &World,
    turn: &str,
    (at, id): (u64, &str),
) -> (Result<String, Reason>, Result<Acted, Failed>) {
    world.machine.store().inner().arm(Lost::BeforeTheAnswer);
    let lost = signalled(world, "bo", &line(turn, &BOTH));
    assert!(matches!(lost, Err(Failed::Unsure(_))), "{turn}: {lost:?}");
    world.at(at + 3_600);
    let again = pulled(world, turn, &BOTH);
    let attended = spoken(world, "bo", &naming(Act::Attend, id, turn));
    (again, attended)
}

/// The names of the turns that fetched either task and are open within their hour at `now`, which
/// only an `attend` of bo's would end.
fn left_open(world: &World, now: u64) -> Vec<String> {
    let mut open: Vec<String> = (BOTH.iter())
        .flat_map(|task| world.shown(task))
        .filter_map(|turn| match turn {
            Turn::Open(open) if open.opened.0 + 3_600 > now => Some(open.name.0),
            Turn::Open(_) | Turn::Ended(_) => None,
        })
        .collect();
    open.sort();
    open.dedup();
    open
}

/// Long sessions in a row, each whose duty-pull is refused `turn_ended` and given up, as is its
/// `attend`, leave no turn open that nothing will attend, and their tasks in hand, shown in the next
/// turn and never set aside.
///
/// Holds `nothing-lost`.
///
/// Scenario: through the wire, bo is at work at `agent/bo`, with `task-1` and `task-2` in hand, and
/// his turn `u` fetched `task-1`. One session, and in another space two in a row, each run past its
/// turn's hour: `u` from 0, then `v` from 3600 (§4.5, §4.6). In each he keeps the duty before he
/// attends, which a pull refused `turn_ended` meets, and does what the fix says at each refusal.
/// Then his next turn, `w`, pulls both tasks, and he attends it.
///
/// Expected behavior:
/// - each session's pull made again and its `attend` are refused `turn_ended`, by no guard;
/// - the next turn shows both tasks, with their messages, so neither met the line of showings;
/// - the ledger gains that turn's `attend` alone, which lands;
/// - each task was fetched by the sessions' turns and the next one alone, and no turn is left open
///   that nothing will attend;
/// - both tasks read `taken`, and are in his hand.
#[test]
fn long_sessions_whose_duty_pull_is_refused_turn_ended_leave_no_turn_open_and_lose_nothing() {
    let ended = Ok(Acted::Refused {
        refusal: Refusal::turn_ended(),
        rule: None,
    });
    for sessions in [&["u"][..], &["u", "v"]] {
        let world = at_work(&format!("followed-ended-long-{}", sessions.len()));
        let mut now = 0;

        for (turn, id) in sessions.iter().zip(["a1", "a2"]) {
            let (again, attended) = a_long_session(&world, turn, (now, id));
            now += 3_600;

            assert_eq!(again, Err(Reason::TurnEnded), "{turn}");
            assert_eq!(attended, ended, "{turn}");
        }
        let mut recorded = ids(&world);
        let next = pulled(&world, "w", &BOTH);
        lands(&world, "bo", &naming(Act::Attend, "a9", "w"));

        let in_w = showing(&BOTH).replace(r#""turn":"u""#, r#""turn":"w""#);
        assert_eq!(next, Ok(in_w), "{sessions:?}");
        recorded.push("a9".to_owned());
        assert_eq!(ids(&world), recorded, "{sessions:?}");
        let turns: Vec<&str> = sessions.iter().copied().chain(["w"]).collect();
        assert_eq!(
            BOTH.map(|task| turns_of(&world, task)),
            [turns.clone(), turns]
        );
        assert_eq!(left_open(&world, now), Vec::<String>::new(), "{sessions:?}");
        assert_eq!(positions(&world), ["taken", "taken"], "{sessions:?}");
        for task in BOTH {
            assert_in_hand(&world, task, &format!("{sessions:?}"));
        }
    }
}
