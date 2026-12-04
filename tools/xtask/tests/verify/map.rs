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

/// `MAP-001`: a crate imports only what its row and layer may, in its tests too.
///
/// Scenario: a planted workspace in which `api-http` depends on the port
/// `door`, `machine` on the indexer of `search`, the ranking of `search` on the
/// plane's `kernel`, and `egress` under `utils` on `wire`, under another key,
/// and in its tests on `client`, recorded from a real run.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives five `MAP-001` findings, in order, at the dependency's line of
///   the manifests of `api-http`, `machine` and the ranking, line 13 each, and
///   of `egress`, lines 13 and 16.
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

/// `MAP-001`'s control: fakes in tests, a fake's port and the map of contexts pass.
///
/// Scenario: a planted workspace whose dependencies the map allows: `api-http`
/// and `machine` depend in their tests on the fake `door-memory`, the fake on
/// its port `door`, the indexer of `search` on the plane's `door` and `kernel`,
/// as the map of contexts allows, and the host `server` on crates below it,
/// recorded from a real run.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn map_001_control_fakes_in_tests_a_fake_s_port_and_the_contexts_map_pass() {
    assert_eq!(
        replayed(include_str!("cases/map/map-001-control.txt")),
        Vec::<String>::new()
    );
}

/// `MAP-002`: a crate in no row, layer or tool, and a crate whose package is not named for its folder.
///
/// Scenario: a planted workspace with a crate `store` in the context `plane`
/// outside any layer, a crate `glossary` directly under `crates/`, two crates
/// under `utils` whose packages are not named `munus-` and their folder's name,
/// and a tool `lint-helper` that the map does not list, recorded from a real
/// run.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives five `MAP-002` findings, in order, at the first line of the
///   manifests in `crates/contexts/plane/store`, `crates/glossary`,
///   `crates/utils/egress`, `crates/utils/frame` and `tools/lint-helper`.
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

/// `MAP-002`: `members` names a crate twice, names crates by a pattern, and misses one.
///
/// Scenario: a planted root manifest whose `members` names `crates/wire` twice,
/// names crates by the pattern `crates/utils/*`, and does not name
/// `crates/cli/client`, recorded from a real run.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives three `MAP-002` findings, in order: at `Cargo.toml:12`, at
///   `Cargo.toml:13`, and at `crates/cli/client/Cargo.toml:1`.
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

/// `MAP-002`: the tools import only what the map lists, and no crate of the rows imports them.
///
/// Scenario: a planted workspace in which the host `server` depends in its
/// tests on the tool `xtask`, the tool `replay` depends on `egress`, and
/// `xtask` depends in its tests on `wire`, recorded from a real run.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives three `MAP-002` findings, in order: at
///   `crates/hosts/server/Cargo.toml:13`, at `tools/replay/Cargo.toml:16`, and
///   at `tools/xtask/Cargo.toml:34`.
#[test]
fn map_002_the_tools_import_only_what_the_map_lists_and_no_crate_of_the_rows_imports_them() {
    assert_eq!(
        replayed(include_str!("cases/map/map-002-tools.txt")),
        [
            "[MAP-002] crates/hosts/server/Cargo.toml:13",
            "[MAP-002] tools/replay/Cargo.toml:16",
            "[MAP-002] tools/xtask/Cargo.toml:34",
        ]
    );
}

/// `MAP-002`: what a tool's map lists for its tests alone, its tests may import, and its library
/// and its build script never; and a tool imports another tool only where its map lists it.
///
/// Scenario: a planted workspace made from the tools' case, beside a tool `replay-machine`,
/// whose map lists `kernel`, `replay` and `store-embedded` among the crates for its tests alone.
/// It depends on `store-embedded` in its library, its tests and its build script, and in its
/// tests on `kernel` and the tool `replay`; and `replay` depends in its tests on
/// `replay-machine`, which its map does not list.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it first gives two map findings at `[tool.replay-machine]`, `crates/map.toml:126`, for
///   `machine` and `store`, names its list holds that the planted workspace has no member for;
/// - then three `MAP-002` findings, in order: at `replay-machine`'s library's and build
///   script's dependencies, `tools/replay-machine/Cargo.toml:13` and `:21`, none at its tests';
///   and at `replay`'s tests' dependency on the tool, `tools/replay/Cargo.toml:16`.
#[test]
fn map_002_what_a_tool_s_map_lists_for_its_tests_its_tests_alone_import() {
    assert_eq!(
        replayed(include_str!("cases/map/map-002-tests-alone.txt")),
        [
            "[map] crates/map.toml:126",
            "[map] crates/map.toml:126",
            "[MAP-002] tools/replay-machine/Cargo.toml:13",
            "[MAP-002] tools/replay-machine/Cargo.toml:21",
            "[MAP-002] tools/replay/Cargo.toml:16",
        ]
    );
}

