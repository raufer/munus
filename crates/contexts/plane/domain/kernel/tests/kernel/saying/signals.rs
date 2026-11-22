// SPDX-License-Identifier: Apache-2.0
//! A pull and a cursor, heard through their deciders (§4.6), and a release of a task (§4.4,
//! §4.5): what each keeps or records, and each refusal and check not built.

use munus_kernel::acts::{Releasing, Stated, Taking};
use munus_kernel::admit::cursor::Sight;
use munus_kernel::admit::pull::Fetch;
use munus_kernel::saying::task;
use munus_kernel::saying::turn::{self, Pull, Show};
use munus_kernel::seats::end;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::{Answers, Asked, Fault, Heard, NotBuilt, Question, decide, kind};
use munus_kernel::shape::ledger::{Fact, Generation, Id, Revision, Signalled, Time};
use munus_kernel::shape::machine::Refusal;
use munus_kernel::shape::parties::{Credential, Runtime};
use munus_kernel::shape::seats::{Ending, Hold, Holder, Live, Region, Token};
use munus_kernel::shape::task::{Changed, Custodian, Taken, Task, Waiting};
use munus_kernel::shape::turn::{Head, Turn};

use crate::saying::acts::{AGENTS, by, one, refusal, send, sent, words};
use crate::saying::world::World;
use crate::talk::{name, principal, seat};

/// `who`'s pull of the turn `named` at its own agent's seat, fetching `fetch`.
fn pull(who: &str, named: &str, fetch: &[&str]) -> Pull {
    Pull {
        credential: Credential(who.to_owned()),
        seat: seat("agent", who),
        turn: name(named),
        fetch: fetch.iter().map(|id| Id((*id).to_owned())).collect(),
    }
}

/// The code a heard signal was refused with, or none.
fn code(heard: &Result<Heard, NotBuilt>) -> Option<String> {
    match heard {
        Ok(Heard {
            kept: Err(Refusal { code, .. }),
            ..
        }) => Some(code.0.clone()),
        Ok(_) | Err(_) => None,
    }
}

/// A pull opens a turn under its registration and incarnation, fetching what its runtime holds,
/// adds to it while it is open, and is refused in §8.1's order.
///
/// Scenario: ana sends `x` and `y` to bo, who takes both (§4.6). bo pulls `u` naming nothing; cy
/// pulls `u` at `agent/bo`, which it does not attend, naming nothing and then `task-1`; bo pulls
/// `u` fetching `task-1` and a task it does not hold; then `u` fetching `task-1`; then `u` again
/// fetching both. bo attends `u` with nothing shown, and pulls `u` again. Apart, an hour after a
/// pull of `w`, bo pulls `w`.
///
/// Expected behavior:
/// - naming nothing is refused `fetch_unnamed`, cy's too, before the seat it pulls at is looked
///   at; cy's pull of `task-1` `not_holder`, and a task not held `not_held`, which keeps no turn;
/// - the pull of `task-1` keeps the turn `u`, open, under bo's registration at incarnation 1,
///   fetching `task-1`; the next adds `task-2` and not `task-1` again;
/// - after the attend, and past `w`'s hour, a pull of the turn is refused `turn_ended`.
#[test]
fn a_pull_opens_and_adds_to_a_turn_and_is_refused_in_order() {
    let mut world = World::new(&AGENTS, &[]);
    for content in ["x", "y"] {
        let mut stated = send(&seat("agent", "bo"), Vec::new());
        stated.content = munus_kernel::shape::ledger::Digest(content.to_owned());
        world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    }
    for id in ["task-1", "task-2"] {
        world.must(
            "bo",
            Some(seat("agent", "bo")),
            Stated::Take(Taking::Task(Id(id.to_owned()))),
        );
    }
    assert_eq!(
        code(&world.signal::<Fetch>(&pull("bo", "u", &[]))),
        Some("fetch_unnamed".to_owned())
    );
    let mut stranger = pull("cy", "u", &[]);
    stranger.seat = seat("agent", "bo");
    assert_eq!(
        code(&world.signal::<Fetch>(&stranger)),
        Some("fetch_unnamed".to_owned())
    );
    stranger.fetch = vec![one()];
    assert_eq!(
        code(&world.signal::<Fetch>(&stranger)),
        Some("not_holder".to_owned())
    );
    assert_eq!(
        code(&world.signal::<Fetch>(&pull("bo", "u", &["task-1", "task-9"]))),
        Some("not_held".to_owned())
    );
    assert!(world.state.turns.is_empty());
    world
        .signal::<Fetch>(&pull("bo", "u", &["task-1"]))
        .unwrap();
    world
        .signal::<Fetch>(&pull("bo", "u", &["task-1", "task-2"]))
        .unwrap();
    let key = (Id("hold-2".to_owned()), Generation(1), name("u"));
    let fetched: Vec<Id> = world.state.turns.get(&key).map_or_default(|found| {
        turn::fetched(found)
            .iter()
            .map(|fetched| fetched.task.clone())
            .collect()
    });
    assert_eq!(fetched, [Id("task-1".to_owned()), Id("task-2".to_owned())]);
    assert!(matches!(world.state.turns.get(&key), Some(Turn::Open(_))));
    by(&mut world, "bo", Stated::Attend(name("u")))
        .unwrap()
        .unwrap();
    assert_eq!(
        code(&world.signal::<Fetch>(&pull("bo", "u", &["task-1"]))),
        Some("turn_ended".to_owned())
    );
    world
        .signal::<Fetch>(&pull("bo", "w", &["task-2"]))
        .unwrap();
    world.now = Time(60 * 60);
    assert_eq!(
        code(&world.signal::<Fetch>(&pull("bo", "w", &["task-2"]))),
        Some("turn_ended".to_owned())
    );
}

