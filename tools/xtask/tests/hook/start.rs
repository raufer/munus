// SPDX-License-Identifier: Apache-2.0
//! The start of a session, and after a compaction: the rules of the hubs
//! above what the branch changes, the bound that the whole text holds, and
//! the line of a tool that is older than its sources.

use crate::{Machine, hook};

/// The line that opens the restated rules.
const OPENING: &str = "The rules of the hubs above the paths this branch changes, the nearest first. The root hub's are loaded already.";

/// The line that names the skill for landing.
const LANDING: &str = "To land this change, load the skill `shipping`.";

/// The line of a tool that is older than its sources.
const STALE: &str = "The tool that answers this checkout's hooks, `target/debug/xtask`, is older than its sources under `tools/xtask`. `cargo xtask` builds it again where no other build folder is set, and so does a stop that runs the lints.";

/// A session on a branch whose change is `tracked`, with the tool built at
/// `built` seconds and a source of it written at 200.
fn built_at(tracked: &str, built: u64) -> Machine {
    Machine::on_branch(tracked)
        .with_file("tools/xtask/src/args/hook.rs", "//! The command.\n")
        .written_at("tools/xtask/src/args/hook.rs", 200)
        .written_at("tools/xtask/Cargo.toml", 100)
        .written_at("target/debug/xtask", built)
}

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
    assert_eq!(hook("start", &Machine::on_branch("")), Vec::<String>::new());
    assert_eq!(hook("start", &built_at("", 300)), Vec::<String>::new());
    assert_eq!(hook("start", &built_at("", 150)), [STALE]);
    assert_eq!(
        hook("start", &built_at("M\0README.md\0", 150)),
        [LANDING, "", STALE]
    );
}

/// The text holds 6,000 characters whole when the hubs after a hub are
/// left out and named.
///
/// Scenario: a branch that changes a file of the wire and a file of the
/// tool. The hubs of `crates` and of `tools` each hold one rule of 6,000
/// characters, so that both are left out. The hub of `crates/wire`, the
/// nearest, holds one rule, twice: once exactly as long as fits beside the
/// line that names those two hubs, and once one character longer.
///
/// Expected behavior:
/// - with the rule that fits, the hub of `crates/wire` is shown, the line
///   names the other two, and the text holds 6,000 characters exactly;
/// - with the rule one character longer, that hub is left out too and
///   named first of the three, each of the other two after it as the
///   nearest hub of its path comes first, and the text is the opening
///   line, that line and the line that names the skill.
#[test]
fn the_text_holds_6_000_characters_whole_when_the_hubs_after_a_hub_are_left_out() {
    let named = "Not shown, past 6000 characters: `tools/AGENTS.md`, `crates/AGENTS.md`. Read each before you change a file under it.";
    let around = [OPENING, "`crates/wire/AGENTS.md`:\n- ", named, LANDING];
    let room = 6_000 - around.iter().map(|part| part.len()).sum::<usize>() - 6;
    let long = "a".repeat(6_000);
    let started = |clause: usize| {
        let machine = Machine::on_branch("M\0crates/wire/src/lib.rs\0M\0tools/xtask/src/lib.rs\0")
            .with_file("tools/AGENTS.md", &hub(&[&long]))
            .with_file("crates/AGENTS.md", &hub(&[&long]))
            .with_file("crates/wire/AGENTS.md", &hub(&[&"b".repeat(clause)]));
        hook("start", &machine)
    };

    let (fits, over) = (started(room), started(room + 1));

    assert_eq!(fits.join("\n").chars().count(), 6_000);
    assert_eq!(
        fits.get(2).map(String::as_str),
        Some("`crates/wire/AGENTS.md`:")
    );
    assert_eq!(fits.get(5).map(String::as_str), Some(named));
    assert_eq!(
        over,
        [
            OPENING,
            "",
            "Not shown, past 6000 characters: `crates/wire/AGENTS.md`, `tools/AGENTS.md`, `crates/AGENTS.md`. Read each before you change a file under it.",
            "",
            LANDING,
        ]
    );
}

/// The line of a tool older than its sources counts in the 6,000
/// characters.
///
/// Scenario: a branch that changes a file of the wire, whose hub holds one
/// rule exactly as long as fits where the tool is up to date; once with the
/// tool built after its sources were written, and once with a source
/// written after the tool was built.
///
/// Expected behavior:
/// - with the tool up to date, the hub is shown and the text holds 6,000
///   characters exactly;
/// - with the old tool, the hub is left out and named, the text ends with
///   the line of the old tool, and it holds 6,000 characters at most.
#[test]
fn the_line_of_a_tool_older_than_its_sources_counts_in_the_6_000_characters() {
    let around = [OPENING, "`crates/wire/AGENTS.md`:\n- ", LANDING];
    let room = 6_000 - around.iter().map(|part| part.len()).sum::<usize>() - 4;
    let started = |built: u64| {
        let machine = built_at("M\0crates/wire/src/lib.rs\0", built)
            .with_file("crates/wire/AGENTS.md", &hub(&[&"b".repeat(room)]));
        hook("start", &machine)
    };

    let (current, old) = (started(300), started(150));

    assert_eq!(current.join("\n").chars().count(), 6_000);
    assert_eq!(
        current.get(2).map(String::as_str),
        Some("`crates/wire/AGENTS.md`:")
    );
    assert_eq!(
        old,
        [
            OPENING,
            "",
            "Not shown, past 6000 characters: `crates/wire/AGENTS.md`. Read each before you change a file under it.",
            "",
            LANDING,
            "",
            STALE,
        ]
    );
    assert!(old.join("\n").chars().count() <= 6_000);
}

/// A list of hubs too long to name is cut at the 6,000 characters.
///
/// Scenario: a branch that changes one file in each of 400 folders, each
/// with a hub whose one rule holds 6,000 characters, so that every hub is
/// left out and the line that names them all would alone pass the bound.
///
/// Expected behavior:
/// - the text holds 6,000 characters exactly: it is cut at the bound;
/// - it opens with the opening line and the line that names the first hubs.
#[test]
fn a_list_of_hubs_too_long_to_name_is_cut_at_the_6_000_characters() {
    let long = hub(&[&"a".repeat(6_000)]);
    let tracked = (100..500)
        .map(|at| format!("M\0d{at}/x.rs\0"))
        .collect::<Vec<_>>()
        .concat();
    let machine = (100..500).fold(Machine::on_branch(&tracked), |machine, at| {
        machine.with_file(&format!("d{at}/AGENTS.md"), &long)
    });

    let printed = hook("start", &machine);

    assert_eq!(printed.join("\n").chars().count(), 6_000);
    assert_eq!(printed.first().map(String::as_str), Some(OPENING));
    assert_eq!(
        printed.get(2).map(|line| line
            .starts_with("Not shown, past 6000 characters: `d100/AGENTS.md`, `d101/AGENTS.md`, ")),
        Some(true)
    );
}
