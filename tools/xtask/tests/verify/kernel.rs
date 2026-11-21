// SPDX-License-Identifier: Apache-2.0
//! What holds the kernel: its build for a target with no `std` (the stage
//! `wasm32v1-none`), a rest pattern over fields that can be named
//! (`clippy::rest_pattern_accessible_field`, denied in the kernel) and a
//! position read by a catch-all (`SUM-001`), and a use across the kernel's
//! folders against their order (`MAP-009`), each with a case that must fail;
//! and `doctor` on the target that `rust-toolchain.toml` names. Each case
//! under `cases/kernel/` was recorded on a scratch git repository, a copy of
//! the tree with one planted fault or its control, run through `cargo xtask
//! verify --fast`; it is read and replayed as the known findings' cases are.

use xtask::doctor::toolchain::TARGET;
use xtask::finding::Exit;

use crate::fake::{Fake, TOOLCHAIN, exits, run};
use crate::known::{NONE, replayed};

/// The kernel's own source, which denies the lint on rest patterns.
const KERNEL: &str = include_str!("../../../../crates/contexts/plane/domain/kernel/src/lib.rs");
/// The toolchain file, which names the target.
const TOOLCHAIN_FILE: &str = include_str!("../../../../rust-toolchain.toml");

/// A use of `std` in the kernel fails its build for the target, at its line.
///
/// Scenario: a recorded change makes the kernel use `std`, at the 19th line of
/// its `lib.rs`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `[E0463]` finding at `crates/contexts/plane/domain/kernel/src/lib.rs:19`.
#[test]
fn a_use_of_std_in_the_kernel_fails_its_build_for_the_target_at_its_line() {
    assert_eq!(
        replayed(include_str!("cases/kernel/no-std-std.txt")),
        ["[E0463] crates/contexts/plane/domain/kernel/src/lib.rs:19"]
    );
}

/// A dependency added to the kernel is `MAP-004`, and one that needs `std` fails its build.
///
/// Scenario: a recorded change adds `memchr`, which needs `std`, to the
/// kernel's dependencies.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two findings, in order: `[E0463]` at
///   `crates/contexts/plane/domain/kernel/Cargo.toml:1`, since the dependency
///   does not build for the target, and `MAP-004` at line 21, the
///   dependency's line.
#[test]
fn a_dependency_added_to_the_kernel_is_map_004_and_one_that_needs_std_fails_its_build() {
    assert_eq!(
        replayed(include_str!("cases/kernel/no-std-dependency.txt")),
        [
            "[E0463] crates/contexts/plane/domain/kernel/Cargo.toml:1",
            "[MAP-004] crates/contexts/plane/domain/kernel/Cargo.toml:21",
        ]
    );
}

/// A change to the kernel that builds with no `std` passes.
///
/// Scenario: a recorded change to a file of the kernel's `shape` that builds
/// with no `std`.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_change_to_the_kernel_that_builds_with_no_std_passes() {
    assert_eq!(
        replayed(include_str!("cases/kernel/no-std-control.txt")),
        NONE
    );
}

/// A rest pattern over fields that can be named is refused in the kernel.
///
/// Scenario: a recorded change destructures a struct of the kernel's `shape`
/// with `..` over fields that can be named.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `[clippy::rest_pattern_accessible_field]` finding at
///   `crates/contexts/plane/domain/kernel/src/shape/task.rs:172`;
/// - the kernel's own source denies that lint at its top.
#[test]
fn a_rest_pattern_over_fields_that_can_be_named_is_refused_in_the_kernel() {
    assert_eq!(
        replayed(include_str!("cases/kernel/rest-pattern.txt")),
        [
            "[clippy::rest_pattern_accessible_field] crates/contexts/plane/domain/kernel/src/shape/task.rs:172"
        ]
    );
    assert!(KERNEL.contains("#![deny(clippy::rest_pattern_accessible_field)]"));
}

