// SPDX-License-Identifier: Apache-2.0
//! How a dependency or a crate is declared does not hide it from the map
//! lint: a crate of the workspace depended on by version, one dependency
//! under two target tables, a pattern of `members` with a part in the middle,
//! and a fake that a crate with an example depends on in its tests. Each case
//! is a planted workspace, recorded as the map's other cases are.

use crate::map::{planted, replayed};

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

#[test]
fn a_pattern_of_members_is_its_own_finding_and_says_no_crate_it_holds_is_left_out() {
    let case = include_str!("../cases/map/map-002-pattern.txt");

    assert_eq!(replayed(case), ["[MAP-002] Cargo.toml:12"]);
    let (_, printed) = planted(case);
    assert!(printed[0].contains("by the pattern `crates/*/cli`"));
}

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
