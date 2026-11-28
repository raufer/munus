// SPDX-License-Identifier: Apache-2.0
//! The start of a session, and after a compaction: the rules of the hubs
//! above what the branch changes, the cut, and the line of a tool that is
//! older than its sources.

use crate::{Machine, hook};

/// A hub with the rules whose bold clauses are `clauses`, and a section
/// after them whose bullet is no rule.
fn hub(clauses: &[&str]) -> String {
    let rules = clauses
        .iter()
        .map(|clause| format!("- **{clause}** so that it holds. Held by a test.\n"))
        .collect::<Vec<_>>()
        .concat();
    format!("A folder.\n\n## Rules\n\n{rules}\n## Map\n\n- **No rule,** a line of the map.\n")
}

/// A change in two places is answered with the rules of the hubs above
/// each, the nearest first.
///
/// Scenario: a branch that changes a file of the portal and a file of the
/// program `munus`; hubs with rules in `site`, in `crates/hosts/munus`, in
/// `crates/hosts` and in `crates`, one with none in `crates/hosts/munus/src`,
/// and the root's.
///
/// Expected behavior:
/// - the start prints, whole: the opening line; then each hub's path with
///   its rules' bold clauses, the two nearest hubs first, by path, then the
///   hub above the program's, then the one above that; then the line that
///   names the skill `shipping`;
/// - the hub with no rule and the root's are not printed, and no bullet of
///   another section is.
#[test]
fn a_change_in_two_places_is_answered_with_the_rules_of_the_hubs_above_each() {
    let machine = Machine::on_branch("M\0crates/hosts/munus/src/main.rs\0M\0site/sidebars.js\0")
        .with_file("AGENTS.md", &hub(&["The root's rule,"]))
        .with_file("site/AGENTS.md", &hub(&["It holds no document,"]))
        .with_file("crates/AGENTS.md", &hub(&["Imports run downward only:"]))
        .with_file(
            "crates/hosts/AGENTS.md",
            &hub(&["A host composes and holds no logic,"]),
        )
        .with_file("crates/hosts/munus/src/AGENTS.md", "A folder.\n")
        .with_file(
            "crates/hosts/munus/AGENTS.md",
            &hub(&[
                "Its tests hold the process,",
                "A snapshot is written again only on purpose,",
            ]),
        );

    assert_eq!(
        hook("start", &machine),
        [
            "The rules of the hubs above the paths this branch changes, the nearest first. The root hub's are loaded already.",
            "",
            "`crates/hosts/munus/AGENTS.md`:",
            "- Its tests hold the process,",
            "- A snapshot is written again only on purpose,",
            "",
            "`site/AGENTS.md`:",
            "- It holds no document,",
            "",
            "`crates/hosts/AGENTS.md`:",
            "- A host composes and holds no logic,",
            "",
            "`crates/AGENTS.md`:",
            "- Imports run downward only:",
            "",
            "To land this change, load the skill `shipping`.",
        ]
    );
}

/// A hub whose rules pass the cut is named and not shown, and a hub after
/// it that fits is shown.
///
/// Scenario: a branch that changes a file of the tool and a file of the
/// wire; the tools' hub holds one rule of 6,000 characters, and the hubs of
/// `crates/wire` and `crates` a short rule each.
///
/// Expected behavior:
/// - the text is at most 6,000 characters;
/// - it shows the hub of `crates/wire` and the hub of `crates`;
/// - it names `tools/AGENTS.md` as not shown, in the line that says to read
///   it, before the line that names the skill.
#[test]
fn a_hub_whose_rules_pass_the_cut_is_named_and_a_hub_after_it_that_fits_is_shown() {
    let long = "a".repeat(6_000);
    let machine = Machine::on_branch("M\0crates/wire/src/lib.rs\0M\0tools/xtask/src/lib.rs\0")
        .with_file("tools/AGENTS.md", &hub(&[&long]))
        .with_file("crates/wire/AGENTS.md", &hub(&["The wire's rule,"]))
        .with_file("crates/AGENTS.md", &hub(&["Imports run downward only:"]));

    let printed = hook("start", &machine);

    assert!(printed.join("\n").chars().count() <= 6_000);
    assert_eq!(
        printed.get(2..).unwrap_or_default(),
        [
            "`crates/wire/AGENTS.md`:",
            "- The wire's rule,",
            "",
            "`crates/AGENTS.md`:",
            "- Imports run downward only:",
            "",
            "Not shown, past 6000 characters: `tools/AGENTS.md`. Read each before you change a file under it.",
            "",
            "To land this change, load the skill `shipping`.",
        ]
    );
}

/// With no change the start says nothing, and a tool older than its
/// sources is said, a change or none.
///
/// Scenario: a branch with no change against the base, three times: with a
/// tool whose time is unknown; with a tool built after its sources were
/// last written; and with a source of the tool written after the tool was
/// built. Then a branch that changes a file under no hub but the root's,
/// with the old tool.
///
/// Expected behavior:
/// - the first two print nothing;
/// - the third prints the one line that says the tool is older than its
///   sources, and how to build it again;
/// - the fourth prints the line that names the skill, then that line.
#[test]
fn with_no_change_the_start_says_nothing_and_a_tool_older_than_its_sources_is_said() {
    let stale = "The tool that answers this checkout's hooks is older than its sources under `tools/xtask`: run `cargo xtask` to build it again.";
    let built_at = |tracked: &str, built: u64| {
        Machine::on_branch(tracked)
            .with_file("tools/xtask/src/args/hook.rs", "//! The command.\n")
            .written_at("tools/xtask/src/args/hook.rs", 200)
            .written_at("tools/xtask/Cargo.toml", 100)
            .written_at("target/debug/xtask", built)
    };

    assert_eq!(hook("start", &Machine::on_branch("")), Vec::<String>::new());
    assert_eq!(hook("start", &built_at("", 300)), Vec::<String>::new());
    assert_eq!(hook("start", &built_at("", 150)), [stale]);
    assert_eq!(
        hook("start", &built_at("M\0README.md\0", 150)),
        ["To land this change, load the skill `shipping`.", "", stale]
    );
}
