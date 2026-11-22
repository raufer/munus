// SPDX-License-Identifier: Apache-2.0
//! P2, P4 and P11 held on walks drawn from a seed, each step an act through admission over a
//! space that answers from its own state (§11).

use munus_kernel::acts::{Stated, Taking, Witnessed};
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::cost::Cost;
use munus_kernel::saying::on::{Refuse, Report};
use munus_kernel::saying::send::Send;
use munus_kernel::saying::task;
use munus_kernel::shape::ledger::{Amount, Digest, Id, Meter, Time};

use crate::ledger::seeded::Seeded;
use crate::saying::properties::{p2, p4, p11};
use crate::saying::world::World;
use crate::talk::{name, seat};

/// How many walks, and how many acts each makes.
const WALKS: u64 = 120;
const STEPS: usize = 40;

/// The agents of a walk; the first two also hold `review/space`.
const AGENTS: [&str; 3] = ["ana", "bo", "cy"];

/// Makes one act drawn from `seeded` in `world`: a send, with a budget or none, to an agent's
/// seat or to `review/space`; a take of a task; a report on it or a completion; an answer; a
/// refusal, with a reason of a class or of none; a cancel; an amendment of its deadline; a cost;
/// or a turn pulled, shown and attended. Who makes it, and on which task, are drawn too.
fn step(world: &mut World, seeded: &mut Seeded) {
    let who = *seeded.pick(&AGENTS).unwrap_or(&"ana");
    let me = seat("agent", who);
    let ids: Vec<Id> = world
        .tasks()
        .iter()
        .map(|found| task::id(found).clone())
        .collect();
    let task = seeded
        .pick(&ids)
        .cloned()
        .unwrap_or_else(|| Id("task-0".to_owned()));
    let to = match seeded.below(4) {
        0 => seat("review", "space"),
        _ => seat("agent", seeded.pick(&AGENTS).unwrap_or(&"bo")),
    };
    let stated = match seeded.below(10) {
        0 | 1 => Stated::Send(Send {
            to,
            content: Digest(format!("{}", seeded.below(3))),
            deadline: None,
            expires: None,
            budget: if seeded.one_in(2) {
                vec![(Meter(name("money")), Amount(seeded.amount(20)))]
            } else {
                Vec::new()
            },
            turn: None,
            parent: None,
        }),
        2 => Stated::Take(Taking::Task(task)),
        3 => Stated::Report(Report {
            task,
            completion: seeded.one_in(2),
        }),
        4 => Stated::Answer(task),
        5 => Stated::Refuse(Refuse {
            task,
            reason: seeded.one_in(4).then(|| name("busy")),
        }),
        6 => Stated::Cancel(task),
        7 => Stated::Amend(Amend {
            task,
            deadline: Time(seeded.below(3) * 1_000_000),
        }),
        8 => Stated::Witness(Witnessed::Cost(Cost {
            task,
            meter: Meter(name("money")),
            amount: Amount(seeded.amount(8) - 1),
        })),
        _ => {
            let held: Vec<&Id> = ids
                .iter()
                .filter(|id| world.task(id).is_some_and(|found| task::to(found) == &me))
                .collect();
            let turn = format!("turn-{}", world.acts);
            world.pull(who, &me, &turn, &held);
            world.shown_through(who, &me);
            Stated::Attend(name(&turn))
        }
    };
    let _ = world.act(who, Some(me), stated);
}

/// On walks of acts through admission drawn from a seed, P2, P4 and P11 hold after every step.
///
/// Scenario: 120 walks, each from its own seed, of 40 acts each in a space of three agents, two
/// of which hold `review/space` (§4.4 to §4.6, §11): sends with a budget or none, takes, reports
/// and completions, answers, refusals with a reason of a class or of none, cancels, amendments,
/// costs, and turns pulled, shown and attended, each by an agent and on a task drawn from the seed;
/// each act is admitted, refused or stops as not built, and is folded by the kernel's `apply`.
///
/// Expected behavior:
/// - after each step, every open task is with the plane or one custodian under a hold, has no
///   ending, and every closed task has exactly one (P2);
/// - no closed task changes, and no task ends twice (P4);
/// - no task is `working` without an agent's act on it that takes it on (P11);
/// - the walks reach more than 100 closed tasks and more than 20 at work.
#[test]
fn on_a_walk_through_admission_p2_p4_and_p11_hold_after_every_step() {
    let mut reached = (0, 0);
    for seed in 0..WALKS {
        let mut seeded = Seeded::new(seed);
        let mut world = World::new(&AGENTS, &AGENTS[..2]);
        for at in 0..STEPS {
            let before = world.state.clone();
            step(&mut world, &mut seeded);
            let broke = p2(&world.state)
                .and_then(|()| p4(&before, &world.state))
                .and_then(|()| p11(&world.state));
            assert_eq!(broke, Ok(()), "seed {seed}, step {at}");
        }
        for found in world.tasks() {
            match task::position(found) {
                task::Position::Closed => reached.0 += 1,
                task::Position::Working => reached.1 += 1,
                task::Position::Gated
                | task::Position::Waiting
                | task::Position::Taken
                | task::Position::InputRequired
                | task::Position::SetAside => {}
            }
        }
    }
    assert!(
        reached.0 > 100 && reached.1 > 20,
        "the walks reached {reached:?}"
    );
}