/// `MAP-002`: a tool whose map lists crates for its tests alone has no example, which Cargo
/// gives those crates too.
///
/// Scenario: a planted workspace made from the case of a tool's tests, in which `replay-machine`
/// depends only in its tests on what its map lists for them, and has the example `dump`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives the case of a tool's tests' two map findings at `crates/map.toml:126`, then one
///   `MAP-002` finding, at the tool's manifest, `tools/replay-machine/Cargo.toml:1`.
#[test]
fn map_002_a_tool_with_a_tests_only_list_has_no_example() {
    assert_eq!(
        replayed(include_str!("cases/map/map-002-tests-alone-example.txt")),
        [
            "[map] crates/map.toml:126",
            "[map] crates/map.toml:126",
            "[MAP-002] tools/replay-machine/Cargo.toml:1",
        ]
    );
}

/// `MAP-002`: a tool whose map lists crates for its tests alone has no bench, which Cargo gives
/// those crates too.
///
/// Scenario: the workspace of the example's case, with the bench `speed` in place of the example.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives the case of a tool's tests' two map findings at `crates/map.toml:126`, then one
///   `MAP-002` finding, at the tool's manifest, `tools/replay-machine/Cargo.toml:1`.
#[test]
fn map_002_a_tool_with_a_tests_only_list_has_no_bench() {
    assert_eq!(
        replayed(include_str!("cases/map/map-002-tests-alone-bench.txt")),
        [
            "[map] crates/map.toml:126",
            "[map] crates/map.toml:126",
            "[MAP-002] tools/replay-machine/Cargo.toml:1",
        ]
    );
}

/// `MAP-002`: a tool imports another tool in its tests alone, and no crate of a context's layer
/// imports a tool.
///
/// Scenario: a planted workspace made from the case of a tool's tests, in which `replay-machine`
/// depends on the tool `replay` in its library, its tests and its build script, and the embedded
/// store, a crate of a context's layer, depends on `replay` in its tests.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives three `MAP-002` findings: at the store's tests' dependency,
///   `crates/contexts/plane/infrastructure/store-embedded/Cargo.toml:13`, and at
///   `replay-machine`'s library's and build script's, `tools/replay-machine/Cargo.toml:13` and
///   `:21`; none at its tests';
/// - between them, in the order of their paths, the case of a tool's tests' two map findings at
///   `crates/map.toml:126`.
#[test]
fn map_002_a_tool_imports_a_tool_in_its_tests_alone_and_no_layer_imports_one() {
    assert_eq!(
        replayed(include_str!("cases/map/map-002-tool-imports.txt")),
        [
            "[MAP-002] crates/contexts/plane/infrastructure/store-embedded/Cargo.toml:13",
            "[map] crates/map.toml:126",
            "[map] crates/map.toml:126",
            "[MAP-002] tools/replay-machine/Cargo.toml:13",
            "[MAP-002] tools/replay-machine/Cargo.toml:21",
        ]
    );
}

/// `MAP-002`: a tool misnamed and with an example is told both in one run.
///
/// Scenario: the workspace of the example's case, with the package of `replay-machine` named
/// `replay-machines`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two `MAP-002` findings at `tools/replay-machine/Cargo.toml:1`: the package's name,
///   then the example beside the list for its tests alone.
#[test]
fn map_002_a_misnamed_tool_with_an_example_is_told_both_at_once() {
    assert_eq!(
        replayed(include_str!("cases/map/map-002-tests-alone-misnamed.txt")),
        [
            "[MAP-002] tools/replay-machine/Cargo.toml:1",
            "[MAP-002] tools/replay-machine/Cargo.toml:1",
        ]
    );
}

/// `MAP-003`: the clients' side never imports a context.
///
/// Scenario: a planted workspace in which `client`, under the row `cli`,
/// depends on the plane's `kernel`, and the connector `mcp` depends in its
/// tests on `api-http`, recorded from a real run.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two `MAP-003` findings, in order: at
///   `crates/cli/client/Cargo.toml:14` and at
///   `crates/connectors/mcp/Cargo.toml:17`.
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

/// `MAP-004`: the kernel has no dependency at all, in its tests either.
///
/// Scenario: a planted workspace in which the kernel depends on `wire` and on
/// `memchr`, and in its tests on `egress` and on `store-embedded`, recorded
/// from a real run.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives four `MAP-004` findings in the kernel's manifest, one for each
///   dependency, at lines 13, 14, 17 and 18.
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

/// `MAP-005`: `wire` and `cel` import nothing of the workspace.
///
/// Scenario: a planted workspace in which `wire` depends on `egress`, and `cel`
/// depends in its tests on `store-embedded`, recorded from a real run.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two `MAP-005` findings, in order: at
///   `crates/mechanisms/cel/Cargo.toml:13` and at `crates/wire/Cargo.toml:13`.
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

/// `MAP-007`: only a host imports the layer `infrastructure`.
///
/// Scenario: a planted workspace in which `client` depends in its tests on
/// `store-embedded`; `api-http` in its tests on the adapter `door-http`;
/// `api-local` in its tests on `store-embedded`, which cargo gives its example
/// `demo` too; `machine` on `store-embedded` outside its tests; and the suite
/// `store-suite` in its tests on `store-embedded`, recorded from a real run.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives five `MAP-007` findings, in order, at the dependency's line of
///   the manifests of `client`, `api-http`, `api-local` and `machine`, line 13
///   each, and of `store-suite`, line 16.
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