/// A position read by `matches!` or by `if let … else` is `SUM-001`.
///
/// Scenario: a recorded change reads two positions in the kernel's `shape`,
/// one by `matches!` and one by `if let … else`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two `SUM-001` findings, in order, at
///   `crates/contexts/plane/domain/kernel/src/shape/task.rs:172` and at line
///   178.
#[test]
fn a_position_read_by_matches_or_by_if_let_else_is_sum_001() {
    assert_eq!(
        replayed(include_str!("cases/kernel/sum-001.txt")),
        [
            "[SUM-001] crates/contexts/plane/domain/kernel/src/shape/task.rs:172",
            "[SUM-001] crates/contexts/plane/domain/kernel/src/shape/task.rs:178",
        ]
    );
}

/// A toolchain file that stops naming the target is `PIN-001`, and one that names it passes.
///
/// Scenario: two recorded changes to `rust-toolchain.toml`: one takes
/// `wasm32v1-none` out of its `targets`, and the other changes the file and
/// still names it.
///
/// Expected behavior:
/// - the first's replay prints what the real run printed, and exits 1, with
///   one `PIN-001` finding at `rust-toolchain.toml:7`;
/// - the second's replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_toolchain_file_that_stops_naming_the_target_is_pin_001_at_its_table_and_one_that_names_it_passes()
 {
    assert_eq!(
        replayed(include_str!("cases/kernel/toolchain-unnamed.txt")),
        ["[PIN-001] rust-toolchain.toml:7"]
    );
    assert_eq!(
        replayed(include_str!("cases/kernel/toolchain-control.txt")),
        NONE
    );
}

/// `doctor` finds a toolchain file that does not name the target.
///
/// Scenario: `rust-toolchain.toml` names its `channel`, and no `targets`.
///
/// Expected behavior:
/// - `doctor` exits 1;
/// - its one finding is `PIN-001` at `rust-toolchain.toml:1`, which says that
///   `targets` does not name `wasm32v1-none`, which the stage `wasm32v1-none`
///   builds `munus-kernel` for, with the fix to add it;
/// - the compiler was not asked for the target's folder.
#[test]
fn doctor_finds_a_toolchain_file_that_does_not_name_the_target() {
    let fake = Fake::clean().with_file(TOOLCHAIN, "[toolchain]\nchannel = \"1.100.0\"\n");

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] rust-toolchain.toml:1: `targets` of `rust-toolchain.toml` does not name `wasm32v1-none`, which the stage `wasm32v1-none` builds `munus-kernel` for, so rustup does not install it with the toolchain. — fix: Add `targets = [\"wasm32v1-none\"]` under `[toolchain]` in `rust-toolchain.toml`, or add `\"wasm32v1-none\"` to the list that `targets` holds."
        ]
    );
    assert!(!fake.ran("--print target-libdir"));
}

/// The toolchain file names the target that the kernel builds for.
///
/// Scenario: the root `rust-toolchain.toml`, as the tree holds it.
///
/// Expected behavior:
/// - the targets it names are the one target that `doctor` holds the kernel's
///   build to, `wasm32v1-none`, and no other.
#[test]
fn the_toolchain_file_names_the_target_that_the_kernel_builds_for() {
    let targets = xtask::doctor::toolchain::targets(TOOLCHAIN_FILE);

    assert_eq!(targets, [TARGET]);
}

/// A toolchain file that names the target, and a folder of its crates other
/// than the fake's own, which holds nothing until a test puts a file there.
const NAMED: &str = "[toolchain]\nchannel = \"1.100.0\"\ntargets = [\"wasm32v1-none\"]\n";
const LIBDIR: &str = "/other/lib/rustlib/wasm32v1-none/lib";

