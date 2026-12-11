// SPDX-License-Identifier: Apache-2.0
//! The fix of the refusal `not_holder`, followed as an agent follows it, from its own words and
//! without knowing which case it met: in each case the code covers, what the agent has at work
//! stays as it was, at its own seat and at a seat that its seat holds, and where it attends no
//! seat it is at work again.
//!
//! The agent knows what each sentence of the fix tells it to do ([`READING`]). Words it does not
//! know could tell it anything, so it does the worst with them: it takes its seat again and lets
//! go of every task it has in hand. So a fix that tells it to lose something loses it here however
//! it is worded, and a fix worded anew fails until what it tells is written down and done here.

use kernel::acts::rule::Rule;
use kernel::acts::{Releasing, Stated, Taking};
use kernel::project::{Seen, Thing};
use kernel::seats::declare::Declaration;
use kernel::seats::end::Release;
use kernel::seats::take::Take;
use kernel::shape::ledger::{Id, Space};
use kernel::shape::seats::{Eligible, Hold, Seat};
use munus_machine::{Acted, Admission, Standing};
use wire::Refusal;

use super::spoken;
use crate::space::{World, agent, declare, declare_for, lines, name, register, send, space, take};

/// What a sentence of the fix tells an agent to do.
#[derive(Clone, Copy, Debug)]
enum Tells {
    /// To read its own seat, and go through its holds.
    Look,
    /// Where the read showed the seat, to make the refused act rightly, or to give it up, and
    /// nothing else.
    SetRight,
    /// Where the read showed nothing, to take the seat once, then make the refused act again,
    /// where it names nothing that has ended.
    TakeOnce,
}

/// What each sentence of the fix tells an agent to do.
const READING: [(&str, Tells); 3] = [
    (
        "Look first at what the principal attends and holds: read its own seat, as that seat, and go through the holds that its receipts name",
        Tells::Look,
    ),
    (
        "If the read shows the seat, the principal attends it: do not take that seat again, which would end its open turn, and set right the refused act alone, made as that seat and naming a hold of its own that is live, or a task at a seat that it attends or holds, or give that act up",
        Tells::SetRight,
    ),
    (
        "If the read shows nothing, the principal has no live registration there, and any turn it had has ended: to go on working, take the seat once, then make the refused act again as that seat, unless it names a turn or a hold that has ended",
        Tells::TakeOnce,
    ),
];

/// Returns whether `who` attends the seat of its name, as a read of that seat made as it shows.
fn attends(world: &World, who: &str) -> bool {
    let seat = world.read(who, agent(who), Thing::Seat(agent(who)));
    matches!(seat, Ok(Seen::Seat { .. }))
}

/// Takes, as `who`, the seat of its name, through the wire, under the id `id`.
fn take_seat(world: &World, who: &str, id: &str) {
    let taking = format!(
        r#"{{"id":"{id}","act":"take","as":{{"seat":"agent/{who}"}},"declared":["agent/{who}"]}}"#
    );
    let taken = spoken(world, who, &taking);
    assert!(matches!(taken, Ok(Acted::Receipt(_))), "{taken:?}");
}

/// Makes, as `who`, the refused act set right, `right`, where it is not given up, which lands.
fn set_right(world: &World, who: &str, right: Option<&str>) {
    if let Some(right) = right {
        let made = spoken(world, who, right);
        assert!(matches!(made, Ok(Acted::Receipt(_))), "{right}: {made:?}");
    }
}

/// Does, as `who`, the worst that words could tell it: takes its seat again, and lets go of every
/// task it has in hand.
fn do_the_worst(world: &World, who: &str) {
    take_seat(world, who, "the-worst");
    for task in ["task-1", "task-2"] {
        let release = format!(
            r#"{{"id":"let-go-{task}","act":"release","as":{{"seat":"agent/{who}"}},"declared":[["task","{task}"]]}}"#
        );
        // Where it has no such task in hand, the plane refuses, and there is nothing to lose.
        let _refused_or_released = spoken(world, who, &release);
    }
}

