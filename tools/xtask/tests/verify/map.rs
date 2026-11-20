// SPDX-License-Identifier: Apache-2.0
//! The map lint, each rule with a planted workspace that must fail and, where
//! the rule has an exception, one that must pass. Each case under
//! `cases/map/` holds what cargo printed in that workspace, what
//! `verify --fast` printed there, and its manifests; the fake machine answers
//! with them, and the run must print what the real one printed.

mod declared;
mod modules;
mod order;
mod version;

use xtask::finding::Exit;

use crate::fake::{Fake, MAP, ROOT_MANIFEST, exits, heads, run};

/// Returns the fake machine of a planted case, and what `verify --fast`
/// printed in it.
pub fn planted(case: &str) -> (Fake, Vec<String>) {
    let mut fake = Fake::clean();
    let mut printed = Vec::new();
    for section in case.split("=== ").filter(|section| !section.is_empty()) {
        let (title, body) = section.split_once('\n').unwrap_or((section, ""));
        match title {
            "cargo metadata --format-version 1 --no-deps" => {
                fake = fake.answering("cargo metadata", exits(0, body));
            }
            "verify --fast" => printed = body.lines().map(str::to_owned).collect(),
            path => fake = fake.with_file(&format!("/r/{path}"), body),
        }
    }
    (fake, printed)
}

/// Runs `verify --fast` on a planted case, and checks that it printed what
/// the real run printed, with the exit that earns.
pub fn replayed(case: &str) -> Vec<String> {
    let (fake, printed) = planted(case);

    let run = run("verify --fast", &fake);

    assert_eq!(run.out, printed);
    let exit = if printed.is_empty() {
        Exit::Clean
    } else {
        Exit::Findings
    };
    assert_eq!(run.exit, exit);
    heads(&run.out)
}

#[test]
fn map_001_a_crate_imports_only_what_its_row_and_layer_may_in_tests_too() {
    assert_eq!(
        replayed(include_str!("cases/map/map-001.txt")),
        [
            "[MAP-001] crates/contexts/plane/api/api-http/Cargo.toml:13",
            "[MAP-001] crates/contexts/plane/application/machine/Cargo.toml:13",
            "[MAP-001] crates/contexts/search/domain/ranking/Cargo.toml:13",
            "[MAP-001] crates/utils/egress/Cargo.toml:13",
            "[MAP-001] crates/utils/egress/Cargo.toml:16",
        ]
    );
}

#[test]
fn map_001_control_fakes_in_tests_a_fake_s_port_and_the_contexts_map_pass() {
    assert_eq!(
        replayed(include_str!("cases/map/map-001-control.txt")),
        Vec::<String>::new()
    );
}

#[test]
fn map_002_a_crate_in_no_row_layer_or_tool_and_a_folder_not_named_for_it() {
    assert_eq!(
        replayed(include_str!("cases/map/map-002-places.txt")),
        [
            "[MAP-002] crates/contexts/plane/store/Cargo.toml:1",
            "[MAP-002] crates/glossary/Cargo.toml:1",
            "[MAP-002] crates/utils/egress/Cargo.toml:1",
            "[MAP-002] crates/utils/frame/Cargo.toml:1",
            "[MAP-002] tools/lint-helper/Cargo.toml:1",
        ]
    );
}

#[test]
fn map_002_members_names_a_crate_twice_by_a_pattern_and_misses_one() {
    assert_eq!(
        replayed(include_str!("cases/map/map-002-members.txt")),
        [
            "[MAP-002] Cargo.toml:12",
            "[MAP-002] Cargo.toml:13",
            "[MAP-002] crates/cli/client/Cargo.toml:1",
        ]
    );
}

#[test]
fn map_002_the_tools_import_only_what_the_map_lists_and_nothing_imports_them() {
    assert_eq!(
        replayed(include_str!("cases/map/map-002-tools.txt")),
        [
            "[MAP-002] crates/hosts/server/Cargo.toml:13",
            "[MAP-002] tools/replay/Cargo.toml:16",
            "[MAP-002] tools/xtask/Cargo.toml:34",
        ]
    );
}

#[test]
fn map_003_the_clients_side_never_imports_a_context() {
    assert_eq!(
        replayed(include_str!("cases/map/map-003.txt")),
        [
            "[MAP-003] crates/cli/client/Cargo.toml:14",
            "[MAP-003] crates/connectors/mcp/Cargo.toml:17",
        ]
    );
}

#[test]
fn map_004_the_kernel_has_no_dependency_at_all_in_its_tests_either() {
    assert_eq!(
        replayed(include_str!("cases/map/map-004.txt")),
        [
            "[MAP-004] crates/contexts/plane/domain/kernel/Cargo.toml:13",
            "[MAP-004] crates/contexts/plane/domain/kernel/Cargo.toml:14",
            "[MAP-004] crates/contexts/plane/domain/kernel/Cargo.toml:17",
            "[MAP-004] crates/contexts/plane/domain/kernel/Cargo.toml:18",
        ]
    );
}

#[test]
fn map_005_wire_and_cel_import_nothing_of_the_workspace() {
    assert_eq!(
        replayed(include_str!("cases/map/map-005.txt")),
        [
            "[MAP-005] crates/mechanisms/cel/Cargo.toml:13",
            "[MAP-005] crates/wire/Cargo.toml:13",
        ]
    );
}