/// `MAP-007`'s control: the tests that may reach the embedded store, and a host, pass.
///
/// Scenario: a planted workspace in which the tests of `api-http`, `machine`
/// and the indexer of `search` depend on `store-embedded`, and the host
/// `server` depends on `store-embedded`, `door-http` and `api-http`, recorded
/// from a real run.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn map_007_control_tests_that_may_reach_the_embedded_store_and_a_host_pass() {
    assert_eq!(
        replayed(include_str!("cases/map/map-007-control.txt")),
        Vec::<String>::new()
    );
}

/// `MAP-012`: a fake or a suite is only ever a test's dependency.
///
/// Scenario: a planted workspace in which `machine` depends on the fake
/// `door-memory` and on the suite `door-suite`, and the host `server` on
/// `door-memory`, each outside its tests, recorded from a real run.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives three `MAP-012` findings, in order: at
///   `crates/contexts/plane/application/machine/Cargo.toml:13` and at line 14,
///   and at `crates/hosts/server/Cargo.toml:13`.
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

/// `MAP-012`'s control: the same dependencies, for tests, pass.
///
/// Scenario: a planted workspace in which the same dependencies are declared
/// for tests alone: those of `machine` on `door-memory` and `door-suite`, that
/// of `door-memory` on `door-suite`, and that of `server` on `door-memory`,
/// recorded from a real run.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn map_012_control_the_same_dependencies_for_tests_pass() {
    assert_eq!(
        replayed(include_str!("cases/map/map-012-control.txt")),
        Vec::<String>::new()
    );
}

/// A renamed dependency is found at its own key.
///
/// Scenario: the planted workspace of `MAP-001`, in which `egress` depends on
/// `wire` under the key `wire-types`.
///
/// Expected behavior:
/// - the real run printed a `MAP-001` finding at
///   `crates/utils/egress/Cargo.toml:13`, which says that `egress`, in row
///   `utils`, depends on `wire`;
/// - the 13th line of that manifest is the line of `wire-types`.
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

/// The tree's own map holds its one crate.
///
/// Scenario: the clean machine, whose workspace is `xtask` alone, under the
/// tree's own `crates/map.toml` and root `Cargo.toml`.
///
/// Expected behavior:
/// - `verify --fast` exits 0;
/// - the note of `map` says that it ran with 0 findings and 0 failed tools.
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

/// A map that cannot be judged by is a finding, and no crate is judged.
///
/// Scenario: the planted workspace of `MAP-001`, under the tree's map with one
/// change: the row `mechanisms` may import `cli`, a row above it.
///
/// Expected behavior:
/// - `verify --fast` exits 1;
/// - it prints one finding, `[map]` at `crates/map.toml:42`, which says that
///   `mechanisms` may import `cli`, a row above it, with the fix to remove
///   `cli` from its `may_import`, and no finding of a crate.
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

/// A missing map is a finding.
///
/// Scenario: the clean machine, with no `crates/map.toml`.
///
/// Expected behavior:
/// - `verify --fast` exits 1;
/// - it prints one finding, `[map]` at `crates/map.toml:1`, which says that the
///   map cannot be read, with the fix to restore it.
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

/// A root manifest that cannot be read is a tool failure of the tool itself.
///
/// Scenario: the clean machine, with no root `Cargo.toml` to read.
///
/// Expected behavior:
/// - `verify --fast` exits 2;
/// - its one tool line says that `xtask` failed, since the root `Cargo.toml`
///   cannot be read, with the fix to make it readable TOML.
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
/// - `verify --fast` exits 0 in both runs;
/// - with the map changed, `verify --fast` passes and reads
///   `cargo metadata --no-deps` twice, the context's and the lint's;
/// - with the hub changed, it passes and reads it once, the context's;
/// - the stage `map` notes that the change touches no manifest, not the map,
///   no example or bench, and no Rust file.
#[test]
fn a_change_to_a_manifest_or_the_map_runs_the_lint_and_any_other_does_not() {
    let fake = Fake::clean().in_git("M\0crates/map.toml\0", "");

    let watched = run("verify --fast", &fake);

    assert_eq!(watched.exit, Exit::Clean);
    assert_eq!(
        fake.lines("cargo metadata --format-version 1 --no-deps")
            .len(),
        2
    );

    let fake = Fake::clean().in_git("M\0crates/AGENTS.md\0", "");

    let unwatched = run("verify --fast", &fake);

    assert_eq!(unwatched.exit, Exit::Clean);
    assert_eq!(
        fake.lines("cargo metadata --format-version 1 --no-deps")
            .len(),
        1
    );
    assert!(unwatched.err.contains(
        &"note: `map` did not run. The change touches no `Cargo.toml`, not `crates/map.toml`, no example or bench, and no Rust file.".to_owned()
    ));
}
