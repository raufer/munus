// SPDX-License-Identifier: Apache-2.0
//! `MAP-011`, modules in one direction: a planted workspace where two
//! modules of one crate use each other, beside a parent and its child that
//! use each other, two tests' uses that would close a circle, and the same
//! modules in a crate named `kernel`, which the lint leaves out.

use xtask::finding::Exit;

use crate::fake::{Fake, run};
use crate::map::{planted, replayed};

#[test]
fn two_modules_that_use_each_other_are_one_finding_that_names_both_and_a_use_of_each() {
    let case = include_str!("../cases/map/map-011.txt");

    assert_eq!(replayed(case), ["[MAP-011] crates/utils/egress/src/a.rs:4"]);
    let (_, printed) = planted(case);
    assert!(printed[0].contains(
        "The modules `a` and `b` of `egress` use each other: `a` uses `b` at line 4 of `crates/utils/egress/src/a.rs`, and `b` uses `a` at line 8 of `crates/utils/egress/src/b.rs`"
    ));
}

#[test]
fn a_parent_and_its_child_a_test_s_use_and_the_kernel_are_no_cycle() {
    let case = include_str!("../cases/map/map-011.txt");
    let (_, printed) = planted(case);

    assert_eq!(printed.len(), 1);
    for crate_folder in ["crates/utils/egress", "crates/contexts/plane/domain/kernel"] {
        for (file, holds) in [
            ("src/b.rs", "pub const AGAIN: u8 = crate::a::A;"),
            ("src/c/d.rs", "pub const D: u8 = super::BASE;"),
            ("src/c.rs", "    use crate::b::B;"),
            ("src/b.rs", "    use crate::c::C;"),
        ] {
            let text = case
                .split(&format!("=== {crate_folder}/{file}\n"))
                .nth(1)
                .unwrap_or_default();
            assert!(
                text.lines().any(|line| line == holds),
                "{crate_folder}/{file}"
            );
        }
    }
}

#[test]
fn a_change_to_a_rust_file_alone_runs_the_modules_lint_and_reads_no_manifest_s_rule() {
    let fake = Fake::clean().in_git("M\0tools/xtask/src/lib.rs\0", "");

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(
        run.err
            .iter()
            .any(|line| line.starts_with("note: `map` ran in "))
    );
    // The context's and the doc tests' graph's; the map's own is not read.
    assert_eq!(fake.lines("cargo metadata").len(), 2);
}
