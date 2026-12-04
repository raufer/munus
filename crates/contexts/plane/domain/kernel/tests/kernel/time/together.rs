// SPDX-License-Identifier: Apache-2.0
//! What an act records where two things fall due together on its way (§8.1, step 4; §8.2): the
//! end of a hold that gives back the task the act names, then that task's end at its deadline; and
//! a task's expiry that passes the budget of the task above it.

use munus_kernel::acts::{Stated, Taking, Witnessed};
use munus_kernel::saying::cost::Cost;
use munus_kernel::saying::on::Report;
use munus_kernel::saying::parent::Said as Turned;
use munus_kernel::saying::task::{self, Position};
use munus_kernel::shape::act::Act;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Amount, Digest, Effect, Fact, Id, Meter, Outcome, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::parties::Principal;
use munus_kernel::shape::seats::{Hold, Holder, Region, Seat};
use munus_kernel::shape::task::{Changed, Ending, Task};

use crate::saying::acts::{AGENTS, bare, one, send};
use crate::saying::world::World;
use crate::talk::{name, seat};

/// The task `task-2`.
fn two() -> Id {
    Id("task-2".to_owned())
}

/// The meter `money`.
fn money() -> Meter {
    Meter(name("money"))
}

/// Returns a space in which bo registered `agent/bo` and bound `review/space`, ana sent `x` to
/// `review/space` and `y` to `agent/bo`, each with a deadline of 5, and bo took both at 0, `task-1`
/// under his binding and `task-2` under his registration; then the role `term` states a term of 5.
fn both_due_at_five(term: &str) -> World {
    let mut world = World::new(&AGENTS, &["bo"]);
    for (to, said) in [(seat("review", "space"), "x"), (seat("agent", "bo"), "y")] {
        let mut stated = send(&to, Vec::new());
        stated.deadline = Some(Time(5));
        stated.content = Digest(said.to_owned());
        world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    }
    for id in [one(), two()] {
        world.must(
            "bo",
            Some(seat("agent", "bo")),
            Stated::Take(Taking::Task(id)),
        );
    }
    if let Some(role) = world.state.roles.get_mut(&name(term)) {
        role.term = Some(Time(5));
    }
    world
}

/// The id of the live hold of exactly `at` that `holder` holds.
fn live_hold(world: &World, holder: &Holder, at: &Seat) -> Id {
    world
        .state
        .facts
        .values()
        .find_map(|fact| match fact {
            Fact::Hold(Hold::Live(live))
                if live.holder == *holder && live.region == Region::Seat(at.clone()) =>
            {
                Some(live.id.clone())
            }
            Fact::Hold(_)
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_) => None,
        })
        .unwrap()
}

/// The plane's `end`s from the entry `from` on, each as its word, its outcome and what it names.
fn ends_from(world: &World, from: usize) -> Vec<(Said, Outcome, Vec<Effect>)> {
    world.state.entries[from..]
        .iter()
        .filter(|entry| entry.act == Act::Reaction(Reaction::End))
        .map(|entry| {
            (
                entry.declared.said[0].clone(),
                entry.outcome,
                entry.effects.clone(),
            )
        })
        .collect()
}

