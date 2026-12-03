// SPDX-License-Identifier: Apache-2.0
//! The recorded cases of `ci kept`, each from a real run of the job's own
//! steps on a scratch repository with no remote: the base listed once, in
//! `cases/kept/base.txt`, and each change beside it, judged by the tool
//! built from that change. A case is sections, each `=== <title>`, a
//! newline, its body as the run met it, and a newline; `=== end` closes it.
//! `$ <command line>` is what a program answered, its exit on the body's
//! first line; `<path> from $ <line>` is a file that the line of the job's
//! step wrote; `ci kept` is what the run printed. The machine answers with
//! them, and the run here must print what the real one printed.
//!
//! What keeps them true: each file's line is a line of the job's listing
//! step, as `REQUIRED` states it, so a change to that line fails here until
//! the cases are recorded again; and the base was listed by the nextest that
//! the tool pins.

use xtask::ci::shape::required::REQUIRED;
use xtask::finding::Exit;

use super::{Machine, kept};

/// The base's lists, recorded once for every case.
const BASE: &str = include_str!("../cases/kept/base.txt");

/// The tool's manifest, whose pins name the nextest the base was listed by.
const MANIFEST: &str = include_str!("../../../Cargo.toml");

/// Each section of a recorded case: its title and its body.
fn sections(case: &str) -> Vec<(&str, &str)> {
    case.strip_prefix("=== ")
        .unwrap_or(case)
        .split("\n=== ")
        .map(|section| section.split_once('\n').unwrap_or((section, "")))
        .filter(|(title, _)| *title != "end")
        .collect()
}

/// The machine of a case and the base's lists, the commit the base was
/// listed at, what the run printed, and the exit it earned.
fn recorded(case: &str) -> (Machine, String, Vec<String>, Exit) {
    let (mut files, mut answers) = (Vec::new(), Vec::new());
    let (mut against, mut printed, mut exit) = (String::new(), Vec::new(), Exit::Clean);
    for (title, body) in sections(BASE).into_iter().chain(sections(case)) {
        if let Some(header) = title.strip_prefix("case ") {
            let line = header.split('`').nth(1).unwrap_or_default();
            line.rsplit(' ')
                .next()
                .unwrap_or_default()
                .clone_into(&mut against);
            exit = match header.rsplit(' ').next() {
                Some("0") => Exit::Clean,
                Some("1") => Exit::Findings,
                _ => Exit::ToolFailed,
            };
        } else if title == "ci kept" {
            printed = body.lines().map(str::to_owned).collect();
        } else if let Some(command) = title.strip_prefix("$ ") {
            let (code, stdout) = body.split_once('\n').unwrap_or((body, ""));
            let code = code
                .strip_prefix("exit ")
                .and_then(|code| code.parse().ok())
                .unwrap_or(-1);
            answers.push((command.to_owned(), code, stdout.to_owned()));
        } else if let Some((path, _)) = title.split_once(" from $ ") {
            files.push((path.to_owned(), body.to_owned()));
        }
    }
    (Machine::new(files, answers), against, printed, exit)
}

/// Replays a case through `ci kept` and returns what it printed, after
/// holding that it printed and exited as the real run did.
fn replayed(case: &str) -> Vec<String> {
    let (machine, against, printed, exit) = recorded(case);

    let run = kept_at(&machine, &against);

    assert_eq!(run.1, printed);
    assert_eq!(run.0, exit);
    printed
}

/// Runs `ci kept` on the recorded folders, which the job writes under
/// `$RUNNER_TEMP/lists`, recorded as `/t/lists`.
fn kept_at(machine: &Machine, against: &str) -> (Exit, Vec<String>) {
    let (exit, printed, _) = kept(machine, against, "/t/lists/base", "/t/lists/change");
    (exit, printed)
}