/// A pull of a task at the line of showings stops as not built.
///
/// Scenario: ana sends `x` to bo, who takes it; three of bo's turns fetch it and end unfinished,
/// an hour passing after them; bo pulls `d` fetching it (§4.5).
///
/// Expected behavior:
/// - the pull at the line stops as not built: the task's `aside` goes to the scope's `owner`.
#[test]
fn a_pull_of_a_task_at_the_line_of_showings_is_not_built() {
    let mut world = sent(&seat("agent", "bo"));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    for named in ["a", "b", "c"] {
        world
            .signal::<Fetch>(&pull("bo", named, &["task-1"]))
            .unwrap();
    }
    world.now = Time(60 * 60);
    assert_eq!(
        world.signal::<Fetch>(&pull("bo", "d", &["task-1"])),
        Err(NotBuilt(
            "a pull of a task at the line of showings: its `aside` served to the scope's `owner` seat"
        ))
    );
}

/// A pull at a seat that parties hold is made under the puller's registration of the agent's seat
/// that holds it, and fetches only what it holds there as that agent's seat.
///
/// Scenario: ana sends `x` to `review/space`, which ana and bo each hold by a binding of their
/// agent's seat, and bo takes it as `agent/bo` (§4.4, §4.6). cy, who holds no binding of
/// `review/space`, pulls there; ana pulls `u` there fetching the task; bo pulls `u` there fetching
/// it.
///
/// Expected behavior:
/// - cy's pull is refused `not_holder`;
/// - ana's is refused `not_held`, the task being bo's, and keeps no turn;
/// - bo's keeps the turn `u`, open, under bo's registration of `agent/bo` at incarnation 1, at
///   `review/space`, fetching the task.
#[test]
fn a_pull_at_a_seat_that_parties_hold_is_made_under_the_registration_of_the_agent_s_seat_holding_it()
 {
    let mut world = sent(&seat("review", "space"));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    let at_review = |who: &str| {
        let mut made = pull(who, "u", &["task-1"]);
        made.seat = seat("review", "space");
        made
    };

    let stranger = world.signal::<Fetch>(&at_review("cy"));
    let other = world.signal::<Fetch>(&at_review("ana"));
    let turns = world.state.turns.len();
    world.signal::<Fetch>(&at_review("bo")).unwrap();

    assert_eq!(code(&stranger), Some("not_holder".to_owned()));
    assert_eq!(code(&other), Some("not_held".to_owned()));
    assert_eq!(turns, 0);
    let key = (Id("hold-2".to_owned()), Generation(1), name("u"));
    let Some(Turn::Open(open)) = world.state.turns.get(&key) else {
        panic!(
            "no open turn `u` under bo's registration: {:?}",
            world.state.turns
        );
    };
    assert_eq!(open.seat, seat("review", "space"));
    assert_eq!(
        turn::fetched(world.state.turns.get(&key).unwrap())
            .iter()
            .map(|fetched| fetched.task.clone())
            .collect::<Vec<_>>(),
        [one()]
    );
}