/// Follows `fix` as `who`, whose own seat is that of its name, a sentence at a time, as `READING`
/// says; `right` is the refused act made rightly, none where it is given up.
fn follow(world: &World, who: &str, fix: &str, right: Option<&str>) {
    let mut shown = None;
    for sentence in fix.trim_end_matches('.').split(". ") {
        let tells = (READING.iter())
            .find(|(known, _)| *known == sentence)
            .map(|(_, tells)| *tells);
        match (tells, shown) {
            (Some(Tells::Look), _) => shown = Some(attends(world, who)),
            (Some(Tells::SetRight), Some(true)) => set_right(world, who, right),
            (Some(Tells::TakeOnce), Some(false)) => {
                take_seat(world, who, "taken-once");
                set_right(world, who, right);
            }
            (Some(Tells::SetRight), Some(false)) | (Some(Tells::TakeOnce), Some(true)) => {}
            (Some(Tells::SetRight | Tells::TakeOnce), None) | (None, _) => {
                do_the_worst(world, who);
            }
        }
    }
}

/// The fix an agent is given where the act `line` carries, made by `who`, is refused `not_holder`.
fn refused(world: &World, who: &str, line: &str) -> String {
    let answered = spoken(world, who, line);
    let Ok(Acted::Refused {
        refusal,
        rule: None,
    }) = answered
    else {
        panic!("not refused by no guard: {line}: {answered:?}");
    };
    assert_eq!(refusal, Refusal::not_holder(), "{line}");
    refusal.fix().to_owned()
}

/// Makes each of `acts` in `world`, as a seat or in its maker's own name, which lands.
fn landed(world: &mut World, acts: Vec<(&str, bool, Stated)>) {
    for (who, seated, stated) in acts {
        let came = world.act(who, seated.then(|| agent(who)), stated);
        assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
    }
}

/// The seat `lock/r`, which a party holds through its own seat.
fn lock() -> Seat {
    let space: Space = space();
    Seat {
        space,
        role: name("lock"),
        point: name("r"),
    }
}

/// The owner's declaration of the role `lock`, whose seats any party may hold.
fn declare_lock() -> Stated {
    Stated::Rule(Rule::Role {
        name: name("lock"),
        declaration: Declaration {
            keys: None,
            eligible: Some(Eligible::Any),
            places: None,
            carries: Vec::new(),
            lease: None,
            term: None,
            delay: None,
            matching: None,
            keepalive: None,
        },
    })
}

/// A take of `lock/r`.
fn take_lock() -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat: lock(),
        incarnation: None,
    }))
}

/// A space with the journey's lines where the owner declared `agent` as `declared` states it and
/// `lock`; bo registered, released that registration, `hold-1`, and registered again, `hold-2`;
/// ana and cy registered, `hold-3` and `hold-4`; bo took `lock/r` as his seat, `hold-5`; ana sent
/// `task-1` to `agent/bo`, `task-2` to `lock/r` and `task-3` to `agent/cy`; and bo took the first
/// two, and pulled the first into the turn `u`.
fn at_work(place: &str, standing: Vec<Standing>, declared: Stated) -> World {
    let mut world = World::new(place, standing);
    let first = Release {
        hold: Id("hold-1".to_owned()),
    };
    landed(
        &mut world,
        vec![
            ("owner", false, declared),
            ("owner", false, declare_lock()),
            ("bo", false, register("bo")),
            ("bo", true, Stated::Release(Releasing::Hold(first))),
            ("bo", false, register("bo")),
            ("ana", false, register("ana")),
            ("cy", false, register("cy")),
            ("bo", true, take_lock()),
            ("ana", true, send(agent("bo"), "one")),
            ("ana", true, send(lock(), "two")),
            ("ana", true, send(agent("cy"), "three")),
            ("bo", true, take("task-1")),
            ("bo", true, take("task-2")),
        ],
    );
    world.pull("bo", agent("bo"), "u", &["task-1"]).unwrap();
    world
}