#[test]
fn map_007_only_a_host_imports_infrastructure() {
    assert_eq!(
        replayed(include_str!("cases/map/map-007.txt")),
        [
            "[MAP-007] crates/cli/client/Cargo.toml:13",
            "[MAP-007] crates/contexts/plane/api/api-http/Cargo.toml:13",
            "[MAP-007] crates/contexts/plane/api/api-local/Cargo.toml:13",
            "[MAP-007] crates/contexts/plane/application/machine/Cargo.toml:13",
            "[MAP-007] crates/contexts/plane/ports/store-suite/Cargo.toml:16",
        ]
    );
}

#[test]
fn map_007_control_tests_that_may_reach_the_embedded_store_and_a_host_pass() {
    assert_eq!(
        replayed(include_str!("cases/map/map-007-control.txt")),
        Vec::<String>::new()
    );
}

#[test]
fn map_012_a_fake_or_a_suite_is_only_ever_a_test_s_dependency() {
    assert_eq!(
        replayed(include_str!("cases/map/map-012.txt")),
        [
            "[MAP-012] crates/contexts/plane/application/machine/Cargo.toml:13",
            "[MAP-012] crates/contexts/plane/application/machine/Cargo.toml:14",
            "[MAP-012] crates/hosts/server/Cargo.toml:13",
        ]
    );
}

#[test]
fn map_012_control_the_same_dependencies_for_tests_pass() {
    assert_eq!(
        replayed(include_str!("cases/map/map-012-control.txt")),
        Vec::<String>::new()
    );
}

#[test]
fn a_renamed_dependency_is_found_at_its_own_key() {
    let case = include_str!("cases/map/map-001.txt");
    let (_, printed) = planted(case);
    let manifest = case
        .split("=== crates/utils/egress/Cargo.toml\n")
        .nth(1)
        .unwrap_or_default();

    assert!(printed.iter().any(|line| line.starts_with(
        "[MAP-001] crates/utils/egress/Cargo.toml:13: `egress`, in row `utils`, depends on `wire`,"
    )));
    assert_eq!(
        manifest.lines().nth(12),
        Some("wire-types = { path = \"../../wire\", package = \"munus-wire\" }")
    );
}

#[test]
fn the_tree_s_own_map_holds_its_one_crate() {
    let run = run("verify --fast", &Fake::clean());

    assert_eq!(run.exit, Exit::Clean);
    assert!(
        run.err
            .iter()
            .any(|line| line.starts_with("note: `map` ran in ")
                && line.ends_with("with 0 finding(s) and 0 failed tool(s)."))
    );
}

#[test]
fn a_map_that_cannot_be_judged_by_is_a_finding_and_no_crate_is_judged() {
    let map = MAP.1.replace(
        "may_import = [\"utils\"]",
        "may_import = [\"utils\", \"cli\"]",
    );
    let (fake, _) = planted(include_str!("cases/map/map-001.txt"));
    let fake = fake.with_file(MAP.0, &map);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[map] crates/map.toml:42: `mechanisms` may import `cli`, a row above it, and imports run downward. — fix: Remove `cli` from `may_import` of `mechanisms`."
        ]
    );
}

#[test]
fn a_missing_map_is_a_finding() {
    let mut fake = Fake::clean();
    fake.files.retain(|(path, _)| path.to_str() != Some(MAP.0));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[map] crates/map.toml:1: The map cannot be read: No such file or directory. — fix: Restore `crates/map.toml`, which says what each row, context and layer may import."
        ]
    );
}

#[test]
fn a_root_manifest_that_cannot_be_read_is_the_tool_s_failure() {
    let mut fake = Fake::clean();
    fake.files
        .retain(|(path, _)| path.to_str() != Some(ROOT_MANIFEST.0));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        crate::fake::tool_lines(&run.err),
        [
            "tool `xtask` failed: The root `Cargo.toml` cannot be read: No such file or directory. — fix: Make the root `Cargo.toml` readable TOML, and run `cargo xtask verify` again."
        ]
    );
}

/// A change to a manifest or the map runs the lint, and a change to anything else it reads not does not.
///
/// Scenario: in git, on the clean machine, the one changed path is first the
/// map, then a hub.
///
/// Expected behavior:
/// - with the map changed, `verify --fast` passes and reads `cargo metadata`
///   twice, the context's and the lint's;
/// - with the hub changed, it passes and reads it once, the context's;
/// - the stage `map` notes that the change touches no manifest, not the map,
///   no example or bench, and no Rust file.
#[test]
fn a_change_to_a_manifest_or_the_map_runs_the_lint_and_any_other_does_not() {
    let fake = Fake::clean().in_git("M\0crates/map.toml\0", "");

    let watched = run("verify --fast", &fake);

    assert_eq!(watched.exit, Exit::Clean);
    assert_eq!(fake.lines("cargo metadata").len(), 2);

    let fake = Fake::clean().in_git("M\0crates/AGENTS.md\0", "");

    let unwatched = run("verify --fast", &fake);

    assert_eq!(unwatched.exit, Exit::Clean);
    assert_eq!(fake.lines("cargo metadata").len(), 1);
    assert!(unwatched.err.contains(
        &"note: `map` did not run. The change touches no `Cargo.toml`, not `crates/map.toml`, no example or bench, and no Rust file.".to_owned()
    ));
}
