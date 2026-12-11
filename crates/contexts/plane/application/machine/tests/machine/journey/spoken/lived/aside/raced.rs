// SPDX-License-Identifier: Apache-2.0
//! A step on the task at its line that lands while the pull that sets it aside is made: its
//! sender's cancel, or its expiry by the courier. Wherever it lands, what the pull answers and the
//! turn it keeps agree, and the showing that a session's death then counts follows the answer.

use kernel::project::{Seen, Thing};
use kernel::saying::turn;
use kernel::shape::ledger::{Id, Name};
use munus_machine::{Acted, Failed, Heard};
use wire::Refusal;

use super::super::super::moved::{acting, lands, position};
use super::super::super::signals::{pulling, signalled};
use super::super::super::who;
use super::{SECOND, die, poisoned, session};
use crate::moving::Point;
use crate::space::{World, agent, answered};

/// What lands on `task-1` while the pull is made, through another machine on the same store.
#[derive(Clone, Copy, Debug)]
enum Landing {
    /// Ana's `cancel` of it.
    Cancel,
    /// A courier's pass past its deadline, which ends it `expired`.
    Expiry,
}

/// A space at the time `at` where two of bo's sessions in a row died showing `task-1`, ana sent
/// bo `task-2`, which he took, and his third session died showing both.
fn three_died(place: &str, at: u64) -> World {
    let world = poisoned(place);
    die(&world, 1..3, &["task-1"]);
    lands(&world, "ana", SECOND);
    lands(&world, "bo", &acting("bo", "b3", "take", "task-2", ""));
    die(&world, 3..4, &["task-1", "task-2"]);
    world.at(at);
    world
}

/// Arms `landing` on `world`'s store at `point`, made through another machine on that store.
fn arm(world: &World, point: Point, landing: Landing) {
    let another = world.another();
    world.machine.store().arm(point, move || match landing {
        Landing::Cancel => {
            let line = acting("ana", "m1", "cancel", "task-1", "");
            let cancel = serde_json::from_str(&line).unwrap();
            let canceled = answered(another.act(&who("ana"), &cancel));
            assert!(matches!(canceled, Ok(Acted::Receipt(_))), "{canceled:?}");
        }
        Landing::Expiry => {
            let passed = answered(another.react());
            assert!(passed.is_ok(), "{passed:?}");
        }
    });
}

/// The pull of both tasks into `fourth`.
fn fourth() -> String {
    pulling("fourth", &["task-1", "task-2"])
}

/// The tasks a pull's answer shows, by their ids, in its order; none for a refusal `not_held`.
fn shown_by(heard: &Result<Heard, Failed>) -> Vec<String> {
    match heard {
        Ok(Heard::Kept(kept)) => {
            let line = serde_json::to_value(kept).unwrap();
            let shown = line["pull"]["shown"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            (shown.iter())
                .filter_map(|each| each["task"].as_str().map(str::to_owned))
                .collect()
        }
        Ok(Heard::Refused { refusal, rule }) => {
            assert_eq!((refusal, rule), (&Refusal::not_held(), &None));
            Vec::new()
        }
        Err(failed) => panic!("the pull failed: {failed:?}"),
    }
}

/// The tasks the turn `fourth` fetched, as the store keeps it; none where no such turn fetched
/// `task-2`, the one task it may fetch.
fn kept_by_fourth(world: &World) -> Vec<String> {
    (world.shown("task-2").iter())
        .filter(|kept| turn::key(kept).2 == Name("fourth".to_owned()))
        .flat_map(|kept| {
            turn::fetched(kept)
                .iter()
                .map(|fetched| fetched.task.0.clone())
        })
        .collect()
}

/// The showings in a row of `task-2`, as ana, who sent it, reads them.
fn showings(world: &World) -> u32 {
    match world.read("ana", agent("ana"), Thing::Task(Id("task-2".to_owned()))) {
        Ok(Seen::Task { showings, .. }) => showings,
        other => panic!("task-2 did not read: {other:?}"),
    }
}

/// Holds, wherever `landing` lands while bo's fourth session pulls both tasks at the time `at`,
/// that the pull's answer and the turn it keeps agree, and that the showings counted once that
/// session dies follow the answer: before each of the reads an undisturbed pull makes, and before
/// its commit, where the pull, decided already, is moved and refused.
fn agree(landing: Landing, at: u64) {
    let quiet = three_died(&format!("raced-quiet-{landing:?}"), at);
    let before = quiet.machine.store().reads();
    let undisturbed = shown_by(&signalled(&quiet, "bo", &fourth()));
    let reads = quiet.machine.store().reads() - before;
    assert_eq!(undisturbed, ["task-2"], "{landing:?}");

    for window in (0..reads).map(Point::Read).chain([Point::Commit]) {
        let place = format!("raced-{landing:?}-{window:?}");
        let world = three_died(&place, at);
        arm(&world, window, landing);

        let heard = signalled(&world, "bo", &fourth());
        let kept = kept_by_fourth(&world);
        lands(&world, "bo", &session(5));

        let shown = shown_by(&heard);
        assert_eq!(position(&world, "task-1"), "closed", "{place}");
        assert_eq!(shown, kept, "{place}");
        assert_eq!(
            showings(&world),
            1 + u32::from(!shown.is_empty()),
            "{place}"
        );
        if window == Point::Commit {
            assert!(shown.is_empty(), "{place}");
        }
    }
}

/// Wherever its sender's cancel of the task at the line lands while the pull is made, the pull's
/// answer and the turn it keeps agree, and the showings counted follow the answer.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: through the wire, two of bo's sessions in a row die showing `task-1`, and his third
/// session dies showing `task-1` and `task-2`. His fourth pulls both into `fourth`, and ana's
/// `cancel` of `task-1` lands, through another machine, before one of that pull's reads, or
/// before its commit. Then his fourth session dies too.
///
/// Expected behavior:
/// - wherever it lands, `task-1` reads `closed` after the pull;
/// - the tasks the pull's answer shows are the tasks its turn `fourth` keeps: `task-2`, or none
///   where the pull is refused `not_held`;
/// - once the fourth session has died, `task-2` counts one showing more than the third session's
///   where the answer showed it, and none more where it did not;
/// - landing before the pull's commit, after it was decided, the cancel moves the pull, which is
///   refused `not_held` and keeps no turn.
#[test]
fn the_answer_and_the_turn_kept_agree_wherever_a_cancel_of_the_task_at_the_line_lands() {
    agree(Landing::Cancel, 0);
}

/// Wherever the courier's pass that ends the task at the line `expired` lands while the pull is
/// made, the pull's answer and the turn it keeps agree, and the showings counted follow the
/// answer.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: as for a cancel, but at the deadline of `task-1`, and in the cancel's place a
/// courier's pass, through another machine, which ends `task-1` `expired`.
///
/// Expected behavior:
/// - wherever it lands, `task-1` reads `closed` after the pull;
/// - the tasks the pull's answer shows are the tasks its turn `fourth` keeps: `task-2`, or none
///   where the pull is refused `not_held`;
/// - once the fourth session has died, `task-2` counts one showing more than the third session's
///   where the answer showed it, and none more where it did not;
/// - landing before the pull's commit, the pass moves the pull, which is refused `not_held` and
///   keeps no turn.
#[test]
fn the_answer_and_the_turn_kept_agree_wherever_the_courier_s_expiry_of_the_task_lands() {
    agree(Landing::Expiry, 7_200);
}