/// A chain at an agent's seat holding a seat that parties hold, answered with another principal's
/// registration, is a fault of whoever answered.
///
/// Scenario: ana sends `x` to `review/space`, which ana and bo each hold by a binding of their
/// agent's seat, and bo takes it as `agent/bo`; bo pulls at `review/space`, and the chain asked at
/// each agent's seat in the capacity of `review/space` is answered with ana's registration (§4.6,
/// §2).
///
/// Expected behavior:
/// - the pull is the fault of a chain whose registration is another principal's.
#[test]
fn a_chain_of_another_principal_answered_to_a_pull_at_a_seat_that_parties_hold_is_a_fault() {
    let mut world = sent(&seat("review", "space"));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    let mut made = pull("bo", "u", &["task-1"]);
    made.seat = seat("review", "space");
    let ana = world.state.facts.get(&Id("hold-1".to_owned())).cloned();
    let Some(Fact::Hold(Hold::Live(ana))) = ana else {
        panic!("no registration of ana: {ana:?}");
    };

    let mut known = Answers::default();
    let mut handed = std::collections::BTreeMap::new();
    let mut fault = None;
    for _ in 0..16 {
        match decide::<Fetch>(&made, world.now, &known) {
            Ok(Asked::Questions(questions)) => {
                for question in &questions {
                    world.answer(question, &mut handed, &mut known);
                    if let Question::Chain(key) = question
                        && key.2.is_some()
                        && let Some(Some(mut chain)) = known.get::<kind::Chain>(key).cloned()
                    {
                        chain.registration = ana.clone();
                        known.put::<kind::Chain>(key.clone(), Some(chain));
                    }
                }
            }
            Ok(Asked::Output(_) | Asked::NotBuilt(_)) => break,
            Err(found) => {
                fault = Some(found);
                break;
            }
        }
    }

    assert_eq!(
        fault,
        Some(Fault("a chain whose registration is another principal's"))
    );
}

/// The bindings a signal at a seat that parties hold may be made under are tried with the one of
/// exactly that seat first, then in the order they were taken, and only bindings count.
///
/// Scenario: the live holds of `review/space` (§4.6, §3.1): a binding of the prefix `review/`
/// taken first, a binding of exactly `review/space` taken next, a registration taken before both,
/// a later binding of exactly the seat, and a binding that ended.
///
/// Expected behavior:
/// - the bindings come in the order: the first of exactly the seat, the later one of exactly the
///   seat, then the prefix's; the registration and the ended hold are left out.
#[test]
fn the_bindings_at_a_seat_that_parties_hold_are_tried_exact_first_then_by_when_each_was_taken() {
    let space = munus_kernel::shape::ledger::Space(name("space"));
    let live = |id: &str, holder: Holder, region: Region, taken: u64| Live {
        id: Id(id.to_owned()),
        holder,
        region,
        units: 1,
        limit: None,
        generation: Generation(1),
        token: Token {
            generation: Generation(1),
            revision: None,
        },
        began: Time(0),
        taken: Revision(taken),
        renewed: Time(0),
        source: None,
    };
    let by = |who: &str| Holder::Seat(seat("agent", who));
    let exact = || Region::Seat(seat("review", "space"));
    let prefix = Region::Prefix {
        space,
        role: name("review"),
        prefix: name(""),
    };
    let ended = live("ended", by("ana"), exact(), 0);
    let holds = [
        Hold::Live(live("prefix", by("ana"), prefix, 2)),
        Hold::Live(live("exact", by("bo"), exact(), 3)),
        Hold::Live(live(
            "registration",
            Holder::Principal(principal("cy")),
            exact(),
            1,
        )),
        Hold::Live(live("later", by("cy"), exact(), 5)),
        end::ended(&ended, Time(1), Ending::Release),
    ];

    let tried: Vec<&str> = turn::holders(&holds, &seat("review", "space"))
        .iter()
        .map(|binding| binding.id.0.as_str())
        .collect();

    assert_eq!(tried, ["exact", "later", "prefix"]);
}

