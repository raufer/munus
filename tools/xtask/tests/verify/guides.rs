// SPDX-License-Identifier: Apache-2.0
//! The lints on the guides, the hubs and the skills, each with a case that
//! must fail, replayed from a real run on a scratch repository's branch: the
//! tree with one plant committed, measured against `main`. Each case under
//! `cases/guides/` holds what git, cargo and the hubs' generator printed
//! there, the hubs and the sources the stage read (a hub that no changed
//! path is under cut to its first line, headings, markers and links; a
//! source cut to the doc line, the items and the lint ids that the stage
//! reads), and what the run printed; a case of the skills holds each skill's
//! index too, whole where a changed path is under the skill and cut to its
//! front matter otherwise.

use crate::fake::{Fake, exits, run};
use crate::known::{NONE, replayed};

/// The repository's settings of Claude Code, as committed.
const SETTINGS: &str = include_str!("../../../../.claude/settings.json");

/// The repository's settings turn off Claude Code's own commands of the
/// names it keeps.
///
/// Scenario: `.claude/settings.json` as committed, which no stage reads: a
/// change to it is a change to a file this binary reads, so that this test
/// runs.
///
/// Expected behavior:
/// - the file is JSON whose `env` sets `CLAUDE_CODE_DISABLE_SHIP` to the
///   text `1`.
#[test]
fn the_repository_s_settings_turn_off_claude_code_s_own_commands_of_the_names_it_keeps() {
    let settings: serde_json::Value = serde_json::from_str(SETTINGS).unwrap_or_default();

    assert_eq!(
        settings.pointer("/env/CLAUDE_CODE_DISABLE_SHIP"),
        Some(&serde_json::Value::from("1"))
    );
}

/// A hand edit within the allowance passes.
///
/// Scenario: a recorded change edits the hub of `munus` by hand, and the hub
/// stays within its allowance.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_hand_edit_within_the_allowance_passes() {
    assert_eq!(replayed(include_str!("cases/guides/control.txt")), NONE);
}

/// `GUIDE-002`: a hub past its lines and its tokens fails.
///
/// Scenario: a recorded change grows the hub of `munus`, of the plain class, to
/// 71 lines and 2,215 tokens, past its allowance of 60 lines and 600 tokens.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two `GUIDE-002` findings in `crates/hosts/munus/AGENTS.md`: at
///   line 1, for its tokens, and at line 61, the first past its lines.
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

/// `GUIDE-002`: a hub that the change grew ends 2% under its allowance.
///
/// Scenario: a recorded change grows the hub of `munus` to 597 tokens, under
/// its allowance of 600 and past the 2% that a grown hub keeps free.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `GUIDE-002` finding at `crates/hosts/munus/AGENTS.md:1`.
#[test]
fn guide_002_a_hub_that_the_change_grew_ends_two_percent_under_its_allowance() {
    assert_eq!(
        replayed(include_str!("cases/guides/grown.txt")),
        ["[GUIDE-002] crates/hosts/munus/AGENTS.md:1"]
    );
}

/// `GUIDE-002`: a chain whose allowances pass 7,800 tokens fails.
///
/// Scenario: a recorded change adds hubs in the kernel's section folder `s1`
/// and in two folders below it, so that the allowances of the hubs read on
/// the way to the deepest add up to 8,050 tokens.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `GUIDE-002` finding at
///   `crates/contexts/plane/domain/kernel/src/s1/a/b/AGENTS.md:1`.
#[test]
fn guide_002_a_chain_whose_allowances_pass_7_800_tokens_fails() {
    assert_eq!(
        replayed(include_str!("cases/guides/chain.txt")),
        ["[GUIDE-002] crates/contexts/plane/domain/kernel/src/s1/a/b/AGENTS.md:1"]
    );
}

/// `GUIDE-003`: a crate with no hub and a row with none fail, and the map above is stale.
///
/// Scenario: a recorded change adds the crate `egress` under the row `utils`,
/// with no hub for either.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives three findings, in order: `[gen]` at `crates/AGENTS.md:1`, the
///   map above, and `GUIDE-003` at `crates/utils/AGENTS.md:1` and at
///   `crates/utils/egress/AGENTS.md:1`.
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

/// `GUIDE-003`: a heading in the header, a section out of order and one beyond the list fail.
///
/// Scenario: a recorded change to the hub of `hosts` puts a heading in its
/// header, `## Map` out of order, and a section `## Notes` that no hub holds.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives three `GUIDE-003` findings in `crates/hosts/AGENTS.md`, one for
///   each fault, at lines 4, 19 and 29.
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

