// SPDX-License-Identifier: Apache-2.0
//! `MAP-011`, modules in one direction: a planted workspace where two
//! modules of one crate use each other, beside a parent and its child that
//! use each other, a pair whose circle a test's use alone would close, and
//! the same modules in a crate named `kernel`, which the lint leaves out.

use xtask::finding::Exit;

use crate::fake::{Fake, run};
use crate::map::{planted, replayed};

/// Two modules that use each other are one finding, naming both and a use of each.
///
/// Scenario: in a planted workspace, the modules `a` and `b` of `egress` use
/// each other, recorded from a real run of `verify --fast`.
///
/// Expected behavior:
/// - the run prints what the real run printed: one `MAP-011` finding, at the
///   use in `a`;
/// - it names both modules, the use of `b` in `a` and the use of `a` in `b`,
///   each at its line.
#[test]
fn two_modules_that_use_each_other_are_one_finding_that_names_both_and_a_use_of_each() {
    let case = include_str!("../cases/map/map-011.txt");

    assert_eq!(replayed(case), ["[MAP-011] crates/utils/egress/src/a.rs:4"]);
    let (_, printed) = planted(case);
    assert!(printed[0].contains(
        "The modules `a` and `b` of `egress` use each other: `a` uses `b` at line 4 of `crates/utils/egress/src/a.rs`, and `b` uses `a` at line 8 of `crates/utils/egress/src/b.rs`"
    ));
}

/// A parent and its child, a test's use, and the kernel make no cycle.
///
/// Scenario: in the same workspace, `c` and its child `d` use each other,
/// `e` uses `f` while `f` uses `e` in its tests alone, and the crate `kernel`
/// holds the same modules as `egress`, its own `a` and `b` among them.
///
/// Expected behavior:
/// - the real run printed one finding, the one of `egress`;
/// - each crate's sources hold those uses, as planted.
#[test]
fn a_parent_and_its_child_a_test_s_use_and_the_kernel_are_no_cycle() {
    let case = include_str!("../cases/map/map-011.txt");
    let (_, printed) = planted(case);

    assert_eq!(printed.len(), 1);
    for crate_folder in ["crates/utils/egress", "crates/contexts/plane/domain/kernel"] {
        for (file, holds) in [
            ("src/b.rs", "pub const AGAIN: u8 = crate::a::A;"),
            ("src/c/d.rs", "pub const D: u8 = super::BASE;"),
            ("src/e.rs", "use crate::f::F;"),
            ("src/f.rs", "    use crate::e::E;"),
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

/// A change to a Rust file alone runs the modules' lint and reads no manifest's rule.
///
/// Scenario: in git, the one changed path is a source file of the tool, on
/// the clean machine.
///
/// Expected behavior:
/// - `verify --fast` passes, and the stage `map` ran;
/// - `cargo metadata` is read twice, for the context and the doc tests'
///   graph, and never for the map's rules of the manifests.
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
    assert_eq!(fake.lines("cargo metadata").len(), 2);
}