/// `doctor` finds a target that the toolchain file names and the compiler has not installed.
///
/// Scenario: `rust-toolchain.toml` names `wasm32v1-none` in its `targets`, and
/// the compiler gives as the target's folder one that holds nothing.
///
/// Expected behavior:
/// - `doctor` exits 1;
/// - its one finding is `PIN-001` at `rust-toolchain.toml:3`, the line of
///   `targets`, which says that the target is not installed for the compiler
///   in use, with the fix to add it with `rustup target add wasm32v1-none` or
///   to remove it from `targets`.
#[test]
fn doctor_finds_a_target_the_toolchain_file_names_and_the_compiler_has_not_installed() {
    let fake = Fake::clean()
        .with_file(TOOLCHAIN, NAMED)
        .answering("--print target-libdir", exits(0, &format!("{LIBDIR}\n")));

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] rust-toolchain.toml:3: The target `wasm32v1-none` that `targets` names is not installed for the compiler in use: `rustc --print target-libdir --target wasm32v1-none` names a folder that holds nothing. — fix: Install it with `rustup target add wasm32v1-none`. Or remove it from `targets` in `rust-toolchain.toml` in the change that stops building for it."
        ]
    );
}

/// `doctor` passes a target whose crates are installed.
///
/// Scenario: `rust-toolchain.toml` names `wasm32v1-none` in its `targets`, and
/// the target's folder that the compiler gives holds `libcore.rlib`.
///
/// Expected behavior:
/// - `doctor` exits 0 and prints no finding;
/// - the compiler was asked once for the folder of `wasm32v1-none`, with
///   `rustc --print target-libdir --target wasm32v1-none`.
#[test]
fn doctor_passes_a_target_whose_crates_are_installed() {
    let fake = Fake::clean()
        .with_file(TOOLCHAIN, NAMED)
        .with_file(&format!("{LIBDIR}/libcore.rlib"), "")
        .answering("--print target-libdir", exits(0, &format!("{LIBDIR}\n")));

    let run = run("doctor", &fake);

    assert_eq!((run.exit, run.out), (Exit::Clean, Vec::<String>::new()));
    assert_eq!(
        fake.lines("--print target-libdir"),
        ["rustc --print target-libdir --target wasm32v1-none"]
    );
}

/// A module of the kernel's `shape` that uses another of its folders is `MAP-009`.
///
/// Scenario: a recorded change gives a module of `shape` a function that calls
/// a function of the folder `saying`, at the 172nd line of `shape/task.rs`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `MAP-009` finding, at `crates/contexts/plane/domain/kernel/src/shape/task.rs:172`.
#[test]
fn a_module_of_shape_that_uses_another_folder_is_map_009() {
    assert_eq!(
        replayed(include_str!("cases/kernel/map-009-shape.txt")),
        ["[MAP-009] crates/contexts/plane/domain/kernel/src/shape/task.rs:172"]
    );
}

/// A section's folder that uses a decider's is `MAP-009`, under the lint that its second rule
/// names.
///
/// Scenario: a recorded change gives the folder `seats`, §3's, a constant of the decider
/// `admit`, §8.1's, at the 44th line of `seats/read.rs`; the rule that holds it is ast-grep's
/// `MAP-009-sections`, whose `metadata` names the lint `MAP-009`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `MAP-009` finding, at `crates/contexts/plane/domain/kernel/src/seats/read.rs:44`.
#[test]
fn a_section_s_folder_that_uses_a_decider_s_is_map_009() {
    assert_eq!(
        replayed(include_str!("cases/kernel/map-009-section.txt")),
        ["[MAP-009] crates/contexts/plane/domain/kernel/src/seats/read.rs:44"]
    );
}

/// A section's folder that uses another section's passes.
///
/// Scenario: a recorded change gives the folder `rules`, §6's, a function that reads a
/// constant of the folder `saying`, §4's.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_section_s_folder_that_uses_another_section_s_passes() {
    assert_eq!(
        replayed(include_str!("cases/kernel/map-009-control.txt")),
        NONE
    );
}

/// `MAP-009` is no lint that the list of known findings may hold, nor is its second rule's own
/// id.
///
/// Scenario: the stages whose findings `known.toml` may hold, asked for the lint `MAP-009` and
/// for `MAP-009-sections`, ast-grep's own id of its second rule.
///
/// Expected behavior:
/// - no stage produces either for the list.
#[test]
fn map_009_is_no_lint_that_the_list_of_known_findings_may_hold() {
    assert_eq!(
        (
            xtask::known::list::producer_of("MAP-009"),
            xtask::known::list::producer_of("MAP-009-sections")
        ),
        (None, None)
    );
}

