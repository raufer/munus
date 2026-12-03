// SPDX-License-Identifier: Apache-2.0
//! A tool's examples and benches, which Cargo gives every dependency of its
//! tests, never name a crate that the tool's map lists for its tests alone.

use crate::map::replayed;

/// `MAP-002`: a crate that a tool's map lists for its tests alone, an example of the tool
/// never names.
///
/// Scenario: a planted workspace made from the case of a tool's tests, in which the tool
/// `replay` depends on `store-embedded` in its tests alone and has two examples: `schema`, which
/// spells `store_embedded` in a comment and a string alone, and `dump`, whose module `read`, in
/// a file of its own beside the example's root, names `::store_embedded`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives one `MAP-002` finding, at the tests' dependency, `tools/replay/Cargo.toml:16`,
///   which names the example `dump` at line 5 of its module's file.
#[test]
fn map_002_an_example_of_a_tool_never_names_what_its_map_lists_for_its_tests_alone() {
    assert_eq!(
        replayed(include_str!(
            "../cases/map/map-002-tests-alone-programs.txt"
        )),
        ["[MAP-002] tools/replay/Cargo.toml:16"]
    );
}