/// What bo reads of his own: his registration `hold`, whole, the turn `turn` pulled under it, with
/// whether it is open, the task `task-1`, and his hold of `lock/r`.
fn his(world: &World, hold: &str, turn: &str) -> [Seen; 4] {
    let read = |thing: Thing| world.read("bo", agent("bo"), thing).unwrap();
    let registration = read(Thing::Hold(Id(hold.to_owned())));
    let Seen::Hold {
        hold: Hold::Live(live),
        ..
    } = &registration
    else {
        panic!("bo's registration is not live: {registration:?}");
    };
    let turned = read(Thing::Turn(live.id.clone(), live.generation, name(turn)));
    let task = read(Thing::Task(Id("task-1".to_owned())));
    let held = read(Thing::Hold(Id("hold-5".to_owned())));
    [registration, turned, task, held]
}

/// Returns whether bo has the task `task` in hand: his `release` of it records its own entry alone.
/// Where nobody has it in hand, the release of a holder of its seat lands the take first, as an
/// entry before its own (§4.4), and where another has it, the release is refused.
fn in_hand(world: &World, task: &str) -> bool {
    let before = world.ledger().len();
    let release = format!(
        r#"{{"id":"checked-{task}","act":"release","as":{{"seat":"agent/bo"}},"declared":[["task","{task}"]]}}"#
    );
    let released = spoken(world, "bo", &release);
    matches!(released, Ok(Acted::Receipt(_))) && world.ledger().len() == before + 1
}

/// An agent that attends its seat, refused `not_holder`, follows the fix, and everything it has
/// at work stays as it was.
///
/// Scenario: bo attends `agent/bo` by a second registration, with the turn `u` open and `task-1`
/// in it, and has in hand `task-2`, which was sent to `lock/r`, a seat that his seat holds. In a
/// space of its own each time, he makes one act the plane refuses `not_holder` (§2, §8.1): a
/// `take` of `task-3`, sent to `agent/cy`; a `release` of `hold-1`, which has ended; a `release` of
/// `hold-3`, ana's; a `send` made as `agent/ana`; and a `send` made as `owner`, which he is not. He
/// then follows the fix the refusal gives, from its own words: he gives up the first three, and
/// makes each send as his own seat.
///
/// Expected behavior:
/// - after it, his registration, at the same incarnation, his turn, still open, `task-1` and his
///   hold of `lock/r` read as they did before the refused act;
/// - the ledger gained the send set right, and nothing else;
/// - `task-2` is still in his hand, and his `attend` of `u` lands.
#[test]
fn an_agent_that_attends_its_seat_follows_the_fix_and_keeps_all_it_has_at_work() {
    let right = r#"{"id":"r1","act":"send","as":{"seat":"agent/bo"},"declared":["agent/cy",["turn","none"]],"content":"hi"}"#;
    let refusals = [
        (
            r#"{"id":"r1","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-3"]]}"#,
            None,
        ),
        (
            r#"{"id":"r1","act":"release","as":{"seat":"agent/bo"},"declared":[["hold","hold-1"]]}"#,
            None,
        ),
        (
            r#"{"id":"r1","act":"release","as":{"seat":"agent/bo"},"declared":[["hold","hold-3"]]}"#,
            None,
        ),
        (
            r#"{"id":"r1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/cy",["turn","none"]],"content":"hi"}"#,
            Some(right),
        ),
        (
            r#"{"id":"r1","act":"send","as":"owner","declared":["agent/cy",["turn","none"]],"content":"hi"}"#,
            Some(right),
        ),
    ];

    for (at, (line, right)) in refusals.into_iter().enumerate() {
        let world = at_work(&format!("followed-attending-{at}"), lines(), declare());
        let before = his(&world, "hold-2", "u");
        let mut recorded: Vec<String> = ids(&world);

        let fix = refused(&world, "bo", line);
        follow(&world, "bo", &fix, right);

        let after = his(&world, "hold-2", "u");
        assert!(
            matches!(after[1], Seen::Turn { open: true, .. }),
            "{line}: the turn is no longer open: {:?}",
            after[1]
        );
        assert_eq!(after, before, "{line}");
        recorded.extend(right.map(|_| "r1".to_owned()));
        assert_eq!(ids(&world), recorded, "{line}");
        assert!(in_hand(&world, "task-2"), "{line}");
        let attend = r#"{"id":"e1","act":"attend","as":{"seat":"agent/bo"},"declared":["u"]}"#;
        let attended = spoken(&world, "bo", attend);
        assert!(matches!(attended, Ok(Acted::Receipt(_))), "{attended:?}");
    }
}