/// Each rule that holds `MAP-009` names it as the lint of its findings.
///
/// Scenario: the four committed rules of `MAP-009` under `rules/ast-grep/rules/`: on `shape`
/// below its root file; on `shape/mod.rs`, whose id for ast-grep is its own; on the sections'
/// folders, whose id is its own too; and on the kernel's root file, `src/lib.rs`, with its own.
///
/// Expected behavior:
/// - the first names `MAP-009` as its id's lint, the second `MAP-009` for its id
///   `MAP-009-shape-root`, the third `MAP-009` for its id `MAP-009-sections`, and the fourth
///   `MAP-009` for its id `MAP-009-root`.
#[test]
fn each_rule_that_holds_map_009_names_it_as_the_lint_of_its_findings() {
    let rules = [
        include_str!("../../src/rules/ast-grep/rules/map-009.yml"),
        include_str!("../../src/rules/ast-grep/rules/map-009-shape-root.yml"),
        include_str!("../../src/rules/ast-grep/rules/map-009-sections.yml"),
        include_str!("../../src/rules/ast-grep/rules/map-009-root.yml"),
    ];

    assert_eq!(
        rules.map(xtask::rules::structural::lint_of),
        [
            Some(("MAP-009".to_owned(), "MAP-009".to_owned())),
            Some(("MAP-009-shape-root".to_owned(), "MAP-009".to_owned())),
            Some(("MAP-009-sections".to_owned(), "MAP-009".to_owned())),
            Some(("MAP-009-root".to_owned(), "MAP-009".to_owned())),
        ]
    );
}

/// A path outside the form that `MAP-009` admits is refused, however it is spelled.
///
/// Scenario: a table of recorded changes, each refused for a spelling the rule's earlier form
/// let through: a section's folder that names the crate `k` by `use crate as k;` and reaches
/// `admit` through it; a section's folder that reaches `admit` by a path that opens with
/// `self::super::super`; the root file of `shape`, from which `super::ledger` reaches another
/// folder in one step; a module of `shape` that names the crate `k` and reaches `ledger`
/// through it; and a section's folder that names the root `k`, by `use super::super as k;`
/// with no `crate` written, or by `use crate::{self as k};` inside a list, and reaches `admit`
/// through it; and the kernel's root file that gives `admit::Admit` the name `Decider`, by
/// `pub use`, which a section's folder then uses as `crate::Decider`. What varies is the
/// change.
///
/// Expected behavior:
/// - each replay prints what its real run printed, and exits 1, with one `MAP-009` finding: at
///   `seats/read.rs:43`, `seats/read.rs:44`, `shape/mod.rs:87`, `shape/task.rs:169`,
///   `seats/read.rs:43`, `seats/read.rs:43` and `lib.rs:29`, in turn, under
///   `crates/contexts/plane/domain/kernel/src/`.
#[test]
fn a_path_outside_the_form_that_map_009_admits_is_refused_however_it_is_spelled() {
    let at = |place: &str| format!("[MAP-009] crates/contexts/plane/domain/kernel/src/{place}");
    let cases = [
        (
            include_str!("cases/kernel/map-009-crate-renamed.txt"),
            "seats/read.rs:43",
        ),
        (
            include_str!("cases/kernel/map-009-self-super.txt"),
            "seats/read.rs:44",
        ),
        (
            include_str!("cases/kernel/map-009-shape-root-super.txt"),
            "shape/mod.rs:87",
        ),
        (
            include_str!("cases/kernel/map-009-shape-renamed.txt"),
            "shape/task.rs:169",
        ),
        (
            include_str!("cases/kernel/map-009-super-renamed.txt"),
            "seats/read.rs:43",
        ),
        (
            include_str!("cases/kernel/map-009-crate-in-list.txt"),
            "seats/read.rs:43",
        ),
        (
            include_str!("cases/kernel/map-009-root-renamed.txt"),
            "lib.rs:29",
        ),
    ];

    for (case, place) in cases {
        assert_eq!(replayed(case), [at(place)], "{place}");
    }
}
