// SPDX-License-Identifier: Apache-2.0
//! The kit through the machine: each vector of the floor `spec/passed.txt`, which the kernel's
//! driver passes (the stage `replay` of `cargo xtask verify` holds it), replayed through
//! `MachineDriver`. None fails but those [`KNOWN`] names, each as it says: each passes or stops as
//! not built, in its own words, so the machine's passes are among the kernel's. The floor is
//! replayed in eight parts, every eighth vector a part, so that each test is quick. The journey
//! of one message from its send to its ending must pass, so that a machine that stops every
//! vector does not hold the rest in silence. How many pass is held as no floor.

use std::path::Path;

use replay::form::{self, Vector};
use replay::replay::{Replayed, vector};

use super::MachineDriver;

/// The parts the floor is replayed in.
const PARTS: usize = 8;

/// The vector the machine must pass, which a machine that stops it fails.
const MUST_PASS: [&str; 1] = [
    "test_deliberate_mistakes__test_the_same_scenario_without_the_mistake_is_clean_p2_an_ending_that_leaves_the_task_open_",
];

/// The vectors that fail through the machine, each at its step, where the kernel's verdict holds
/// two entries of one author under one id: the take an act lands on its way, and the act. The
/// store refuses such a step (`id_recorded`, §9 clause 3); which of the two is mended is not the
/// machine's to choose, and a vector that passes here leaves this list.
const KNOWN: [(&str, usize, &str); 3] = [
    (
        "test_what_the_text_says_plainly__test_a_completion_report_or_release_on_a_handed_task_lands_the_take.2",
        8,
        "act release",
    ),
    (
        "test_what_the_text_says_plainly__test_a_message_joins_by_the_tasks_two_seats_and_not_by_principal",
        10,
        "act send",
    ),
    (
        "test_what_the_text_says_plainly__test_a_refusal_by_act_at_a_pool_lands_the_take_and_bars_a_second_copy",
        7,
        "act refuse",
    ),
];

/// The text of a file of the workspace, from its root.
fn file(path: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(path)).unwrap_or_default()
}

