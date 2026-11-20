// SPDX-License-Identifier: Apache-2.0
//! Code written twice, the stage `jscpd`: a new exact copy in a second crate
//! fails, the same copy already at the base passes, a copy marked in place
//! with its reason passes, and a marker without a reason fails. Each case
//! under `cases/jscpd/` was recorded on a scratch git repository, run
//! through `cargo xtask verify --fast`; it is read and replayed as the known
//! findings' cases are. Where there is no base the stage judges nothing, and
//! says so.

use xtask::finding::Exit;

use crate::fake::{Fake, run};
use crate::known::{NONE, replayed};

#[test]
fn a_new_exact_copy_of_a_function_in_a_second_crate_is_found_against_the_base() {
    assert_eq!(
        replayed(include_str!("cases/jscpd/jscpd-new.txt")),
        ["[jscpd] crates/wire/src/lib.rs:87"]
    );
}

#[test]
fn the_same_copy_already_at_the_base_passes() {
    assert_eq!(replayed(include_str!("cases/jscpd/jscpd-old.txt")), NONE);
}

#[test]
fn a_copy_marked_in_place_with_its_reason_passes_and_one_without_a_reason_fails() {
    assert_eq!(
        replayed(include_str!("cases/jscpd/jscpd-accepted.txt")),
        NONE
    );
    assert_eq!(
        replayed(include_str!("cases/jscpd/jscpd-unreasoned.txt")),
        ["[jscpd] crates/wire/src/lib.rs:87"]
    );
}

#[test]
fn jscpd_is_given_the_commit_the_change_is_measured_from_and_leaves_out_the_tests() {
    let fake = Fake::clean().in_git("M\0crates/wire/src/lib.rs\0", "");

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines("jscpd --format"),
        [
            "jscpd --format rust --reporters json --output /r/target/xtask/jscpd --absolute --no-tips --ignore **/tests/** --baseline-from-ref 0123456789ab crates tools"
        ]
    );
}

#[test]
fn outside_git_the_stage_judges_nothing_and_says_so() {
    let fake = Fake::clean();

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(!fake.ran("jscpd --format"));
    assert!(
        run.err
            .iter()
            .any(|line| line.starts_with("note: `jscpd` ran in")
                && line.ends_with(
                    "The changed set is unknown, so no copy was judged against a base."
                ))
    );
}

#[test]
fn a_change_with_no_source_jscpd_reads_leaves_the_stage_out() {
    let fake = Fake::clean().in_git("M\0crates/cli/cli/tests/cli/main.rs\0", "");

    let run = run("verify --fast", &fake);

    assert!(!fake.ran("jscpd --format"));
    assert!(run.err.contains(
        &"note: `jscpd` did not run. The change touches no `.rs` file under `crates/` or `tools/` outside a `tests/` folder.".to_owned()
    ));
}
