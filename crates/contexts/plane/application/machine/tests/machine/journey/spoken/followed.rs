// SPDX-License-Identifier: Apache-2.0
//! The fix of the refusal `not_holder`: its words, and what comes of an agent that does what they
//! say in each case the kernel gives the code in, without knowing which it met. Nothing the agent
//! had is lost: its registration, its open turn, its holds, and its tasks in hand, at its own seat
//! and at a seat that its seat holds.

use kernel::acts::rule::Rule;
use kernel::acts::{Releasing, Stated, Taking};
use kernel::project::{Seen, Thing};
use kernel::seats::declare::Declaration;
use kernel::seats::end::Release;
use kernel::seats::take::Take;
use kernel::shape::ledger::Id;
use kernel::shape::seats::{Eligible, Hold, Seat};
use munus_machine::{Acted, Admission};
use wire::Refusal;

use super::spoken;
use crate::space::{
    World, agent, attend, declare, declare_for, lines, name, register, send, space, take,
};

/// The fix of `not_holder` is these words.
///
/// Scenario: the refusal `not_holder` as the wire makes it. The tests below do what these words
/// say, so a change to them is a change to what those tests must do.
///
/// Expected behavior:
/// - its fix is the text below, whole.
#[test]
fn the_fix_of_not_holder_is_these_words() {
    assert_eq!(
        Refusal::not_holder().fix(),
        "Read the seat the act is made as, as that seat. If that shows nothing, take the seat once, then make the act again. If it shows the seat, or the act is made as `owner`, give the act up."
    );
}

/// Returns whether a read of `agent/<point>` made by `who` as that seat shows it.
fn shows(world: &World, who: &str, point: &str) -> bool {
    let seat = world.read(who, agent(point), Thing::Seat(agent(point)));
    matches!(seat, Ok(Seen::Seat { .. }))
}

/// Does what the fix says, as `who`, whose act `line`, made as `agent/<point>` or, where `point` is
/// none, as `owner`, was refused: it reads that seat; where the read shows nothing, it takes the
/// seat once, and makes the act again where the take landed; otherwise it gives the act up.
fn follow(world: &World, who: &str, point: Option<&str>, line: &str) {
    let Some(point) = point else {
        return;
    };
    if shows(world, who, point) {
        return;
    }
    let taking = format!(
        r#"{{"id":"taken","act":"take","as":{{"seat":"agent/{point}"}},"declared":["agent/{point}"]}}"#
    );
    if matches!(spoken(world, who, &taking), Ok(Acted::Receipt(_))) {
        let _made_again = spoken(world, who, line);
    }
}

/// Makes, as `who`, the act `line` carries, which the plane refuses `not_holder`, by no guard.
fn refused(world: &World, who: &str, line: &str) {
    let answered = spoken(world, who, line);
    let not_holder = Acted::Refused {
        refusal: Refusal::not_holder(),
        rule: None,
    };
    assert_eq!(answered, Ok(not_holder), "{line}");
}

/// Makes each of `acts` in `world`, as a seat or in its maker's own name, which lands.
fn landed(world: &mut World, acts: Vec<(&str, bool, Stated)>) {
    for (who, seated, stated) in acts {
        let came = world.act(who, seated.then(|| agent(who)), stated);
        assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
    }
}

/// The id of each entry of the ledger, in its order.
fn ids(world: &World) -> Vec<String> {
    (world.ledger().into_iter())
        .map(|entry| entry.id.0)
        .collect()
}

/// The seat `lock/r`, which a seat may hold.
fn lock() -> Seat {
    Seat {
        space: space(),
        role: name("lock"),
        point: name("r"),
    }
}

/// The owner's declaration of the role `lock`, any principal eligible.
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

/// A `release` of the hold `hold`.
fn release(hold: &str) -> Stated {
    Stated::Release(Releasing::Hold(Release {
        hold: Id(hold.to_owned()),
    }))
}

/// A space where bo is at work at `agent/bo`, his one seat, with `agent` declared as `declared`
/// states it: he registered, released that registration, `hold-1`, and registered again, `hold-2`;
/// ana and cy registered, `hold-3` and `hold-4`; ana sent `task-1` to `agent/bo` and `task-2` to
/// `agent/cy`; and bo took the first and pulled it into the turn `u`.
fn at_one_seat(place: &str, declared: Stated) -> World {
    let mut world = World::new(place, lines());
    landed(
        &mut world,
        vec![
            ("owner", false, declared),
            ("bo", false, register("bo")),
            ("bo", true, release("hold-1")),
            ("bo", false, register("bo")),
            ("ana", false, register("ana")),
            ("cy", false, register("cy")),
            ("ana", true, send(agent("bo"), "one")),
            ("ana", true, send(agent("cy"), "two")),
            ("bo", true, take("task-1")),
        ],
    );
    world.pull("bo", agent("bo"), "u", &["task-1"]).unwrap();
    world
}

