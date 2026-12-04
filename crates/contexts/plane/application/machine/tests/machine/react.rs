// SPDX-License-Identifier: Apache-2.0
//! The courier's pass through the machine (§8.2): what the kernel's `React` records of what has
//! fallen due, committed as one step; nothing, where nothing has; and nothing, where it stops.

use kernel::acts::Stated;
use kernel::shape::ledger::{Id, Outcome, Time};
use munus_machine::{Admission, Failed, Pass};

use crate::space::{World, agent, declare, declare_for, lines, register, send};

/// A space where the owner declared `agent` as `declared` and `bo` and `ana` each took a seat of
/// it, and ana sent bo `status?` at 0, with a deadline of 5.
fn sent(name: &str, declared: Stated) -> World {
    let mut world = World::new(name, lines());
    let mut status = send(agent("bo"), "status?");
    if let Stated::Send(send) = &mut status {
        send.deadline = Some(Time(5));
    }
    for (who, seat, stated) in [
        ("owner", None, declared),
        ("bo", None, register("bo")),
        ("ana", None, register("ana")),
        ("ana", Some(agent("ana")), status),
    ] {
        assert!(matches!(
            world.act(who, seat, stated),
            Ok(Admission::Landed { .. })
        ));
    }
    world
}

/// A pass commits what the kernel records of what has fallen due as one step, and a pass after
/// it finds nothing due and writes nothing.
///
/// Scenario: ana sent bo `status?` at 0 with a deadline of 5; the courier passes at 6, and again
/// at once (§5; §8.2, step 4).
///
/// Expected behavior:
/// - the first pass lands, and the ledger holds what it was and then the pass's one entry, the
///   plane's `end` of `task-1` under the id `end:task-1/expired:1:1`, due at 5;
/// - the second is quiet, and the ledger reads as after the first.
#[test]
fn a_pass_commits_what_fell_due_as_one_step_and_one_after_it_writes_nothing() {
    let world = sent("passed", declare());
    let before = world.ledger();
    world.at(6);

    let first = world.react();
    let after = world.ledger();
    let second = world.react();

    let Ok(Pass::Landed { reacted, .. }) = first else {
        panic!("not landed: {first:?}");
    };
    assert_eq!(after, [before, reacted.due.clone()].concat());
    let ended: Vec<_> = (reacted.due.iter())
        .map(|entry| (entry.id.clone(), entry.outcome))
        .collect();
    assert_eq!(
        ended,
        [(
            Id("end:task-1/expired:1:1".to_owned()),
            Outcome::Applied { due: Time(5) }
        )]
    );
    assert_eq!(second, Ok(Pass::Quiet));
    assert_eq!(world.ledger(), after);
}

/// A pass with nothing due is quiet, and writes nothing.
///
/// Scenario: ana sent bo `status?` at 0 with a deadline of 5; the courier passes at 4 (§8.2).
///
/// Expected behavior:
/// - the pass is quiet, and the ledger reads as before it.
#[test]
fn a_pass_with_nothing_due_is_quiet_and_writes_nothing() {
    let world = sent("quiet", declare());
    let before = world.ledger();
    world.at(4);

    let came = world.react();

    assert_eq!(came, Ok(Pass::Quiet));
    assert_eq!(world.ledger(), before);
}

/// A pass whose hold's end has come stops as not built, and writes nothing: the machine does not
/// answer which tasks a hold's end returns.
///
/// Scenario: the owner declared `agent` with a term of 3; bo and ana each took a seat, and ana
/// sent bo `status?` with a deadline of 5, all at 0; the courier passes at 6, when both holds and
/// the task have fallen due (§3.2; §8.2, steps 1 and 4).
///
/// Expected behavior:
/// - the pass stops as not built, naming `Sourced` once for each hold, and the ledger reads as
///   before it.
#[test]
fn a_pass_whose_hold_has_ended_stops_as_not_built_and_writes_nothing() {
    let world = sent("termed", declare_for(Some(3)));
    let before = world.ledger();
    world.at(6);

    let came = world.react();

    assert_eq!(
        came,
        Err(Failed::NotBuilt(
            "the machine answers no question `Sourced`, `Sourced`".to_owned()
        ))
    );
    assert_eq!(world.ledger(), before);
}
