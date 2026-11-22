// SPDX-License-Identifier: Apache-2.0
//! Work under a hold (§3.2): an act on a task held under a binding whose lease work breaks starts
//! the lease's silence again, which the kernel keeps no time of yet, so it stops as not built.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Stated, Taking};
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::on::Report;
use munus_kernel::saying::send::Send;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::ledger::{Digest, Time};
use munus_kernel::shape::seats::{Breaks, Eligible, Lease};

use crate::saying::acts::one;
use crate::saying::world::{Came, World};
use crate::talk::{declaration, name, seat};

/// Returns the owner's declaration of `review` under `lease`, no heartbeat keeping it alive.
fn review(lease: Option<Lease>) -> Stated {
    let mut review = declaration();
    review.keys = false;
    review.eligible = Some(Eligible::Any);
    review.lease = lease;
    review.keepalive = Some(false);
    Stated::Rule(Rule::Role {
        name: name("review"),
        declaration: review,
    })
}

/// Returns what bo's take of the task sent to `review/space` came to, and then what his report on
/// it and his take of the earlier deadline ana offers came to, `review` declared under `first` and
/// declared again under `then` after the offer: bo and ana each register their own agent's seat,
/// bo binds `review/space` as `agent/bo`, and ana sends `x` there.
fn under(first: Option<Lease>, then: Option<Lease>) -> (Came, Came, Came) {
    let mut world = World::default();
    let agent = Stated::Rule(Rule::Role {
        name: name("agent"),
        declaration: declaration(),
    });
    world.must("owner", None, agent);
    world.must("owner", None, review(first));
    let take = |at: &str, point: &str| {
        Stated::Take(Taking::Seat(Take {
            seat: seat(at, point),
            incarnation: None,
        }))
    };
    world.must("bo", None, take("agent", "bo"));
    world.must("ana", None, take("agent", "ana"));
    world.must("bo", Some(seat("agent", "bo")), take("review", "space"));
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(Send {
            to: seat("review", "space"),
            content: Digest("x".to_owned()),
            deadline: None,
            expires: None,
            budget: Vec::new(),
            turn: None,
            parent: None,
        }),
    );
    let taken = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    world
        .act(
            "ana",
            Some(seat("agent", "ana")),
            Stated::Amend(Amend {
                task: one(),
                deadline: Time(100),
            }),
        )
        .ok();
    if first != then {
        world.must("owner", None, review(then));
    }
    let reported = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Report(Report {
            task: one(),
            completion: false,
        }),
    );
    let amended = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Amendment(one())),
    );
    (taken, reported, amended)
}

/// An act on a task held under a binding whose lease work breaks stops as not built, after what
/// fell due on the binding, whether it would land the take or is its custodian's; under no lease,
/// or a lease that presence breaks, it is admitted.
///
/// Scenario: bo binds `review/space` as `agent/bo`, and ana sends `x` there; bo takes the task,
/// ana offers an earlier deadline, and bo reports on the task and takes the offer, as `agent/bo`
/// (§3.2, work under a hold; §4.4; §7; §8.1, step 4). What
/// varies is `review`'s lease: one of 100 seconds that work breaks; none at the take and that one
/// at the report, declared between them; one of no silence that work breaks, which has run out by
/// the act's time; none; and one of no silence that presence breaks, bo's registration attending
/// `agent/bo`.
///
/// Expected behavior:
/// - under a lease of 100 that work breaks, the take, which lands nobody's task, stops as not
///   built, naming work under a hold whose lease work breaks;
/// - declared under it after the take, the report by the task's custodian and his take of the
///   offered deadline stop in the same words;
/// - under a lease of no silence that work breaks, the binding has run out by the take, which
///   records its end first and, no longer holding the task's seat, is refused `not_holder`;
/// - under no lease, and under a lease that presence breaks, the take, the report and the take of
///   the offered deadline are admitted.
#[test]
fn an_act_on_a_task_held_under_a_binding_whose_lease_work_breaks_stops_as_not_built() {
    let lease = |silence: u64, breaks: Breaks| {
        Some(Lease {
            silence: Time(silence),
            breaks,
        })
    };
    let work = Err(NotBuilt("work under a hold whose lease work breaks"));

    let (by_work, _, _) = under(lease(100, Breaks::Work), lease(100, Breaks::Work));
    let (taken_before, reported_after, amended_after) = under(None, lease(100, Breaks::Work));
    let (run_out, _, _) = under(lease(0, Breaks::Work), lease(0, Breaks::Work));
    let admitted = [
        under(None, None),
        under(lease(0, Breaks::Presence), lease(0, Breaks::Presence)),
    ];

    assert_eq!(by_work, work);
    assert!(matches!(taken_before, Ok(Ok(_))), "{taken_before:?}");
    assert_eq!(reported_after, work);
    assert_eq!(amended_after, work);
    assert_eq!(
        run_out,
        Ok(Err(munus_kernel::shape::machine::Refusal {
            code: name("not_holder"),
            rule: None,
            values: munus_kernel::shape::machine::Values::None,
        }))
    );
    for (taken, reported, amended) in admitted {
        assert!(matches!(taken, Ok(Ok(_))), "{taken:?}");
        assert!(matches!(reported, Ok(Ok(_))), "{reported:?}");
        assert!(matches!(amended, Ok(Ok(_))), "{amended:?}");
    }
}