/// The space of [`at_one_seat`], where bo's seat also holds `lock/r`, by `hold-5`, and he has in
/// hand `task-3`, which ana sent there.
fn at_a_held_seat(place: &str, declared: Stated) -> World {
    let mut world = at_one_seat(place, declared);
    let lock_taken = Stated::Take(Taking::Seat(Take {
        seat: lock(),
        incarnation: None,
    }));
    landed(
        &mut world,
        vec![
            ("owner", false, declare_lock()),
            ("bo", true, lock_taken),
            ("ana", true, send(lock(), "three")),
            ("bo", true, take("task-3")),
        ],
    );
    world
}

/// What bo reads of his own as `agent/bo`.
#[derive(Debug, PartialEq, Eq)]
struct His {
    /// His registration there, whole, live.
    registration: Seen,
    /// The turn pulled under it, with whether it is open.
    turn: Seen,
    /// `task-1`.
    task: Seen,
    /// His seat's hold of `lock/r`, where it has one, with the token he shows under it.
    lock: Option<Seen>,
}

/// Reads what is bo's as `agent/bo`: his registration `hold`, the turn `turn`, `task-1`, and `lock`,
/// his seat's hold of `lock/r`, where it has one.
fn his(world: &World, hold: &str, turn: &str, lock: Option<&str>) -> His {
    let read = |thing: Thing| world.read("bo", agent("bo"), thing).unwrap();
    let registration = read(Thing::Hold(Id(hold.to_owned())));
    let Seen::Hold {
        hold: Hold::Live(live),
        ..
    } = &registration
    else {
        panic!("bo's registration is not live: {registration:?}");
    };
    let pulled = Thing::Turn(live.id.clone(), live.generation, name(turn));
    His {
        turn: read(pulled),
        task: read(Thing::Task(Id("task-1".to_owned()))),
        lock: lock.map(|lock| read(Thing::Hold(Id(lock.to_owned())))),
        registration,
    }
}

/// The hold that `seen` is of, without the tokens shown under it.
fn hold(seen: Option<Seen>) -> Option<Hold> {
    match seen {
        Some(Seen::Hold { hold, .. }) => Some(hold),
        _ => None,
    }
}

/// Holds that bo has the task `task` in hand: his `release` of it records its own entry alone.
/// Where nobody has it in hand, the release of a holder of its seat lands the take first, as an
/// entry before its own (§4.4), and where another has it, the release is refused.
fn assert_in_hand(world: &World, task: &str, case: &str) {
    let mut recorded = ids(world);
    let line = format!(
        r#"{{"id":"checked-{task}","act":"release","as":{{"seat":"agent/bo"}},"declared":[["task","{task}"]]}}"#
    );
    let released = spoken(world, "bo", &line);
    assert!(
        matches!(released, Ok(Acted::Receipt(_))),
        "{case}: {released:?}"
    );
    recorded.push(format!("checked-{task}"));
    assert_eq!(ids(world), recorded, "{case}: `{task}` was not in hand");
}

/// Makes each refused act of `cases` in a space of its own, where bo's seat holds `lock/r`
/// by `lock`, where that is given, does what the fix says, and holds that bo has all he had: each case is the seat
/// the act is made as, by its key, or none for `owner`; the act; and what following the fix adds
/// to the ledger.
fn keeps_all(lock: Option<&str>, cases: &[(Option<&str>, &str, &[&str])]) {
    for (at, (point, line, adds)) in cases.iter().enumerate() {
        let place = format!("followed-{}-{at}", lock.unwrap_or("one-seat"));
        let world = if lock.is_some() {
            at_a_held_seat(&place, declare())
        } else {
            at_one_seat(&place, declare())
        };
        let before = his(&world, "hold-2", "u", lock);
        let mut recorded = ids(&world);

        refused(&world, "bo", line);
        follow(&world, "bo", *point, line);

        let after = his(&world, "hold-2", "u", lock);
        assert!(
            matches!(after.turn, Seen::Turn { open: true, .. }),
            "{line}: the turn is no longer open: {:?}",
            after.turn
        );
        assert_eq!(after, before, "{line}");
        recorded.extend(adds.iter().map(|id| (*id).to_owned()));
        assert_eq!(ids(&world), recorded, "{line}");
        if lock.is_some() {
            assert_in_hand(&world, "task-3", line);
        }
        assert_in_hand(&world, "task-1", line);
    }
}

