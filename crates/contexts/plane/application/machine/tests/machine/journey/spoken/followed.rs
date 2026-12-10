// SPDX-License-Identifier: Apache-2.0
//! The fix of the refusal `not_holder`, followed as an agent follows it, from its own words and
//! without knowing which case it met: in each case the code covers, the agent loses nothing it
//! had, and where it attends no seat it is at work again.

use kernel::acts::{Releasing, Stated};
use kernel::project::{Seen, Thing};
use kernel::seats::end::Release;
use kernel::shape::ledger::{Generation, Id};
use kernel::shape::seats::Hold;
use munus_machine::{Acted, Admission, Failed};
use wire::Refusal;

use super::spoken;
use crate::space::{World, agent, declare, declare_for, lines, name, register, send, take};

/// What following a fix came to: whether its words had the agent read its seat, and how many times
/// they had it take the seat.
#[derive(Debug, PartialEq, Eq)]
struct Followed {
    /// Whether it read its seat.
    read: bool,
    /// How many times it took its seat.
    took: usize,
}

/// Returns whether `who` attends the seat of its name, as a read of that seat made as it shows.
fn attends(world: &World, who: &str) -> bool {
    let seat = world.read(who, agent(who), Thing::Seat(agent(who)));
    matches!(seat, Ok(Seen::Seat { .. }))
}

