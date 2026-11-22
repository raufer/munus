// SPDX-License-Identifier: Apache-2.0
//! The tree's own `.perch/`, read from the repository as it stands: no rule
//! gates, each states its floor, and each holds cases of both labels in their
//! form. A change to `.perch/` alone does not run this crate's tests on a
//! laptop, since the crate reads the folder and no one file of it; CI runs
//! them on every change.

use std::path::Path;

use xtask::args::semantic::GATING;
use xtask::args::semantic::rules::{Label, read};
use xtask::system::{OsSystem, System};

/// The rules the tree holds, by name.
const RULES: [&str; 3] = [
    "comment-says-why",
    "test-scenario-matches-body",
    "tools-never-says",
];

/// The tree's rules each report and state their floor, and each holds cases of both labels.
///
/// Scenario: the repository's `.perch/` as committed, read as the tier reads
/// it, with no rule approved to gate.
///
/// Expected behavior:
/// - `GATING` names no rule;
/// - the tree's `.perch/` gives no finding, and no root file stops perch;
/// - it holds the three rules `comment-says-why`,
///   `test-scenario-matches-body` and `tools-never-says`, none of which
///   gates;
/// - each rule's file states `gate: false` and `min: 70`;
/// - each rule holds at least one breach and one hold.
#[test]
fn the_tree_s_rules_each_report_and_state_their_floor_and_hold_both_labels() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");

    let tree = read(&root, &OsSystem, &GATING);

    assert_eq!(GATING, [""; 0]);
    assert_eq!(tree.findings, Vec::new());
    assert!(!tree.blocked);
    let names: Vec<&str> = tree.rules.iter().map(|rule| rule.name.as_str()).collect();
    assert_eq!(names, RULES);
    for rule in &tree.rules {
        assert!(!rule.gates, "{}", rule.name);
        let text = OsSystem.read(&root.join(&rule.file)).unwrap_or_default();
        let stated: Vec<&str> = text.lines().map(str::trim).collect();
        assert!(stated.contains(&"gate: false"), "{}", rule.file);
        assert!(stated.contains(&"min: 70"), "{}", rule.file);
        let cases = tree.cases_of(&rule.name);
        for label in [Label::Breach, Label::Holds] {
            assert!(
                cases.iter().any(|case| case.label == label),
                "{} {label:?}",
                rule.name
            );
        }
    }
}