/// An agent at work at its seat, refused `not_holder`, does what the fix says and keeps all it has.
///
/// Scenario: bo attends `agent/bo` by a second registration, with the turn `u` open and `task-1`
/// in hand, first with nothing else, then with `lock/r` held by his seat and `task-3`, sent there,
/// in hand too. In a space of its own each time, he makes one act the plane refuses `not_holder`
/// (§2, §8.1), then does what the fix says. As `agent/bo`: a `take` of `task-2`, sent to
/// `agent/cy`; a `release` of `hold-1`, which has ended; and one of `hold-3`, ana's. As another
/// seat: a `send` as `agent/ana`, which ana attends, and one as `agent/di`, which nobody does. And
/// a `send` as `owner`, which he is not.
///
/// Expected behavior:
/// - his registration, at the same incarnation, his turn, still open, `task-1` and his hold of
///   `lock/r` read as they did before;
/// - the ledger gains nothing, but for the `send` as `agent/di`, his take of that seat and then the
///   send;
/// - each task he had in hand is in his hand.
#[test]
fn an_agent_at_work_does_what_the_fix_says_and_keeps_all_it_has() {
    let cases: [(Option<&str>, &str, &[&str]); 6] = [
        (
            Some("bo"),
            r#"{"id":"r1","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-2"]]}"#,
            &[],
        ),
        (
            Some("bo"),
            r#"{"id":"r1","act":"release","as":{"seat":"agent/bo"},"declared":[["hold","hold-1"]]}"#,
            &[],
        ),
        (
            Some("bo"),
            r#"{"id":"r1","act":"release","as":{"seat":"agent/bo"},"declared":[["hold","hold-3"]]}"#,
            &[],
        ),
        (
            Some("ana"),
            r#"{"id":"r1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/cy"],"content":"hi"}"#,
            &[],
        ),
        (
            Some("di"),
            r#"{"id":"r1","act":"send","as":{"seat":"agent/di"},"declared":["agent/cy"],"content":"hi"}"#,
            &["taken", "r1"],
        ),
        (
            None,
            r#"{"id":"r1","act":"send","as":"owner","declared":["agent/cy"],"content":"hi"}"#,
            &[],
        ),
    ];

    keeps_all(None, &cases);
    keeps_all(Some("hold-5"), &cases);
}

/// An agent that attends two seats, refused `not_holder` as one of them over what is the other's,
/// does what the fix says and keeps both.
///
/// Scenario: bo is at work at `agent/bo`, and attends `agent/di` too, by `hold-5`, where ana sent
/// `task-3`. In a space of its own each time, as `agent/bo`, he releases `hold-5`, and takes
/// `task-3`: neither is the seat's that the act is made as (§2, §3.3). Then he does what the fix
/// says.
///
/// Expected behavior:
/// - the ledger gains nothing, and his turn `u` is open;
/// - he attends both seats.
#[test]
fn an_agent_at_two_seats_does_what_the_fix_says_and_keeps_both() {
    let lines = [
        r#"{"id":"r1","act":"release","as":{"seat":"agent/bo"},"declared":[["hold","hold-5"]]}"#,
        r#"{"id":"r1","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-3"]]}"#,
    ];

    for (at, line) in lines.into_iter().enumerate() {
        let mut world = at_one_seat(&format!("followed-two-seats-{at}"), declare());
        landed(
            &mut world,
            vec![
                ("bo", false, register("di")),
                ("ana", true, send(agent("di"), "three")),
            ],
        );
        let recorded = ids(&world);

        refused(&world, "bo", line);
        follow(&world, "bo", Some("bo"), line);

        assert_eq!(ids(&world), recorded, "{line}");
        assert!(shows(&world, "bo", "bo") && shows(&world, "bo", "di"));
        let ended = world.act("bo", Some(agent("bo")), attend("u"));
        assert!(matches!(ended, Ok(Admission::Landed { .. })), "{ended:?}");
    }
}