/// Follows `fix` as `who`, whose own seat is that of its name, a sentence at a time: one that says
/// to read the seat reads it; one that opens on what the read shows holds only where it showed
/// so, and any other holds always; and one that holds and says to take the seat takes it, through
/// the wire.
fn follow(world: &World, who: &str, fix: &str) -> Followed {
    let mut shown = None;
    let mut took = 0;
    for sentence in fix.split(". ") {
        let told = sentence.to_lowercase();
        if told.contains("read the principal's own seat") {
            shown = Some(attends(world, who));
        }
        let holds = if told.starts_with("if the read shows it") {
            shown == Some(true)
        } else if told.starts_with("if the read shows nothing") {
            shown == Some(false)
        } else {
            true
        };
        if holds && told.contains("take the seat") {
            took += 1;
            let taking = format!(
                r#"{{"id":"taken-{took}","act":"take","as":{{"seat":"agent/{who}"}},"declared":["agent/{who}"]}}"#
            );
            let taken = spoken(world, who, &taking);
            assert!(matches!(taken, Ok(Acted::Receipt(_))), "{taken:?}");
        }
    }
    Followed {
        read: shown.is_some(),
        took,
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

/// What bo has at work, as he reads it: his registration `hold`, whole, the turn `turn` he
/// pulled under it, and whether that turn is open; and the task `task-1`.
fn at_work(world: &World, hold: &str, turn: &str) -> (Seen, Seen, bool, Seen) {
    let read = |thing: Thing| world.read("bo", agent("bo"), thing).unwrap();
    let registration = read(Thing::Hold(Id(hold.to_owned())));
    let Seen::Hold {
        hold: Hold::Live(live),
        ..
    } = &registration
    else {
        panic!("bo's registration is not live: {registration:?}");
    };
    let incarnation: Generation = live.generation;
    let turned = read(Thing::Turn(live.id.clone(), incarnation, name(turn)));
    let open = matches!(turned, Seen::Turn { open: true, .. });
    let task = read(Thing::Task(Id("task-1".to_owned())));
    (registration, turned, open, task)
}

/// An agent that attends its seat, refused `not_holder`, follows the fix and keeps its
/// registration, its open turn and its task.
///
/// Scenario: the owner declared `agent`; bo registered, released that registration, `hold-1`, and
/// registered again; ana and cy registered; ana sent a task to `agent/bo`, which bo took and
/// pulled into the turn `u`, still open, and one to `agent/cy`. In a space of its own each time,
/// bo makes one act the plane refuses `not_holder` (§2, §8.1): a `take` of the task sent to
/// `agent/cy`; a `release` of `hold-1`, which has ended; a `release` of `hold-3`, ana's; a `send`
/// made as `agent/ana`; and a `send` made as `owner`, which he is not. He then follows the fix the
/// refusal gives, in its own words.
///
/// Expected behavior:
/// - after it, his registration, at the same incarnation, his turn and his task read as they did
///   before the refused act, and the turn is open;
/// - the fix had him read his seat, and never take it;
/// - his `attend` of `u` then lands.
#[test]
fn an_agent_that_attends_its_seat_follows_the_fix_and_keeps_its_registration_and_its_turn() {
    let refusals = [
        r#"{"id":"r1","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-2"]]}"#,
        r#"{"id":"r1","act":"release","as":{"seat":"agent/bo"},"declared":[["hold","hold-1"]]}"#,
        r#"{"id":"r1","act":"release","as":{"seat":"agent/bo"},"declared":[["hold","hold-3"]]}"#,
        r#"{"id":"r1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/cy"],"content":"hi"}"#,
        r#"{"id":"r1","act":"send","as":"owner","declared":["agent/cy"],"content":"hi"}"#,
    ];

    for (at, line) in refusals.into_iter().enumerate() {
        let mut world = World::new(&format!("followed-attending-{at}"), lines());
        let first = Release {
            hold: Id("hold-1".to_owned()),
        };
        landed(
            &mut world,
            vec![
                ("owner", false, declare()),
                ("bo", false, register("bo")),
                ("bo", true, Stated::Release(Releasing::Hold(first))),
                ("bo", false, register("bo")),
                ("ana", false, register("ana")),
                ("cy", false, register("cy")),
                ("ana", true, send(agent("bo"), "one")),
                ("ana", true, send(agent("cy"), "two")),
                ("bo", true, take("task-1")),
            ],
        );
        world.pull("bo", agent("bo"), "u", &["task-1"]).unwrap();
        let before = at_work(&world, "hold-2", "u");

        let fix = refused(&world, "bo", line);
        let followed = follow(&world, "bo", &fix);

        let after = at_work(&world, "hold-2", "u");
        assert!(after.2, "{line}: the turn is no longer open: {after:?}");
        assert_eq!(after, before, "{line}");
        let kept = Followed {
            read: true,
            took: 0,
        };
        assert_eq!(followed, kept, "{line}");
        let attend = r#"{"id":"e1","act":"attend","as":{"seat":"agent/bo"},"declared":["u"]}"#;
        let attended = spoken(&world, "bo", attend);
        assert!(matches!(attended, Ok(Acted::Receipt(_))), "{attended:?}");
    }
}

/// An agent whose registration has ended, refused `not_holder`, follows the fix and has its task
/// in a turn again.
///
/// Scenario: the owner declared `agent` with holds that end 100 after their take; bo and ana
/// registered at 0; ana sent a task to `agent/bo`, which bo took and pulled into the turn `u`. At
/// 200 bo attends `u`: his registration has ended, so the plane records that end, gives the task
/// back to his seat, and refuses the act `not_holder` (§8.1, step 4). He follows the fix the
/// refusal gives, in its own words, then takes what waits at his seat and pulls it into the turn
/// `v`.
///
/// Expected behavior:
/// - after the refusal he attends no seat, so there is no registration or turn of his to lose;
/// - the fix had him read his seat, then take it once;
/// - his new registration, `hold-3`, is live, the task he had in hand is his again, and the turn
///   `v` is open.
#[test]
fn an_agent_whose_registration_has_ended_follows_the_fix_and_has_its_task_again() {
    let mut world = World::new("followed-lapsed", lines());
    landed(
        &mut world,
        vec![
            ("owner", false, declare_for(Some(100))),
            ("bo", false, register("bo")),
            ("ana", false, register("ana")),
            ("ana", true, send(agent("bo"), "one")),
            ("bo", true, take("task-1")),
        ],
    );
    world.pull("bo", agent("bo"), "u", &["task-1"]).unwrap();
    world.at(200);

    let attend = r#"{"id":"r1","act":"attend","as":{"seat":"agent/bo"},"declared":["u"]}"#;
    let fix = refused(&world, "bo", attend);
    let attended = attends(&world, "bo");
    let followed = follow(&world, "bo", &fix);

    assert!(!attended);
    let anew = Followed {
        read: true,
        took: 1,
    };
    assert_eq!(followed, anew);
    let again =
        r#"{"id":"b2","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#;
    let taken: Result<Acted, Failed> = spoken(&world, "bo", again);
    assert!(matches!(taken, Ok(Acted::Receipt(_))), "{taken:?}");
    world.pull("bo", agent("bo"), "v", &["task-1"]).unwrap();
    assert!(at_work(&world, "hold-3", "v").2);
}

/// A principal that never registered, and the owner that sends as no seat, refused `not_holder`,
/// follow the fix, and the send then lands.
///
/// Scenario: the owner declared `agent` and bo registered. In a space of its own each time, cy,
/// who never registered, sends to `agent/bo` as `{"seat":"agent/cy"}`; and the owner sends to it
/// as `"owner"`, where only a seat sends (§2). Each follows the fix the refusal gives, in its own
/// words, then makes the send as its own seat.
///
/// Expected behavior:
/// - the fix had each read its seat, then take it once;
/// - each then attends its seat, and its send lands.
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

        let fix = refused(&world, who, &sending(made_as));
        let followed = follow(&world, who, &fix);

        let anew = Followed {
            read: true,
            took: 1,
        };
        assert_eq!(followed, anew, "{who}");
        assert!(attends(&world, who), "{who}");
        let seated = format!(r#"{{"seat":"agent/{who}"}}"#);
        let sent = spoken(&world, who, &sending(&seated));
        assert!(matches!(sent, Ok(Acted::Receipt(_))), "{sent:?}");
    }
}