/// A cursor keeps the furthest position on its seat's head its registration reported, as far as
/// the task it names; one of a task its author does not hold keeps nothing.
///
/// Scenario: ana sends `x` and `y` to bo, who takes both (§4.6). bo's cursor shows `task-2`, then
/// `task-1`; cy's cursor shows `task-1`.
///
/// Expected behavior:
/// - after `task-2`, bo's registration at `agent/bo` is kept as shown through 2;
/// - after `task-1`, it stays at 2, the furthest;
/// - cy's is heard and keeps nothing.
#[test]
fn a_cursor_keeps_the_furthest_position_its_registration_reported() {
    let mut world = World::new(&AGENTS, &[]);
    for content in ["x", "y"] {
        let mut stated = send(&seat("agent", "bo"), Vec::new());
        stated.content = munus_kernel::shape::ledger::Digest(content.to_owned());
        world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    }
    for id in ["task-1", "task-2"] {
        world.must(
            "bo",
            Some(seat("agent", "bo")),
            Stated::Take(Taking::Task(Id(id.to_owned()))),
        );
    }
    let show = |who: &str, task: &str| Show {
        credential: Credential(who.to_owned()),
        task: Id(task.to_owned()),
    };
    let key = (Id("hold-2".to_owned()), seat("agent", "bo"));
    let heard = world.signal::<Sight>(&show("bo", "task-2")).unwrap();
    assert!(matches!(heard.kept, Ok(Some(Signalled::Cursor { .. }))));
    assert_eq!(world.state.cursors.get(&key), Some(&Head(2)));
    world.signal::<Sight>(&show("bo", "task-1")).unwrap();
    assert_eq!(world.state.cursors.get(&key), Some(&Head(2)));
    assert_eq!(
        world
            .signal::<Sight>(&show("cy", "task-1"))
            .map(|heard| heard.kept),
        Ok(Ok(None))
    );
}

/// A release gives a task back to its seat, counted once towards the line of releases, landing
/// the take first for a holder of its seat; a stranger's is refused, and the twelfth stops as not
/// built.
///
/// Scenario: ana sends `x` to bo; bo releases it without taking it; cy releases it (§4.4, §4.5).
/// Then the task is put as released 11 times, bo takes it and releases it.
///
/// Expected behavior:
/// - bo's release records `take` then `release`, and the task is waiting, its releases 1, its
///   custody a former one that ended `released`;
/// - cy's release is refused `not_custodian`;
/// - the twelfth release stops as not built.
#[test]
fn a_release_gives_a_task_back_and_counts_towards_its_line() {
    let mut world = sent(&seat("agent", "bo"));
    let release = || Stated::Release(Releasing::Task(one()));
    let released = by(&mut world, "bo", release());
    assert_eq!(
        words(&released)
            .iter()
            .map(|(act, _)| *act)
            .collect::<Vec<_>>(),
        [Act::Take, Act::Release]
    );
    let found = world.task(&one()).cloned().unwrap();
    assert_eq!(task::position(&found), task::Position::Waiting);
    let history = task::history(&found);
    assert_eq!(history.releases, 1);
    assert_eq!(
        history.formers.last().map(|former| former.changed),
        Some(Changed::Released)
    );
    assert_eq!(
        by(&mut world, "cy", release()),
        Ok(Err(refusal("not_custodian")))
    );
    if let Some(munus_kernel::shape::ledger::Fact::Task(Task::Waiting(Waiting {
        history, ..
    }))) = world.state.facts.get_mut(&one())
    {
        history.releases = 11;
    }
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    assert_eq!(
        by(&mut world, "bo", release()),
        Err(NotBuilt(
            "the release that meets the line of releases: its `aside` served to the scope's `owner` seat"
        ))
    );
}