/// An agent whose registration ran out, refused `not_holder`, does what the fix says and is at
/// work again, with what it still had.
///
/// Scenario: bo is at work, with `lock/r` held by his seat and `task-3`, sent there, in hand, and
/// `agent` declared with holds that end 100 after their take. At 200, in a space of its own each
/// time, he makes one act as `agent/bo`: an `attend` of `u`, and a `send` that names `u`, which
/// ended with his registration. The plane records that end, gives `task-1` back to his seat, and
/// refuses the act (§8.1, step 4). He does what the fix says.
///
/// Expected behavior:
/// - after the refusal the read shows nothing: he has no registration and no turn to lose;
/// - the ledger gains his take of his seat alone, as the act made again names a turn that has ended;
/// - his seat's hold of `lock/r` is as it was, and `task-3` is in his hand;
/// - `task-1` waits at his seat: he takes it, and pulls it into the turn `v`, which is open.
#[test]
fn an_agent_whose_registration_ran_out_does_what_the_fix_says_and_is_at_work_again() {
    let acts = [
        r#"{"id":"r1","act":"attend","as":{"seat":"agent/bo"},"declared":["u"]}"#,
        r#"{"id":"r1","act":"send","as":{"seat":"agent/bo"},"declared":["agent/cy",["turn","u"]],"content":"hi"}"#,
    ];

    for (at, line) in acts.into_iter().enumerate() {
        let mut world = at_a_held_seat(&format!("followed-ran-out-{at}"), declare_for(Some(100)));
        let before = his(&world, "hold-2", "u", Some("hold-5"));
        world.at(200);

        refused(&world, "bo", line);
        let shown = shows(&world, "bo", "bo");
        let mut recorded = ids(&world);
        follow(&world, "bo", Some("bo"), line);

        assert!(!shown, "{line}");
        recorded.push("taken".to_owned());
        assert_eq!(ids(&world), recorded, "{line}");
        landed(&mut world, vec![("bo", true, take("task-1"))]);
        world.pull("bo", agent("bo"), "v", &["task-1"]).unwrap();
        let after = his(&world, "hold-6", "v", Some("hold-5"));
        assert!(
            matches!(after.turn, Seen::Turn { open: true, .. }),
            "{line}"
        );
        assert_eq!(hold(after.lock), hold(before.lock), "{line}");
        assert_in_hand(&world, "task-3", line);
    }
}

/// A principal that attends no seat, refused `not_holder`, does what the fix says, which ends.
///
/// Scenario: bo registered and released his registration, `hold-1`, and ana registered. In a space
/// of its own each time: cy, who never registered, sends to `agent/ana` as `agent/cy`; bo releases
/// `hold-1` again, as `agent/bo`; and the owner sends to `agent/ana` as `owner`, where only a seat
/// sends (§2). Each does what the fix says, and bo, refused again, does so again.
///
/// Expected behavior:
/// - cy's take of his seat and then his send land;
/// - bo's take of his seat lands, and the second time the ledger gains nothing;
/// - the owner gives the act up, and the ledger gains nothing.
#[test]
fn a_principal_that_attends_no_seat_does_what_the_fix_says_which_ends() {
    let cases: [(&str, Option<&str>, &str, &[&str]); 3] = [
        (
            "cy",
            Some("cy"),
            r#"{"id":"r1","act":"send","as":{"seat":"agent/cy"},"declared":["agent/ana"],"content":"hi"}"#,
            &["taken", "r1"],
        ),
        (
            "bo",
            Some("bo"),
            r#"{"id":"r1","act":"release","as":{"seat":"agent/bo"},"declared":[["hold","hold-1"]]}"#,
            &["taken"],
        ),
        (
            "owner",
            None,
            r#"{"id":"r1","act":"send","as":"owner","declared":["agent/ana"],"content":"hi"}"#,
            &[],
        ),
    ];

    for (who, point, line, adds) in cases {
        let mut world = World::new(&format!("followed-no-seat-{who}"), lines());
        landed(
            &mut world,
            vec![
                ("owner", false, declare()),
                ("bo", false, register("bo")),
                ("bo", true, release("hold-1")),
                ("ana", false, register("ana")),
            ],
        );
        let mut recorded = ids(&world);

        refused(&world, who, line);
        follow(&world, who, point, line);

        recorded.extend(adds.iter().map(|id| (*id).to_owned()));
        assert_eq!(ids(&world), recorded, "{line}");
        if who == "bo" {
            refused(&world, who, line);
            follow(&world, who, point, line);
            assert_eq!(ids(&world), recorded, "{line}, again");
        }
    }
}