/// The names the floor holds, one a line, past its header.
fn floor() -> Vec<String> {
    file("spec/passed.txt")
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// The vector `name` of the kit.
fn kit(name: &str) -> Vector {
    form::read(&file(&format!("spec/vectors/{name}.jsonl"))).unwrap()
}

/// What came of each vector of the floor's part `part` through the machine that is neither a pass
/// nor a stop, but those [`KNOWN`] names: none, where the part holds.
fn wrong(part: usize) -> Vec<String> {
    let names = floor();
    assert!(names.len() > 400, "the floor holds {} names", names.len());
    let mut driver = MachineDriver::named(&format!("floor-{part}"));
    names
        .iter()
        .skip(part)
        .step_by(PARTS)
        .filter(|name| !KNOWN.iter().any(|(known, _, _)| known == name))
        .filter_map(|name| match vector(&mut driver, &kit(name)) {
            Replayed::Passed { .. } | Replayed::OutOfScope { .. } => None,
            failed @ Replayed::Failed { .. } => Some(format!("{name}: {failed:?}")),
        })
        .collect()
}

/// No vector of the floor's first part fails through the machine.
///
/// Scenario: the first of every eight vectors of `spec/passed.txt`, each replayed through the
/// machine, but those [`KNOWN`] names.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks.
#[test]
fn no_vector_of_the_floor_fails_through_the_machine_part_1() {
    assert_eq!(wrong(0), Vec::<String>::new());
}

/// No vector of the floor's second part fails through the machine.
///
/// Scenario: the second of every eight vectors of `spec/passed.txt`, each replayed through the
/// machine, but those [`KNOWN`] names.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks.
#[test]
fn no_vector_of_the_floor_fails_through_the_machine_part_2() {
    assert_eq!(wrong(1), Vec::<String>::new());
}

/// No vector of the floor's third part fails through the machine.
///
/// Scenario: the third of every eight vectors of `spec/passed.txt`, each replayed through the
/// machine, but those [`KNOWN`] names.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks.
#[test]
fn no_vector_of_the_floor_fails_through_the_machine_part_3() {
    assert_eq!(wrong(2), Vec::<String>::new());
}

/// No vector of the floor's fourth part fails through the machine.
///
/// Scenario: the fourth of every eight vectors of `spec/passed.txt`, each replayed through the
/// machine, but those [`KNOWN`] names.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks.
#[test]
fn no_vector_of_the_floor_fails_through_the_machine_part_4() {
    assert_eq!(wrong(3), Vec::<String>::new());
}

/// No vector of the floor's fifth part fails through the machine.
///
/// Scenario: the fifth of every eight vectors of `spec/passed.txt`, each replayed through the
/// machine, but those [`KNOWN`] names.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks.
#[test]
fn no_vector_of_the_floor_fails_through_the_machine_part_5() {
    assert_eq!(wrong(4), Vec::<String>::new());
}

/// No vector of the floor's sixth part fails through the machine.
///
/// Scenario: the sixth of every eight vectors of `spec/passed.txt`, each replayed through the
/// machine, but those [`KNOWN`] names.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks.
#[test]
fn no_vector_of_the_floor_fails_through_the_machine_part_6() {
    assert_eq!(wrong(5), Vec::<String>::new());
}

/// No vector of the floor's seventh part fails through the machine.
///
/// Scenario: the seventh of every eight vectors of `spec/passed.txt`, each replayed through the
/// machine, but those [`KNOWN`] names.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks.
#[test]
fn no_vector_of_the_floor_fails_through_the_machine_part_7() {
    assert_eq!(wrong(6), Vec::<String>::new());
}

/// No vector of the floor's eighth part fails through the machine.
///
/// Scenario: the eighth of every eight vectors of `spec/passed.txt`, each replayed through the
/// machine, but those [`KNOWN`] names.
///
/// Expected behavior:
/// - each passes, or stops where the machine has not built what it asks.
#[test]
fn no_vector_of_the_floor_fails_through_the_machine_part_8() {
    assert_eq!(wrong(7), Vec::<String>::new());
}

/// The vectors the floor holds that the store refuses fail through the machine as [`KNOWN`] says.
///
/// Scenario: each vector [`KNOWN`] names, which the floor holds, replayed through the machine.
/// In each, the act lands a take on its way, and the kernel writes both entries under the act's
/// own id, which the store refuses for one author twice (`id_recorded`).
///
/// Expected behavior:
/// - each fails at its line, where the driver raises the store's refusal of its act;
/// - so a vector that passes leaves the list, and none leaves it in silence.
#[test]
fn the_vectors_the_store_refuses_fail_through_the_machine_at_their_step() {
    let names = floor();
    let mut driver = MachineDriver::named("known");
    for (name, line, act) in KNOWN {
        assert!(names.iter().any(|named| named == name), "{name}");
        let Replayed::Failed { line: at, mismatch } = vector(&mut driver, &kit(name)) else {
            panic!("{name} does not fail");
        };
        assert_eq!(
            (at, mismatch.why),
            (line, format!("the driver raised: {act}: Store(IdRecorded)")),
            "{name}"
        );
    }
}

/// The journey of one message, from its send to its ending, passes through the machine.
///
/// Scenario: the vector of the floor in which the owner declares `agent`, three principals take a
/// seat each, one sends to another, who takes and answers it, and the plane ends the task,
/// replayed through the machine.
///
/// Expected behavior:
/// - it passes, at every one of its steps.
#[test]
fn the_journey_of_one_message_passes_through_the_machine() {
    let journey = kit(MUST_PASS[0]);
    let steps = journey.steps.len();

    let came = vector(&mut MachineDriver::named("journey"), &journey);

    assert!(steps > 4, "{steps}");
    assert_eq!(came, Replayed::Passed { steps });
}
