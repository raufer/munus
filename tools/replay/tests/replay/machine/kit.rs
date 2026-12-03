// SPDX-License-Identifier: Apache-2.0
//! The kit through the machine: each vector of the floor `spec/passed.txt`, which the kernel's
//! driver passes, replayed through `MachineDriver`. None fails but those [`KNOWN`] names, each as
//! it says: each passes or stops as not built, in its own words. So the machine's passes are among
//! the kernel's. The vectors the
//! machine must pass are named, the journey of one message from its send to its ending first, so
//! that a machine that stops every vector does not hold the rest in silence. How many pass is
//! held as no floor; the workspace's tests print nothing, so a failure of that hold names it.

use std::path::Path;

use replay::form;
use replay::kernel::KernelDriver;
use replay::replay::{Replayed, vector};

use super::MachineDriver;

/// The vectors the machine passes, which a machine that stops them fails.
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

/// Whether the vector `name` fails at `line` as [`KNOWN`] says, the store refusing its act.
fn known(name: &str, line: usize, why: &str) -> bool {
    KNOWN.iter().any(|(named, at, act)| {
        *named == name
            && *at == line
            && why == format!("the driver raised: {act}: Store(IdRecorded)")
    })
}

/// The names the floor holds, one a line, past its header.
fn floor() -> Vec<String> {
    file("spec/passed.txt")
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// The vector `name` of the kit, replayed through the driver of the kernel and of the machine.
fn both(name: &str) -> (Replayed, Replayed) {
    let text = file(&format!("spec/vectors/{name}.jsonl"));
    let read = form::read(&text).unwrap();
    (
        vector(&mut KernelDriver, &read),
        vector(&mut MachineDriver, &read),
    )
}

/// Scenario: every vector of the floor, which the kernel's driver passes, is replayed through the
/// machine. A vector the machine fails, or passes where the kernel does not, is named with what
/// came of it on each.
#[test]
fn no_vector_the_kernel_passes_fails_through_the_machine() {
    let names = floor();
    assert!(names.len() > 400, "the floor holds {} names", names.len());
    let mut wrong = Vec::new();
    let mut passed = Vec::new();
    let mut met = Vec::new();
    for name in &names {
        let (kernel, machine) = both(name);
        match (&kernel, &machine) {
            (Replayed::Passed { .. }, Replayed::Passed { .. }) => passed.push(name.clone()),
            (_, Replayed::Failed { line, mismatch }) if known(name, *line, &mismatch.why) => {
                met.push(name.as_str());
            }
            (_, Replayed::OutOfScope { .. }) => {}
            (Replayed::Failed { .. } | Replayed::OutOfScope { .. }, Replayed::Passed { .. })
            | (_, Replayed::Failed { .. }) => {
                wrong.push(format!("{name}: {kernel:?} / {machine:?}"));
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
    assert_eq!(met, KNOWN.map(|(name, _, _)| name));
    for name in MUST_PASS {
        assert!(
            passed.iter().any(|named| named == name),
            "{name}, not among the {} the machine passes",
            passed.len()
        );
    }
}

/// Scenario: the journey of one message, from its send to its ending, replayed through the
/// machine, passes each of its steps.
#[test]
fn the_journey_of_one_message_passes_through_the_machine() {
    let (kernel, machine) = both(MUST_PASS[0]);

    assert_eq!(machine, kernel);
    assert!(
        matches!(machine, Replayed::Passed { steps } if steps > 4),
        "{machine:?}"
    );
}