/// A pull fetching a task at its seat that another runtime holds is refused `not_held`.
///
/// Scenario: ana sends `x` to bo, who takes it (§4.6); the task's custody is then put as cy's
/// runtime at `agent/bo`; bo pulls `u` fetching it.
///
/// Expected behavior:
/// - the pull is refused `not_held`, and no turn is kept.
#[test]
fn a_pull_of_a_task_another_runtime_holds_is_refused_not_held() {
    let mut world = sent(&seat("agent", "bo"));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    if let Some(Fact::Task(Task::Taken(Taken { custody, .. }))) = world.state.facts.get_mut(&one())
    {
        custody.custodian = Custodian::Runtime(Runtime {
            principal: principal("cy"),
            seat: seat("agent", "bo"),
            incarnation: Generation(1),
        });
    }

    let heard = world.signal::<Fetch>(&pull("bo", "u", &["task-1"]));

    assert_eq!(code(&heard), Some("not_held".to_owned()));
    assert!(world.state.turns.is_empty());
}

/// A cursor of a task at a seat that parties hold keeps a position on that seat's head, under the
/// registration of the agent's seat that holds the task there; another holder's keeps nothing.
///
/// Scenario: ana sends `x` to `review/space`, which ana and bo each hold by a binding of their
/// agent's seat, and bo takes it as `agent/bo` (§4.4, §4.6). ana's cursor shows the task, then
/// bo's.
///
/// Expected behavior:
/// - ana's is heard and keeps nothing;
/// - bo's keeps `review/space` shown through 1 under bo's registration of `agent/bo`, and no
///   other cursor is kept.
#[test]
fn a_cursor_of_a_task_at_a_seat_that_parties_hold_keeps_the_position_of_the_agent_s_seat_s_registration()
 {
    let mut world = sent(&seat("review", "space"));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    let show = |who: &str| Show {
        credential: Credential(who.to_owned()),
        task: one(),
    };

    let other = world.signal::<Sight>(&show("ana")).unwrap();
    let kept = world.state.cursors.clone();
    world.signal::<Sight>(&show("bo")).unwrap();

    assert_eq!(other.kept, Ok(None));
    assert!(kept.is_empty());
    assert_eq!(
        world.state.cursors.into_iter().collect::<Vec<_>>(),
        [((Id("hold-2".to_owned()), seat("review", "space")), Head(1))]
    );
}

/// A cursor of a task at a seat its author attends but does not hold keeps nothing.
///
/// Scenario: ana sends `x` to bo, who does not take it (§4.6); bo's cursor shows the task.
///
/// Expected behavior:
/// - the cursor is heard and keeps nothing, and no cursor is kept for bo.
#[test]
fn a_cursor_of_a_task_its_author_does_not_hold_keeps_nothing() {
    let mut world = sent(&seat("agent", "bo"));

    let heard = world.signal::<Sight>(&Show {
        credential: Credential("bo".to_owned()),
        task: one(),
    });

    assert_eq!(heard.map(|heard| heard.kept), Ok(Ok(None)));
    assert!(world.state.cursors.is_empty());
}

/// A pull fetches only a task at the seat it pulls at: a task at a seat that parties hold, which
/// its puller took on as the agent's seat it pulls at, is not held there, as the model refuses it.
///
/// Scenario: ana sends `x` to `review/space`, which bo holds as `agent/bo`; bo takes it as
/// `agent/bo`, so its custodian is that agent's seat; bo pulls `u` at `agent/bo` fetching it
/// (§4.6).
///
/// Expected behavior:
/// - the pull is refused `not_held`, and no turn is kept.
#[test]
fn a_pull_of_a_task_at_another_seat_its_puller_took_as_the_seat_it_pulls_at_is_not_held() {
    let mut world = sent(&seat("review", "space"));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );

    let heard = world.signal::<Fetch>(&pull("bo", "u", &["task-1"]));

    assert_eq!(code(&heard), Some("not_held".to_owned()));
    assert!(world.state.turns.is_empty());
}
