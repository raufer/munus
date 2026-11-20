// SPDX-License-Identifier: Apache-2.0
//! The lints on the hubs, each with a case that must fail, replayed from a
//! real run on a scratch repository's branch: the tree with one plant
//! committed, measured against `main`. Each case under `cases/guides/` holds
//! what git, cargo and the hubs' generator printed there, the hubs and the
//! sources the stage read (a hub that no changed path is under cut to its
//! first line, headings, markers and links; a source cut to the doc line,
//! the items and the lint ids that the stage reads), and what the run
//! printed.

use crate::fake::{Fake, exits, run};
use crate::known::{NONE, replayed};

#[test]
fn a_hand_edit_within_the_allowance_passes() {
    assert_eq!(replayed(include_str!("cases/guides/control.txt")), NONE);
}

#[test]
fn guide_002_a_hub_past_its_lines_and_its_tokens_fails() {
    assert_eq!(
        replayed(include_str!("cases/guides/over-allowance.txt")),
        [
            "[GUIDE-002] crates/hosts/munus/AGENTS.md:1",
            "[GUIDE-002] crates/hosts/munus/AGENTS.md:61",
        ]
    );
}

#[test]
fn guide_002_a_hub_that_the_change_grew_ends_two_percent_under_its_allowance() {
    assert_eq!(
        replayed(include_str!("cases/guides/grown.txt")),
        ["[GUIDE-002] crates/hosts/munus/AGENTS.md:1"]
    );
}

#[test]
fn guide_002_a_chain_whose_allowances_pass_7_800_tokens_fails() {
    assert_eq!(
        replayed(include_str!("cases/guides/chain.txt")),
        ["[GUIDE-002] crates/contexts/plane/domain/kernel/src/s1/a/b/AGENTS.md:1"]
    );
}

#[test]
fn guide_003_a_crate_with_no_hub_and_a_row_with_none_fail_and_the_map_above_is_stale() {
    assert_eq!(
        replayed(include_str!("cases/guides/no-hub.txt")),
        [
            "[gen] crates/AGENTS.md:1",
            "[GUIDE-003] crates/utils/AGENTS.md:1",
            "[GUIDE-003] crates/utils/egress/AGENTS.md:1",
        ]
    );
}

#[test]
fn guide_003_a_heading_in_the_header_a_section_out_of_order_and_one_beyond_fail() {
    assert_eq!(
        replayed(include_str!("cases/guides/sections.txt")),
        [
            "[GUIDE-003] crates/hosts/AGENTS.md:4",
            "[GUIDE-003] crates/hosts/AGENTS.md:19",
            "[GUIDE-003] crates/hosts/AGENTS.md:29",
        ]
    );
}

#[test]
fn guide_003_a_language_hub_without_its_words_and_a_hub_with_words_fail() {
    assert_eq!(
        replayed(include_str!("cases/guides/language.txt")),
        [
            "[GUIDE-003] crates/cli/AGENTS.md:1",
            "[GUIDE-003] crates/hosts/munus/AGENTS.md:12",
        ]
    );
}

#[test]
fn guide_001_a_link_a_path_a_code_name_and_a_lint_id_that_name_nothing_fail() {
    assert_eq!(
        replayed(include_str!("cases/guides/claims.txt")),
        [
            "[GUIDE-001] crates/hosts/munus/AGENTS.md:12",
            "[GUIDE-001] crates/hosts/munus/AGENTS.md:12",
            "[GUIDE-001] crates/hosts/munus/AGENTS.md:12",
            "[GUIDE-001] crates/hosts/munus/AGENTS.md:12",
        ]
    );
}

#[test]
fn guide_001_and_003_a_hub_where_none_belongs_and_that_no_link_reaches_fails() {
    // The tools' map would link the hub on disk, so it is stale too.
    assert_eq!(
        replayed(include_str!("cases/guides/unreached.txt")),
        [
            "[gen] tools/AGENTS.md:1",
            "[GUIDE-001] tools/xtask/AGENTS.md:1",
            "[GUIDE-003] tools/xtask/AGENTS.md:1",
        ]
    );
}

#[test]
fn guide_003_a_first_line_without_its_markers_and_a_map_that_never_closes_fail() {
    assert_eq!(
        replayed(include_str!("cases/guides/markers.txt")),
        [
            "[GUIDE-003] crates/cli/AGENTS.md:23",
            "[GUIDE-003] crates/wire/AGENTS.md:1",
        ]
    );
}

#[test]
fn a_map_edited_by_hand_is_stale_for_gen_and_gen_rewrites_it() {
    assert_eq!(
        replayed(include_str!("cases/guides/stale-map.txt")),
        ["[gen] crates/AGENTS.md:1"]
    );
    assert_eq!(
        replayed(include_str!("cases/guides/gen-hubs-check.txt")),
        ["[gen] crates/AGENTS.md:1"]
    );
    let (fake, args, _) = crate::known::recorded(include_str!("cases/guides/gen-hubs-writes.txt"));
    let run = crate::fake::run(&args, &fake);
    assert!(
        run.err
            .iter()
            .any(|note| note.starts_with("note: `xtask hubs` ran in")
                && note.ends_with("It wrote `crates/AGENTS.md`.")),
        "{:?}",
        run.err
    );
}

#[test]
fn a_crate_s_first_doc_line_reworded_leaves_its_hub_and_the_map_above_stale() {
    assert_eq!(
        replayed(include_str!("cases/guides/doc-line.txt")),
        [
            "[gen] crates/hosts/AGENTS.md:1",
            "[gen] crates/hosts/munus/AGENTS.md:1",
        ]
    );
}

#[test]
fn guide_003_a_crate_with_no_hub_that_the_base_holds_is_not_reported_for_a_change_elsewhere() {
    // The base holds `crates/utils/egress` with no hub; the change edits the
    // program's hub alone, so the hubs it judges are those above that hub,
    // and `crates/utils` is not among them. The case `no-hub` is the same
    // crate in the change that adds it.
    assert_eq!(replayed(include_str!("cases/guides/elsewhere.txt")), NONE);
}

/// The note of the stage `guides`, as `verify` printed it.
fn note(err: &[String]) -> Option<&str> {
    err.iter()
        .map(String::as_str)
        .find(|line| line.starts_with("note: `guides` "))
}

#[test]
fn outside_git_and_with_no_commit_every_hub_is_judged_and_the_note_says_so() {
    let outside = run("verify --fast", &Fake::clean());
    let first = Fake::clean()
        .in_git("", "")
        .answering("quiet main", exits(1, ""))
        .answering("quiet HEAD", exits(1, ""))
        .answering("git ls-files", exits(0, "AGENTS.md\0"));
    let none = run("verify --fast", &first);

    assert!(
        note(&outside.err).is_some_and(
            |line| line.ends_with("The changed set is unknown, so it judged every hub.")
        ),
        "{:?}",
        outside.err
    );
    assert!(
        note(&none.err).is_some_and(
            |line| line.ends_with("The repository holds no commit, so it judged every hub.")
        ),
        "{:?}",
        none.err
    );
}

#[test]
fn a_deleted_file_wakes_the_stage_for_the_hubs_above_it() {
    let fake = Fake::clean().in_git("D\0tools/xtask/old.md\0", "");

    let changed = run("verify --fast", &fake);

    assert!(
        note(&changed.err).is_some_and(|line| line
            .ends_with("It judged the hubs above each changed path, and the hubs required there.")),
        "{:?}",
        changed.err
    );
}
