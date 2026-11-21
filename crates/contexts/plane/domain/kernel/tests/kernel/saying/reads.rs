// SPDX-License-Identifier: Apache-2.0
//! What an ending moves of the budgets above, and what a task's and a turn's reads say of
//! showings and of a turn's registration (§1.5, §4.5, §4.6).

use munus_kernel::acts::{Stated, Taking, Witnessed};
use munus_kernel::project::{Seen, Thing};
use munus_kernel::saying::cost::Cost;
use munus_kernel::saying::on::Report;
use munus_kernel::saying::parent::Said;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ledger::{Amount, Digest, Fact, Generation, Id, Meter, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::seats::Hold;
use munus_kernel::shape::turn::Turn;

use crate::saying::acts::{AGENTS, bare, by, one, send, words};
use crate::saying::world::World;
use crate::talk::{name, seat};

/// A child's ending gives back what was allotted to it above, in place of what it used, and
/// records an overrun at a budget above that its use then passes, in the ending's step.
///
/// Scenario: ana sends bo `x` with 10 on `money`; bo takes it and, in its turn `u`, sends cy
/// `part` with 4 on `money`, allotted under `task-1` (§1.5). cy takes `task-2` and records a cost
/// of 12 on it, past its own budget; then cy completes it.
///
/// Expected behavior:
/// - before the ending, 4 is allotted under `task-1` and nothing used;
/// - the completion records `report`, the plane's `end`, and then an `overrun` on `money`;
/// - after it, nothing is allotted under `task-1`, 12 is used, and its overrun is recorded.
#[test]
fn a_child_s_ending_moves_the_budget_above_and_records_its_overrun() {
    let money = || Meter(name("money"));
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
    part.turn = Some(Said::Turn(name("u")));
    part.content = Digest("part".to_owned());
    world.must("bo", Some(seat("agent", "bo")), Stated::Send(part));
    let two = Id("task-2".to_owned());
    world.must(
        "cy",
        Some(seat("agent", "cy")),
        Stated::Take(Taking::Task(two.clone())),
    );
    let above = |world: &World| {
        let kept = world.state.budgets.get(&(one(), money())).cloned().unwrap();
        (kept.allotted.0, kept.used.0, kept.overrun)
    };
    let cost = Stated::Witness(Witnessed::Cost(Cost {
        task: two.clone(),
        meter: money(),
        amount: Amount(12),
    }));
    world.must("cy", Some(seat("agent", "cy")), cost);
    assert_eq!(above(&world), (4, 0, false));
    let completion = Stated::Report(Report {
        task: two,
        completion: true,
    });
    assert_eq!(
        words(&by(&mut world, "cy", completion)),
        [
            (Act::Report, vec![bare("report")]),
            (Act::Reaction(Reaction::End), vec![bare("completed")]),
            (Act::Reaction(Reaction::Overrun), vec![bare("money")]),
        ]
    );
    assert_eq!(above(&world), (0, 12, true));
}

/// A task's read counts its showings in a row, those whose turn ended unfinished since the last
/// that finished, and a turn's read is open only while its registration is live at its
/// incarnation and within its hour.
///
/// Scenario: ana sends bo `x`; bo takes it; bo's turns `a` and `b` fetch it in turn, and the clock
/// moves an hour on, so both ended unfinished (§4.5, §4.6). Then a turn `c` fetches it and bo
/// reports on it while `c` is open. Apart, a turn kept under bo's registration at incarnation 2,
/// though bo's registration is at 1, is read.
///
/// Expected behavior:
/// - an hour on, `task-1` reads 2 showings, and the turn `a` reads as not open;
/// - after the report in `c`, it reads 0 showings, `c` having finished for it, and `c` reads as
///   open;
/// - the turn at incarnation 2 reads as not open.
#[test]
fn a_task_s_showings_count_turns_ended_unfinished_and_a_turn_reads_open_while_it_is() {
    let bo = seat("agent", "bo");
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&bo, Vec::new())),
    );
    world.must("bo", Some(bo.clone()), Stated::Take(Taking::Task(one())));
    world.pull("bo", &bo, "a", &[&one()]);
    world.pull("bo", &bo, "b", &[&one()]);
    let showings = |world: &World| {
        let seen = world.seen("ana", &seat("agent", "ana"), Thing::Task(one()));
        let Seen::Task { showings, .. } = seen else {
            panic!("no task read: {seen:?}");
        };
        showings
    };
    let registration = |world: &World| match world.state.facts.get(&Id("hold-2".to_owned())) {
        Some(Fact::Hold(Hold::Live(live))) => live.id.clone(),
        other => panic!("no registration: {other:?}"),
    };
    let open = |world: &World, turn: &str, incarnation: u64| {
        let thing = Thing::Turn(registration(world), Generation(incarnation), name(turn));
        let seen = world.seen("bo", &bo, thing);
        let Seen::Turn { open, .. } = seen else {
            panic!("no turn read: {seen:?}");
        };
        open
    };
    world.now = Time(60 * 60);
    assert_eq!(showings(&world), 2);
    assert!(!open(&world, "a", 1));
    world.pull("bo", &bo, "c", &[&one()]);
    let report = Stated::Report(Report {
        task: one(),
        completion: false,
    });
    world.must("bo", Some(bo.clone()), report);
    assert_eq!(showings(&world), 0);
    assert!(open(&world, "c", 1));
    let mut later = world.state.turns.values().next().cloned().unwrap();
    if let Turn::Open(turn) = &mut later {
        turn.incarnation = Generation(2);
        turn.opened = world.now;
    }
    world
        .state
        .turns
        .insert(munus_kernel::saying::turn::key(&later), later);
    assert!(!open(&world, "a", 2));
}