/// `GUIDE-003`: a language hub without its words, and a hub with words, fail.
///
/// Scenario: a recorded change takes `## Language` out of the hub of `cli`, a
/// language hub, and adds one to the hub of `munus`, of the plain class.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two `GUIDE-003` findings, in order: at `crates/cli/AGENTS.md:1`
///   and at `crates/hosts/munus/AGENTS.md:12`.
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

/// `GUIDE-001`: a link, a path, a code name and a lint id that name nothing fail.
///
/// Scenario: a recorded change adds a line to the hub of `munus` that holds a
/// code name, a link, a path and a lint id, each naming nothing, the id of a
/// family the registry holds and in no entry; beside them, a word of the
/// house form in no family the registry holds, a digest's name, which is no
/// id.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives four `GUIDE-001` findings at `crates/hosts/munus/AGENTS.md:12`,
///   one for each of the code name, the link, the path and the id, and none
///   for the digest's name.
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

/// `GUIDE-001` and `GUIDE-003`: a hub where none belongs, and that no link reaches, fails.
///
/// Scenario: a recorded change adds a hub in `tools/xtask`, a folder where no
/// hub belongs, and no link reaches it.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives three findings, in order: `[gen]` at `tools/AGENTS.md:1`, whose
///   map would link the hub on disk, and `GUIDE-001` and `GUIDE-003` at
///   `tools/xtask/AGENTS.md:1`.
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

/// `GUIDE-003`: a first line without its markers, and a map that never closes, fail.
///
/// Scenario: a recorded change leaves the generated map of the hub of `cli`
/// without its closing marker, and takes the markers of the generated first
/// line out of the hub of `wire`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two `GUIDE-003` findings, in order: at `crates/cli/AGENTS.md:23`
///   and at `crates/wire/AGENTS.md:1`.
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

/// A map edited by hand is stale for `gen`, and `gen` rewrites it.
///
/// Scenario: three recorded runs on a tree whose workspace hub has its
/// generated map edited by hand: `verify --fast`, `cargo xtask gen --check`,
/// and `cargo xtask gen`.
///
/// Expected behavior:
/// - the replay of `verify --fast` prints what the real run printed, and exits
///   1, with one `[gen]` finding at `crates/AGENTS.md:1`;
/// - the replay of `gen --check` prints what the real run printed, and exits
///   1, with the same one finding;
/// - in the run of `gen`, the note of `xtask hubs` says that it wrote
///   `crates/AGENTS.md`.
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

/// A crate's first doc line reworded leaves its hub, and the map above, stale.
///
/// Scenario: a recorded change rewords the first doc line of the program
/// `munus`.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - it gives two `[gen]` findings, in order: at `crates/hosts/AGENTS.md:1`
///   and at `crates/hosts/munus/AGENTS.md:1`.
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

/// `GUIDE-003`: a crate with no hub that the base holds is not reported for a change elsewhere.
///
/// Scenario: a recorded change on a base that holds the crate `egress` with
/// no hub; the change edits the hub of `munus` alone.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn guide_003_a_crate_with_no_hub_that_the_base_holds_is_not_reported_for_a_change_elsewhere() {
    // The base holds `crates/utils/egress` with no hub; the change edits the
    // program's hub alone, so the hubs it judges are those above that hub,
    // and `crates/utils` is not among them. The case `no-hub` is the same
    // crate in the change that adds it.
    assert_eq!(replayed(include_str!("cases/guides/elsewhere.txt")), NONE);
}

/// `GUIDE-004`: a skill under a name that Claude Code keeps fails.
///
/// Scenario: a recorded change adds a skill `ship`, well formed, whose index
/// states its folder's name, a name that Claude Code keeps for a command of
/// its own.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `GUIDE-004` finding at `.agents/skills/ship/SKILL.md:2`, the line of its
///   `name`.
#[test]
fn guide_004_a_skill_under_a_name_that_claude_code_keeps_fails() {
    assert_eq!(
        replayed(include_str!("cases/guides/skill-name.txt")),
        ["[GUIDE-004] .agents/skills/ship/SKILL.md:2"]
    );
}

/// `GUIDE-002`: a skill's index past its lines fails.
///
/// Scenario: a recorded change grows the index of the skill `guides` to 301
/// lines, one past its allowance of 300, and within its tokens.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `GUIDE-002` finding at `.agents/skills/guides/SKILL.md:301`, the first
///   line past its allowance.
#[test]
fn guide_002_a_skill_s_index_past_its_lines_fails() {
    assert_eq!(
        replayed(include_str!("cases/guides/skill-allowance.txt")),
        ["[GUIDE-002] .agents/skills/guides/SKILL.md:301"]
    );
}

