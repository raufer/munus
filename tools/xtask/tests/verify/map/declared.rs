// SPDX-License-Identifier: Apache-2.0
//! How a dependency or a crate is declared does not hide it from the map
//! lint: a crate of the workspace depended on by version, one dependency
//! under two target tables, a pattern of `members` with a part in the middle,
//! and a fake that a crate with an example depends on in its tests. Each case
//! is a planted workspace, recorded as the map's other cases are.

use crate::map::{planted, replayed};

/// A crate of the workspace depended on by version is judged as the crate it is.
///
/// Scenario: a planted workspace in which `cel` depends on `munus-egress` by
/// version, `0.0.0`, and the root's `[patch.crates-io]` points `munus-egress`
/// at `crates/utils/egress`, recorded from a real run.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `MAP-005` finding at `crates/mechanisms/cel/Cargo.toml:13`;
/// - the case declares `munus-egress = "0.0.0"`;
/// - the case's root patches `munus-egress` to its path.
#[test]
fn a_crate_of_the_workspace_depended_on_by_version_is_judged_as_the_crate_it_is() {
    let case = include_str!("../cases/map/map-005-version.txt");

    assert_eq!(
        replayed(case),
        ["[MAP-005] crates/mechanisms/cel/Cargo.toml:13"]
    );
    assert!(case.contains("\nmunus-egress = \"0.0.0\"\n"));
    assert!(case.contains("[patch.crates-io]\nmunus-egress = { path = \"crates/utils/egress\" }"));
}

/// One dependency under two target tables is two findings, each at its own line.
///
/// Scenario: a planted workspace in which the kernel depends on `memchr` under
/// two tables, one of them for the target
/// `cfg(any(windows, target_os = "wasi"))`, recorded from a real run.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with two
///   `MAP-004` findings in the kernel's manifest, at lines 13 and 16;
/// - the case's description of the workspace names that target.
#[test]
fn one_dependency_under_two_target_tables_is_two_findings_each_at_its_own_line() {
    let case = include_str!("../cases/map/map-004-targets.txt");

    assert_eq!(
        replayed(case),
        [
            "[MAP-004] crates/contexts/plane/domain/kernel/Cargo.toml:13",
            "[MAP-004] crates/contexts/plane/domain/kernel/Cargo.toml:16",
        ]
    );
    assert!(case.contains(r#""target":"cfg(any(windows, target_os = \"wasi\"))""#));
}

/// A pattern of `members` is its own finding, and no crate it holds is called left out.
///
/// Scenario: a planted root manifest whose `members` names crates by the
/// pattern `crates/*/cli`, with its wildcard in the middle, recorded from a real
/// run.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   finding alone, `MAP-002` at `Cargo.toml:12`, and none for a crate that the
///   pattern holds;
/// - the finding names the pattern `crates/*/cli`.
#[test]
fn a_pattern_of_members_is_its_own_finding_and_says_no_crate_it_holds_is_left_out() {
    let case = include_str!("../cases/map/map-002-pattern.txt");

    assert_eq!(replayed(case), ["[MAP-002] Cargo.toml:12"]);
    let (_, printed) = planted(case);
    assert!(printed[0].contains("by the pattern `crates/*/cli`"));
}

/// A fake that a crate with an example depends on in its tests is `MAP-012`.
///
/// Scenario: a planted workspace in which `machine`, which has an example
/// `demo`, depends in its tests on the fake `door-memory`, recorded from a real
/// run.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `MAP-012` finding at
///   `crates/contexts/plane/application/machine/Cargo.toml:16`;
/// - the finding says that cargo gives the example `demo` that dependency too.
#[test]
fn a_fake_that_a_crate_with_an_example_depends_on_in_its_tests_is_map_012() {
    let case = include_str!("../cases/map/map-012-example.txt");

    assert_eq!(
        replayed(case),
        ["[MAP-012] crates/contexts/plane/application/machine/Cargo.toml:16"]
    );
    let (_, printed) = planted(case);
    assert!(printed[0].contains("Cargo gives its example `demo` that dependency too"));
}
