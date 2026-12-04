// SPDX-License-Identifier: Apache-2.0
//! Step 4 of the courier's pass (§8.2): the deadlines of tasks, after the ends of holds, in the
//! order of the revisions that made them, each the same entry as an act records of the same end
//! on its way (§8.1, step 4).

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::shape::ledger::{Amount, Digest, Id, Meter, Time};
use munus_kernel::shape::task::{Ending, Task};
use munus_kernel::shape::turn::Item;

use super::{end, ends, leased, registration};
use crate::saying::acts::{AGENTS, one, send};
use crate::saying::world::World;
use crate::talk::{name, seat};

/// ana's send to `to` of `said`, with a deadline of `deadline` and `budget`.
fn sent(world: &mut World, to: &str, said: &str, deadline: u64, budget: Vec<(Meter, Amount)>) {
    let mut stated = send(&seat("agent", to), budget);
    stated.deadline = Some(Time(deadline));
    stated.content = Digest(said.to_owned());
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
}

/// The id `task-n`.
fn task(n: u32) -> Id {
    Id(format!("task-{n}"))
}

/// A task whose deadline has come ends at the courier's pass as an act that names it ends it on
/// its way: closed `expired` at its deadline, its ending served to its sender, its budget closed.
///
/// Scenario: ana sent bo `task-1` at 0, with a deadline of 5 and a budget of 10 on `money`; the
/// courier passes at 6 (§1.5; §5; §8.2, step 4).
///
/// Expected behavior:
/// - the pass records one `end` of `task-1`, `expired`, due at 5 and recorded at 6;
/// - `task-1` is closed `expired` at 5, its ending is the last thing served to ana's head, and its
///   budget is no longer open.
#[test]
fn a_task_whose_deadline_has_come_ends_at_the_pass_as_an_act_on_it_would_end_it() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let money = Meter(name("money"));
    sent(&mut world, "bo", "x", 5, vec![(money.clone(), Amount(10))]);
    let before = world.state.entries.len();
    world.now = Time(6);

    world.react().expect("a pass built");

    assert_eq!(ends(&world, before), [end("expired", 5, 6, &one())]);
    assert!(matches!(world.task(&one()), Some(Task::Closed(closed))
        if closed.ending == Ending::Expired && closed.ended == Time(5)));
    let served = world
        .state
        .heads
        .get(&seat("agent", "ana"))
        .and_then(|served| served.last());
    assert_eq!(
        served.map(|served| (served.word, served.fact.clone())),
        Some((Item::Ending, one()))
    );
    assert!(
        world
            .state
            .budgets
            .get(&(one(), money))
            .is_some_and(|carried| !carried.open)
    );
}

/// Tasks whose deadlines a late pass meets end in the order of the revisions that made them,
/// whatever their deadlines and their ids.
///
/// Scenario: ana sent bo `task-1` at 0 with a deadline of 50, and cy `task-2` at 1 with a deadline
/// of 40; the courier passes late, at 60. In another space, ana sent bo eleven tasks at 0, each
/// with a deadline of 5, so that their ids, `task-1` to `task-11`, do not sort as they were made;
/// the courier passes at 6 (§8.2: "Within one kind, reactions follow the order of the revisions
/// that made the facts").
///
/// Expected behavior:
/// - the late pass ends `task-1`, due at 50, and then `task-2`, due at 40;
/// - the other ends the eleven in the order ana made them.
#[test]
fn tasks_a_late_pass_meets_end_in_the_order_they_were_made_whatever_their_deadlines_and_ids() {
    let mut late = World::new(&AGENTS, &AGENTS[..2]);
    sent(&mut late, "bo", "made first", 50, Vec::new());
    late.now = Time(1);
    sent(&mut late, "cy", "made second", 40, Vec::new());
    let before = late.state.entries.len();
    late.now = Time(60);

    late.react().expect("a pass built");

    assert_eq!(
        ends(&late, before),
        [
            end("expired", 50, 60, &task(1)),
            end("expired", 40, 60, &task(2))
        ]
    );

    let mut many = World::new(&AGENTS, &AGENTS[..2]);
    for n in 1..=11 {
        sent(&mut many, "bo", &format!("x{n}"), 5, Vec::new());
    }
    let before = many.state.entries.len();
    many.now = Time(6);

    many.react().expect("a pass built");

    let ended: Vec<Id> = ends(&many, before)
        .into_iter()
        .map(|(_, _, _, effects)| effects[0].fact.clone())
        .collect();
    assert_eq!(ended, (1..=11).map(task).collect::<Vec<_>>());
}

/// The ends of holds come before the deadlines of tasks: a registration that lapses as its task's
/// deadline passes returns the task to its seat before the task expires.
///
/// Scenario: under a lease of 10 that work breaks, ana and bo registered their agents' seats at 0;
/// ana sent bo `task-1` with a deadline of 10 and bo took it, both at 0; the courier passes at 12
/// (§8.2, steps 1 and 4).
///
/// Expected behavior:
/// - the pass records the `end` of ana's registration and of bo's, each
///   `lapsed` due at 10, and then the `end` of `task-1`, `expired` due at 10; `task-1` is closed
///   `expired`.
#[test]
fn a_registration_that_lapses_as_its_task_s_deadline_passes_returns_it_before_it_expires() {
    let mut world = leased(10, None, &["ana", "bo"]);
    let (ana, bo) = (registration(&world, "ana"), registration(&world, "bo"));
    sent(&mut world, "bo", "x", 10, Vec::new());
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    let before = world.state.entries.len();
    world.now = Time(12);

    world.react().expect("a pass built");

    assert_eq!(
        ends(&world, before),
        [
            end("lapsed", 10, 12, &ana),
            end("lapsed", 10, 12, &bo),
            end("expired", 10, 12, &one())
        ]
    );
    assert!(
        matches!(world.task(&one()), Some(Task::Closed(closed)) if closed.ending == Ending::Expired)
    );
}

/// A pass names every read it can at once: the revision and what is due; then each due hold's
/// role and the entries under the act that made each due task; then what each hold's lease reads;
/// then the tasks held under each hold whose end has come, together; and it decides.
///
/// Scenario: under a lease of 10 that work breaks, ana and bo registered at 0; ana sent bo
/// `task-1` with a deadline of 10 and bo took it; the courier passes at 12 (§8.2).
///
/// Expected behavior:
/// - its rounds are, by kind, `Revision Due`, then `Role Entries`, then `Worked
///   Worked`, then `Sourced Sourced`.
#[test]
fn a_pass_names_every_read_it_can_at_once() {
    let mut world = leased(10, None, &["ana", "bo"]);
    sent(&mut world, "bo", "x", 10, Vec::new());
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    world.now = Time(12);

    let rounds = world.passes();

    assert_eq!(
        crate::talk::kinds(&rounds),
        [
            "Revision Due",
            "Role Entries",
            "Worked Worked",
            "Sourced Sourced"
        ]
    );
}