/// A hand edit of a skill's index, under its one name and within its
/// allowance, passes.
///
/// Scenario: a recorded change edits the index of the skill `guides` by hand:
/// its name stays its folder's, and it stays within its allowance.
///
/// Expected behavior:
/// - the replay prints nothing, as the real run did, and exits 0.
#[test]
fn a_hand_edit_of_a_skill_s_index_under_its_name_and_within_its_allowance_passes() {
    assert_eq!(
        replayed(include_str!("cases/guides/skill-control.txt")),
        NONE
    );
}

/// The note of the stage `guides`, as `verify` printed it.
fn note(err: &[String]) -> Option<&str> {
    err.iter()
        .map(String::as_str)
        .find(|line| line.starts_with("note: `guides` "))
}

/// Outside git, and with no commit, every hub is judged, and the note says so.
///
/// Scenario: two runs of `verify --fast`: one outside a git repository, and one
/// in a repository that holds no commit, whose one file is the root hub.
///
/// Expected behavior:
/// - outside git, the note of `guides` ends by saying that the changed set is
///   unknown, so it judged every hub and every skill;
/// - with no commit, the note of `guides` ends by saying that the repository
///   holds no commit, so it judged every hub and every skill.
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
        note(&outside.err).is_some_and(|line| line
            .ends_with("The changed set is unknown, so it judged every hub and every skill.")),
        "{:?}",
        outside.err
    );
    assert!(
        note(&none.err).is_some_and(|line| line
            .ends_with("The repository holds no commit, so it judged every hub and every skill.")),
        "{:?}",
        none.err
    );
}

/// A deleted file wakes the stage for the hubs above it.
///
/// Scenario: in git, the change against `main` deletes a file of `tools/xtask`,
/// and nothing else.
///
/// Expected behavior:
/// - the note of `guides` ends by saying that it judged the hubs above each
///   changed path, the hubs required there, and each skill that holds a
///   changed path.
#[test]
fn a_deleted_file_wakes_the_stage_for_the_hubs_above_it() {
    let fake = Fake::clean().in_git("D\0tools/xtask/old.md\0", "");

    let changed = run("verify --fast", &fake);

    assert!(
        note(&changed.err).is_some_and(|line| line.ends_with(
            "It judged the hubs above each changed path, the hubs required there, and each skill that holds a changed path."
        )),
        "{:?}",
        changed.err
    );
}

/// A change that touches no guide leaves the stage asleep, and its note says
/// what the change does not touch.
///
/// Scenario: in git, the change against `main` edits a page of `docs/`, and
/// nothing else.
///
/// Expected behavior:
/// - the note of `guides` is, whole, that it did not run: the change touches
///   no hub, no skill, not `crates/map.toml`, no manifest and not the lints,
///   and deletes nothing.
#[test]
fn a_change_that_touches_no_guide_leaves_the_stage_asleep_and_its_note_says_so() {
    let fake = Fake::clean().in_git("M\0docs/kit.md\0", "");

    let changed = run("verify --fast", &fake);

    assert_eq!(
        note(&changed.err),
        Some(
            "note: `guides` did not run. The change touches no hub, no skill, not `crates/map.toml`, no manifest and not the lints, and deletes nothing."
        )
    );
}

/// `GUIDE-004`: of the folders under the skills' folder, one with no index
/// fails, one named as its folder passes, and a file beside them is no skill.
///
/// Scenario: outside a git repository, where every hub and every skill is
/// judged, the tree holds three files under the skills' folder: the index of
/// a skill `guides`, whose front matter states that name; a reference in a
/// folder `drafts`, which holds no index; and a file `notes.md` that lies in
/// no folder.
///
/// Expected behavior:
/// - `verify --fast` exits 1;
/// - it prints one finding, whole: `GUIDE-004` at line 1 of the index that
///   `drafts` lacks;
/// - it prints none for `guides`, and none for the file.
#[test]
fn guide_004_a_folder_of_the_skills_with_no_index_fails_and_a_file_beside_them_is_no_skill() {
    let fake = Fake::clean()
        .with_file("/r/.agents/skills/drafts/references/notes.md", "# Notes\n")
        .with_file(
            "/r/.agents/skills/guides/SKILL.md",
            "---\nname: guides\ndescription: How the guides are written.\n---\n\n# Guides\n",
        )
        .with_file("/r/.agents/skills/notes.md", "# Notes\n");

    let judged = run("verify --fast", &fake);

    assert_eq!(judged.exit, xtask::finding::Exit::Findings);
    assert_eq!(
        judged.out,
        [
            "[GUIDE-004] .agents/skills/drafts/SKILL.md:1: The folder `.agents/skills/drafts` holds no `SKILL.md`, and every folder under `.agents/skills/` is a skill, which an agent loads by its index. — fix: Write `.agents/skills/drafts/SKILL.md`, opening with a front matter that states `name: drafts`, or remove the folder."
        ]
    );
}