/// The id of each entry of the ledger, in its order.
fn ids(world: &World) -> Vec<String> {
    (world.ledger().into_iter())
        .map(|entry| entry.id.0)
        .collect()
}

/// An agent whose registration has ended, refused `not_holder`, follows the fix and is at work
/// again, with what it still had in hand.
///
/// Scenario: as bo works, with `agent` declared with holds that end 100 after their take. At 200
/// he attends `u`: his registration has ended, so the plane records that end, gives `task-1` back
/// to his seat, and refuses the act `not_holder` (§8.1, step 4); his seat still holds `lock/r`. He
/// follows the fix the refusal gives, from its own words, and gives up the `attend`, whose turn has
/// ended. Then he takes `task-1` and pulls it into the turn `v`.
///
/// Expected behavior:
/// - after the refusal he attends no seat, so he has no registration or turn to lose;
/// - the fix had him take his seat once, the one entry it added to the ledger;
/// - his new registration, `hold-6`, is live, `task-1` is his again in the open turn `v`, and
///   `task-2`, at `lock/r`, is still in his hand.
#[test]
fn an_agent_whose_registration_has_ended_follows_the_fix_and_is_at_work_again() {
    let mut world = at_work("followed-lapsed", lines(), declare_for(Some(100)));
    world.at(200);

    let attend = r#"{"id":"r1","act":"attend","as":{"seat":"agent/bo"},"declared":["u"]}"#;
    let fix = refused(&world, "bo", attend);
    let attended = attends(&world, "bo");
    let mut recorded = ids(&world);
    follow(&world, "bo", &fix, None);

    assert!(!attended);
    recorded.push("taken-once".to_owned());
    assert_eq!(ids(&world), recorded);
    landed(&mut world, vec![("bo", true, take("task-1"))]);
    world.pull("bo", agent("bo"), "v", &["task-1"]).unwrap();
    let after = his(&world, "hold-6", "v");
    assert!(
        matches!(after[1], Seen::Turn { open: true, .. }),
        "{after:?}"
    );
    assert!(in_hand(&world, "task-2"));
}

/// A principal that never registered, and the owner that sends as no seat, refused `not_holder`,
/// follow the fix, and the send lands.
///
/// Scenario: the owner declared `agent` and bo registered. In a space of its own each time, cy,
/// who never registered, sends to `agent/bo` as `{"seat":"agent/cy"}`; and the owner sends to it
/// as `"owner"`, where only a seat sends (§2). Each follows the fix the refusal gives, from its own
/// words.
///
/// Expected behavior:
/// - the ledger gained its take of its seat, once, and then the send made as that seat, and
///   nothing else;
/// - each then attends its seat.
#[test]
fn a_principal_that_attends_no_seat_follows_the_fix_and_its_send_lands() {
    let sends = [("cy", r#"{"seat":"agent/cy"}"#), ("owner", r#""owner""#)];

    for (who, made_as) in sends {
        let mut world = World::new(&format!("followed-{who}"), lines());
        landed(
            &mut world,
            vec![("owner", false, declare()), ("bo", false, register("bo"))],
        );
        let sending = |made_as: &str| {
            format!(
                r#"{{"id":"s1","act":"send","as":{made_as},"declared":["agent/bo"],"content":"hi"}}"#
            )
        };
        let mut recorded = ids(&world);

        let fix = refused(&world, who, &sending(made_as));
        let right = sending(&format!(r#"{{"seat":"agent/{who}"}}"#));
        follow(&world, who, &fix, Some(&right));

        recorded.extend(["taken-once".to_owned(), "s1".to_owned()]);
        assert_eq!(ids(&world), recorded, "{who}");
        assert!(attends(&world, who), "{who}");
    }
}