/// A test left out by one line of the runner's configuration, with no
/// source changed, is `TEST-016`.
///
/// Scenario: the recorded change adds to `[profile.verify]` of
/// `tools/xtask/nextest.toml` a `default-filter` that leaves out the host's
/// test `a_closed_pipe_on_a_success_exits_one_with_a_note`, and no commit
/// carries a trailer; the rule on sources reads no file it changes.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it is one finding, at `crates/hosts/munus/tests/munus/main.rs:1`, that
///   the change's runner leaves the test out by `default-filter`.
#[test]
fn a_test_left_out_by_a_line_of_the_runner_s_configuration_is_test_016() {
    let printed = replayed(include_str!("../cases/kept/filtered.txt"));

    assert!(
        printed.len() == 1
            && printed.iter().all(|line| line.starts_with(
                "[TEST-016] crates/hosts/munus/tests/munus/main.rs:1: The change's runner lists the test `a_closed_pipe_on_a_success_exits_one_with_a_note` of `munus::munus` and leaves it out by `default-filter`"
            )),
        "{printed:?}"
    );
}

/// The same line of configuration, with the trailer that names the test,
/// passes.
///
/// Scenario: the same recorded change, whose commit carries
/// `Test-Change: crates/hosts/munus/tests/munus/main.rs::a_closed_pipe_on_a_success_exits_one_with_a_note`
/// and a reason.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn the_same_line_with_the_trailer_that_names_the_test_passes() {
    assert_eq!(
        replayed(include_str!("../cases/kept/filtered-named.txt")),
        Vec::<String>::new()
    );
}

/// A renamed test is answered by the one trailer that the rule on sources
/// reads for its old name.
///
/// Scenario: the recorded change renames the wire's test
/// `tests::the_eight_classes_are_numbered_zero_to_seven_with_the_contract_s_meanings`
/// of `crates/wire/src/exit.rs`, and its commit carries the trailer that
/// `TEST-016`'s fix prints for the old name, with a reason.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_renamed_test_is_answered_by_the_rule_on_sources_own_trailer() {
    assert_eq!(
        replayed(include_str!("../cases/kept/renamed.txt")),
        Vec::<String>::new()
    );
}

/// Each recorded list was written by a line of the job's listing step, and
/// the base by the nextest that the tool pins.
///
/// Scenario: the base's recording and the three cases, and the lines of the
/// job `kept`'s steps that list the base and the change, as `REQUIRED`
/// states them.
///
/// Expected behavior:
/// - each file of `/t/lists/base` was written by a line of the base's step,
///   and each of `/t/lists/change` by a line of the change's;
/// - every case holds a list of nextest and the base holds the one model;
/// - the base's `cargo nextest --version` names the pin of `cargo-nextest`.
#[test]
fn each_recorded_list_was_written_by_a_line_of_the_job_and_the_pinned_nextest() {
    let step = |name: &str| {
        REQUIRED
            .iter()
            .flat_map(|(_, steps)| steps.iter())
            .find(|step| step.name == name)
            .map_or_else(Vec::new, |step| step.script.to_vec())
    };
    let (base, change) = (
        step("List the tests at the base"),
        step("List the tests in the change"),
    );
    let cases = [
        BASE,
        include_str!("../cases/kept/filtered.txt"),
        include_str!("../cases/kept/filtered-named.txt"),
        include_str!("../cases/kept/renamed.txt"),
    ];
    let mut written = Vec::new();
    for case in cases {
        for (title, _) in sections(case) {
            if let Some((path, line)) = title.split_once(" from $ ") {
                let lines = if path.starts_with("/t/lists/base/") {
                    &base
                } else {
                    &change
                };
                written.push((path.to_owned(), lines.contains(&line)));
            }
        }
    }
    let pin = MANIFEST
        .lines()
        .find_map(|line| line.strip_prefix("cargo-nextest = \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or("no pin");
    let version = sections(BASE)
        .into_iter()
        .find(|(title, _)| *title == "$ cargo nextest --version")
        .map(|(_, body)| body.lines().nth(1).unwrap_or_default().to_owned());

    assert!(written.iter().all(|(_, held)| *held), "{written:?}");
    assert_eq!(
        written
            .iter()
            .filter(|(path, _)| path.ends_with("nextest.json"))
            .count(),
        cases.len()
    );
    assert_eq!(
        written
            .iter()
            .filter(|(path, _)| path.starts_with("/t/lists/base/models/"))
            .count(),
        1
    );
    assert_eq!(
        version
            .as_deref()
            .map(|line| line.starts_with(&format!("cargo-nextest {pin} "))),
        Some(true)
    );
}