/// An act on a task whose hold ends on its way records the task's end at its deadline on the task
/// as that hold's end gave it back.
///
/// Scenario: bo took `task-1` at `review/space` under his binding, and `task-2` at `agent/bo` under
/// his registration, both at 0, each task with a deadline of 5; a role then states a term of 5. At
/// 5 bo acts on a task whose hold is of that role: a report on `task-2` and a cost of 1 on
/// `money` on it, where `agent` states the term; a report on `task-1`, where `review` does (§3.3,
/// rule 5; §5; §8.1, step 4; §8.2: a hold's end comes before a task's deadline). What varies is the
/// act and the role.
///
/// Expected behavior:
/// - the reports and the cost on `task-2` are refused `not_holder`, the report on `task-1`
///   `not_custodian`;
/// - the plane records the end of the hold by its term, then the task's end at its deadline, each
///   `expired` and due at 5;
/// - the task is closed `expired` at 5, and its last custody ended as returned at 5, when the hold's
///   end gave it back.
#[test]
fn an_act_on_a_task_whose_hold_ends_on_its_way_expires_it_as_the_hold_s_end_gave_it_back() {
    let bo = || Holder::Principal(Principal(name("bo")));
    let report = |task| {
        Stated::Report(Report {
            task,
            completion: false,
        })
    };
    let cost = Stated::Witness(Witnessed::Cost(Cost {
        task: two(),
        meter: money(),
        amount: Amount(1),
    }));
    let cases = [
        (
            "agent",
            report(two()),
            two(),
            bo(),
            seat("agent", "bo"),
            "not_holder",
        ),
        (
            "agent",
            cost,
            two(),
            bo(),
            seat("agent", "bo"),
            "not_holder",
        ),
        (
            "review",
            report(one()),
            one(),
            Holder::Seat(seat("agent", "bo")),
            seat("review", "space"),
            "not_custodian",
        ),
    ];

    for (term, stated, named, holder, held, code) in cases {
        let mut world = both_due_at_five(term);
        let hold = live_hold(&world, &holder, &held);
        world.now = Time(5);
        let before = world.state.entries.len();

        let came = world.act("bo", Some(seat("agent", "bo")), stated.clone());

        assert!(
            matches!(&came, Ok(Err(refusal)) if refusal.code == name(code)),
            "{stated:?}: {came:?}"
        );
        let due = Outcome::Applied { due: Time(5) };
        assert_eq!(
            ends_from(&world, before),
            vec![
                (bare("expired"), due, vec![Effect::from(hold)]),
                (bare("expired"), due, vec![Effect::from(named.clone())]),
            ],
            "{stated:?}"
        );
        let standing = world.task(&named).map(|found| {
            let closed = match found {
                Task::Closed(closed) => Some((closed.ending, closed.ended)),
                Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_) => None,
            };
            let last = task::history(found).formers.last();
            (closed, last.map(|former| (former.changed, former.ended)))
        });
        assert_eq!(
            standing,
            Some((
                Some((Ending::Expired, Time(5))),
                Some((Changed::Returned, Time(5)))
            )),
            "{stated:?}"
        );
    }
}

/// An expiry that passes the budget above its task carries that task among what fell due, in the
/// verdict of the act that recorded it.
///
/// Scenario: ana sent bo `x` with 10 on `money`; bo took `task-1` and, in his turn `u`, sent cy
/// `part` with 4 on `money` and a deadline of 5, allotted under `task-1`; cy took `task-2` and
/// recorded a cost of 12 on it, past its own budget. At 6 cy records a cost of 1 on `task-2`, on
/// whose way it expires, and what it used then counts at `task-1` (§1.5; §5; §8.1, step 4; §1.1:
/// an entry's effects name every fact it moves, and a verdict carries each).
///
/// Expected behavior:
/// - the cost is admitted, after the plane's `end` of `task-2` and its `overrun` on `money`, which
///   names `task-1`;
/// - its verdict carries `task-2` closed and `task-1` as it stands, in that order, then the cost's
///   own `task-2`.
#[test]
fn an_expiry_that_passes_the_budget_above_carries_its_task_among_what_fell_due() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), vec![(money(), Amount(10))])),
    );
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    world.pull("bo", &seat("agent", "bo"), "u", &[&one()]);
    let mut part = send(&seat("agent", "cy"), vec![(money(), Amount(4))]);
    part.turn = Some(Turned::Turn(name("u")));
    part.content = Digest("part".to_owned());
    part.deadline = Some(Time(5));
    world.must("bo", Some(seat("agent", "bo")), Stated::Send(part));
    world.must(
        "cy",
        Some(seat("agent", "cy")),
        Stated::Take(Taking::Task(two())),
    );
    let spend = |amount| {
        Stated::Witness(Witnessed::Cost(Cost {
            task: two(),
            meter: money(),
            amount: Amount(amount),
        }))
    };
    world.must("cy", Some(seat("agent", "cy")), spend(12));
    world.now = Time(6);

    let verdict = world.must("cy", Some(seat("agent", "cy")), spend(1));

    assert_eq!(
        verdict
            .entries()
            .map(|entry| (entry.act, entry.effects.clone()))
            .collect::<Vec<_>>(),
        [
            (Act::Reaction(Reaction::End), vec![Effect::from(two())]),
            (Act::Reaction(Reaction::Overrun), vec![Effect::from(one())]),
            (Act::Witness, vec![Effect::from(two())]),
        ]
    );
    let carried: Vec<(Id, Position)> = verdict
        .facts
        .iter()
        .filter_map(|fact| match fact {
            Fact::Task(found) => Some((task::id(found).clone(), task::position(found))),
            Fact::Hold(_)
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_) => None,
        })
        .collect();
    assert_eq!(
        carried,
        [
            (two(), Position::Closed),
            (one(), Position::Taken),
            (two(), Position::Closed),
        ]
    );
}
