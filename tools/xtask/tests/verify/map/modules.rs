// SPDX-License-Identifier: Apache-2.0
//! `MAP-011`, modules in one direction: a planted workspace where three
//! modules of one crate form a knot, the third joining it through the
//! root's glob and a use inside a function's body, beside a parent and its
//! child that use each other, a pair whose circle a test's use alone would
//! close, and the same modules in a crate named `kernel`, which the lint
//! leaves out.

use xtask::finding::Exit;

use crate::fake::{Fake, heads, run};
use crate::map::{planted, replayed};

/// The case of the knot.
const CASE: &str = include_str!("../cases/map/map-011.txt");

/// Each use that lies on a knot is a finding of its own, naming the whole knot.
///
/// Scenario: in a planted workspace, `a` of `egress` uses `b` in a leaf of a
/// group on its own line, `b` uses `a` by a path in its code and `g` by a
/// `use` in a function's body, and `g` uses `a` through the root's glob;
/// recorded from a real run of `verify --fast`.
///
/// Expected behavior:
/// - the run exits 1;
/// - the run prints what the real run printed: one `MAP-011` finding at each
///   of the four uses;
/// - the finding at the use of `g` names the way back through `a`, and the
///   knot of `a`, `b` and `g`.
#[test]
fn each_use_that_lies_on_a_knot_is_a_finding_of_its_own_naming_the_whole_knot() {
    assert_eq!(
        replayed(CASE),
        [
            "[MAP-011] crates/utils/egress/src/a.rs:5",
            "[MAP-011] crates/utils/egress/src/b.rs:8",
            "[MAP-011] crates/utils/egress/src/b.rs:13",
            "[MAP-011] crates/utils/egress/src/g.rs:7",
        ]
    );
    let (_, printed) = planted(CASE);
    assert!(printed[2].contains(
        "`b` uses `g` here, and `g` leads back to it (`g` uses `a` at line 7 of `crates/utils/egress/src/g.rs`, then `a` uses `b` at line 5 of `crates/utils/egress/src/a.rs`): `a`, `b` and `g` of `egress` each reach the others"
    ));
}

/// A row admits the one use it records, and a module that joins the knot is a finding of its own.
///
/// Scenario: the same workspace, judged with a list of known findings that
/// holds the two uses between `a` and `b` alone, as if their circle had been
/// listed before `g` joined it.
///
/// Expected behavior:
/// - the run prints the two uses that bring `g` into the knot, and no other.
#[test]
fn a_row_admits_the_one_use_it_records_and_a_module_that_joins_the_knot_is_a_finding_of_its_own() {
    let (fake, _) = planted(CASE);
    let fake = fake.with_file(
        "/r/known.toml",
        "[MAP-011]\n\"crates/utils/egress/src/a.rs: b::B,\" = \"the circle of `a` and `b`\"\n\"crates/utils/egress/src/b.rs: pub const AGAIN: u8 = crate::a::A;\" = \"the circle of `a` and `b`\"\n",
    );

    let joined = run("verify --fast", &fake);

    assert_eq!(
        heads(&joined.out),
        [
            "[MAP-011] crates/utils/egress/src/b.rs:13",
            "[MAP-011] crates/utils/egress/src/g.rs:7",
        ]
    );
}

/// A parent and its child, a test's use, and the kernel make no knot.
///
/// Scenario: in the same workspace, `c` and its child `d` use each other,
/// `e` uses `f` while `f` uses `e` in its tests alone, and the crate `kernel`
/// holds the same modules as `egress`, its own knot of `a`, `b` and `g`
/// among them.
///
/// Expected behavior:
/// - the real run printed the four findings of `egress` and none other;
/// - each crate's sources hold those uses, as planted.
#[test]
fn a_parent_and_its_child_a_test_s_use_and_the_kernel_make_no_knot() {
    let (_, printed) = planted(CASE);

    assert_eq!(printed.len(), 4);
    assert!(
        printed
            .iter()
            .all(|line| line.starts_with("[MAP-011] crates/utils/egress/"))
    );
    for crate_folder in ["crates/utils/egress", "crates/contexts/plane/domain/kernel"] {
        for (file, holds) in [
            ("src/b.rs", "pub const AGAIN: u8 = crate::a::A;"),
            ("src/c/d.rs", "pub const D: u8 = super::BASE;"),
            ("src/e.rs", "use crate::f::F;"),
            ("src/f.rs", "    use crate::e::E;"),
            ("src/g.rs", "use super::*;"),
        ] {
            let text = CASE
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
/// - `verify --fast` exits 0;
/// - `verify --fast` passes, and the stage `map` ran;
/// - `cargo metadata --no-deps` is read twice, for the context and the doc
///   tests' graph, and never for the map's rules of the manifests.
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
    assert_eq!(
        fake.lines("cargo metadata --format-version 1 --no-deps")
            .len(),
        2
    );
}
