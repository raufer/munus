// SPDX-License-Identifier: Apache-2.0
//! `GUIDE-004`: every folder under `.agents/skills/` holds an index,
//! `SKILL.md`, whose front matter states the folder's name as its `name`,
//! and that name is none that [`KEPT`] lists.
//!
//! The front matter is the lines between a first line `---` and the next
//! such line. Its `name` is the text after `name:` on the first of those
//! lines that opens so, read as written: a name in quotes is read with its
//! quotes, so an index writes its name plain.
//!
//! One fault is one finding, at the index. A `name` that is not the
//! folder's is reported alone, since the skill's name is then in doubt; a
//! name that the list holds is reported where the two agree.

use crate::finding::Finding;
use crate::finding::lints::House;
use crate::stages::guides::Scope;
use crate::stages::guides::tree::{INDEX, SKILLS, Tree, index_path};

/// The lint's id.
pub const ID: House = House::Guide004;

/// The names that Claude Code keeps for commands of its own: it can load
/// its own command in place of a skill of the repository under one of them.
/// The list knows the names it holds and no other, so a name that Claude
/// Code comes to keep is added here.
pub const KEPT: [&str; 3] = ["ship", "ship-local", "steward"];

/// This file, where a finding sends its reader for the list.
const HOME: &str = "tools/xtask/src/stages/guides/skills.rs";

/// The line that opens a front matter, and the line that closes it.
const FENCE: &str = "---";

/// The key of a front matter under which a skill states its name.
const KEY: &str = "name:";

/// Returns `GUIDE-004`'s findings over the skills that `scope` judges.
#[must_use]
pub fn findings(tree: &Tree, scope: &Scope) -> Vec<Finding> {
    tree.skills
        .iter()
        .filter(|(folder, _)| scope.covers(folder))
        .filter_map(|(folder, index)| finding(folder, index.as_deref()))
        .collect()
}

/// The finding of the skill in `folder`, whose index holds `index`; `None`
/// when the skill's one name is its folder's and the list does not hold it.
fn finding(folder: &str, index: Option<&str>) -> Option<Finding> {
    let path = index_path(folder);
    let name = folder.rsplit('/').next().unwrap_or(folder);
    let Some(index) = index else {
        return Some(Finding::new(
            ID,
            &path,
            1,
            &format!(
                "The folder `{folder}` holds no `{INDEX}`, and every folder under `{SKILLS}/` is a skill, which an agent loads by its index"
            ),
            &format!(
                "Write `{path}`, opening with a front matter that states `name: {name}`, or remove the folder"
            ),
        ));
    };
    let Some((line, stated)) = stated(index) else {
        return Some(Finding::new(
            ID,
            &path,
            1,
            "The index states no `name`: it opens with no front matter, the lines between a first line `---` and the next such line, or no line of its front matter opens with `name:`",
            &format!(
                "Open the index with a front matter that states `name: {name}`, the folder's name"
            ),
        ));
    };
    if stated != name {
        return Some(Finding::new(
            ID,
            &path,
            line,
            &format!(
                "The index states the name `{stated}`, and its folder is `{name}`, so the skill has two names"
            ),
            &format!(
                "Write `name: {name}`, plain, or rename the folder, so that the skill has one name"
            ),
        ));
    }
    KEPT.contains(&name).then(|| {
        Finding::new(
            ID,
            &path,
            line,
            &format!("The skill is named `{name}`, a name that Claude Code keeps for a command of its own, so a session can load that command in place of this skill"),
            &format!("Give the skill another name, as its folder's name and as its `name`; `KEPT` of `{HOME}` lists the names that Claude Code keeps"),
        )
    })
}

/// The name that an index's front matter states, with its line, counted
/// from 1; `None` when the index opens with no front matter, its front
/// matter never closes, or no line of it opens with [`KEY`].
fn stated(index: &str) -> Option<(u32, &str)> {
    let mut lines = index.lines().map(str::trim_end);
    if lines.next() != Some(FENCE) {
        return None;
    }
    let mut name = None;
    for (line, number) in lines.zip(2_u32..) {
        if line == FENCE {
            return name;
        }
        if name.is_none() {
            name = line.strip_prefix(KEY).map(|name| (number, name.trim()));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{findings, stated};
    use crate::context::{Change, Changed};
    use crate::stages::guides::Scope;
    use crate::stages::guides::tree::Tree;

    /// Returns an index whose front matter states `name`, and a description.
    fn written(name: &str) -> String {
        format!("---\nname: {name}\ndescription: >-\n  How it is done.\n---\n\n# A skill\n")
    }

    /// Returns a tree whose skills are `skills`, each a folder's name under
    /// the skills' folder and its index.
    fn tree(skills: &[(&str, Option<&str>)]) -> Tree {
        let mut tree = Tree::default();
        for (name, index) in skills {
            tree.skills
                .insert(format!(".agents/skills/{name}"), index.map(str::to_owned));
        }
        tree
    }

    /// Returns every finding of `tree`, each as the line it prints.
    fn found(tree: &Tree, scope: &Scope) -> Vec<String> {
        findings(tree, scope)
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    /// A skill whose one name is its folder's, and no name that Claude Code
    /// keeps, passes.
    ///
    /// Scenario: two skills, `guides` and `shipping`, each with an index
    /// whose front matter states its folder's name; `shipping` only opens
    /// with a name that the list holds.
    ///
    /// Expected behavior:
    /// - there is no finding.
    #[test]
    fn a_skill_named_as_its_folder_and_by_no_kept_name_passes() {
        let (guides, shipping) = (written("guides"), written("shipping"));
        let tree = tree(&[
            ("guides", Some(guides.as_str())),
            ("shipping", Some(shipping.as_str())),
        ]);

        assert_eq!(found(&tree, &Scope::All), Vec::<String>::new());
    }

    /// Each name that Claude Code keeps is refused as a skill's name.
    ///
    /// Scenario: three skills, each in a folder of a name that Claude Code
    /// keeps, `ship`, `ship-local` and `steward`, and each with an index
    /// that states its folder's name. What varies is the name.
    ///
    /// Expected behavior:
    /// - each skill gives the one finding of its name, whole: `GUIDE-004` at
    ///   line 2 of its index, the line of its `name`, saying that Claude Code
    ///   keeps the name, with the fix that names the list.
    #[test]
    fn each_name_that_claude_code_keeps_is_refused_as_a_skill_s_name() {
        for name in ["ship", "ship-local", "steward"] {
            let text = written(name);
            let tree = tree(&[(name, Some(text.as_str()))]);

            assert_eq!(
                found(&tree, &Scope::All),
                [format!(
                    "[GUIDE-004] .agents/skills/{name}/SKILL.md:2: The skill is named `{name}`, a name that Claude Code keeps for a command of its own, so a session can load that command in place of this skill. — fix: Give the skill another name, as its folder's name and as its `name`; `KEPT` of `tools/xtask/src/stages/guides/skills.rs` lists the names that Claude Code keeps."
                )],
            );
        }
    }

    /// A name that is not its folder's is one finding, at the name's line.
    ///
    /// Scenario: a skill in the folder `landing` whose index states the name
    /// `ship`, which the list holds, on its third line, below its
    /// description.
    ///
    /// Expected behavior:
    /// - the one finding is `GUIDE-004` at line 3 of the index, saying that
    ///   the skill has two names, with the fix that gives the folder's;
    /// - the kept name gives no second finding.
    #[test]
    fn a_name_that_is_not_its_folder_s_is_one_finding_at_the_name_s_line() {
        let text = "---\ndescription: It lands.\nname: ship\n---\n";
        let tree = tree(&[("landing", Some(text))]);

        assert_eq!(
            found(&tree, &Scope::All),
            [
                "[GUIDE-004] .agents/skills/landing/SKILL.md:3: The index states the name `ship`, and its folder is `landing`, so the skill has two names. — fix: Write `name: landing`, plain, or rename the folder, so that the skill has one name."
            ],
        );
    }

    /// An index that states no name is a finding at its first line.
    ///
    /// Scenario: six indexes of the skill `guides`: two with no front
    /// matter, whose text holds a line that opens with `name:`, the second
    /// with a line `---` below it; two whose front matter holds no such
    /// line, with one below it, the second with a line `---` lower still; one
    /// whose front matter never closes; and one whose name is indented under
    /// another key. What varies is the index.
    ///
    /// Expected behavior:
    /// - each gives the one finding, whole: `GUIDE-004` at line 1 of the
    ///   index, saying that it states no `name`, with the fix that gives the
    ///   folder's name.
    #[test]
    fn an_index_that_states_no_name_is_a_finding_at_its_first_line() {
        let cases = [
            "# Guides\n\nname: guides\n",
            "# Guides\n\nname: guides\n\n---\n",
            "---\ndescription: How.\n---\n\nname: guides\n",
            "---\ndescription: How.\n---\n\nname: guides\n\n---\n",
            "---\nname: guides\ndescription: How.\n",
            "---\nmetadata:\n  name: guides\n---\n",
        ];
        for text in cases {
            let tree = tree(&[("guides", Some(text))]);

            assert_eq!(
                found(&tree, &Scope::All),
                [
                    "[GUIDE-004] .agents/skills/guides/SKILL.md:1: The index states no `name`: it opens with no front matter, the lines between a first line `---` and the next such line, or no line of its front matter opens with `name:`. — fix: Open the index with a front matter that states `name: guides`, the folder's name."
                ],
                "{text}"
            );
        }
    }

    /// A folder of the skills that holds no index is a finding.
    ///
    /// Scenario: a folder `drafts` under the skills' folder, which holds no
    /// index.
    ///
    /// Expected behavior:
    /// - the one finding is `GUIDE-004` at line 1 of the index it lacks,
    ///   saying that the folder holds none, with the fix that writes it or
    ///   removes the folder.
    #[test]
    fn a_folder_of_the_skills_that_holds_no_index_is_a_finding() {
        let tree = tree(&[("drafts", None)]);

        assert_eq!(
            found(&tree, &Scope::All),
            [
                "[GUIDE-004] .agents/skills/drafts/SKILL.md:1: The folder `.agents/skills/drafts` holds no `SKILL.md`, and every folder under `.agents/skills/` is a skill, which an agent loads by its index. — fix: Write `.agents/skills/drafts/SKILL.md`, opening with a front matter that states `name: drafts`, or remove the folder."
            ],
        );
    }

    /// A change judges the skills that hold a changed path, and no other.
    ///
    /// Scenario: two skills under names that Claude Code keeps, `ship` and
    /// `steward`; a change against `main` of a reference of `ship` alone,
    /// then a change of a hub alone.
    ///
    /// Expected behavior:
    /// - the change of the reference gives the finding of `ship`, and none
    ///   of `steward`;
    /// - the change of the hub gives no finding.
    #[test]
    fn a_change_judges_the_skills_that_hold_a_changed_path_and_no_other() {
        let (ship, steward) = (written("ship"), written("steward"));
        let tree = tree(&[
            ("ship", Some(ship.as_str())),
            ("steward", Some(steward.as_str())),
        ]);
        let change = |path: &str| Change::Known {
            base: "main".to_owned(),
            from: "0123".to_owned(),
            paths: vec![Changed {
                path: path.to_owned(),
                deleted: false,
            }],
        };

        let reference = found(
            &tree,
            &Scope::of(&change(".agents/skills/ship/references/landing.md")),
        );
        let hub = found(&tree, &Scope::of(&change("tools/AGENTS.md")));

        assert_eq!(reference.len(), 1, "{reference:?}");
        assert!(reference[0].starts_with("[GUIDE-004] .agents/skills/ship/SKILL.md:2: "));
        assert_eq!(hub, Vec::<String>::new());
    }

    /// A front matter's name is read as written, with its line.
    ///
    /// Scenario: three front matters: one whose name follows a description
    /// of two lines, one whose name is in quotes, and one whose fences and
    /// name carry spaces at their ends.
    ///
    /// Expected behavior:
    /// - the first states `guides` at line 5;
    /// - the second states the name with its quotes, at line 2;
    /// - the third states `guides` at line 2.
    #[test]
    fn a_front_matter_s_name_is_read_as_written_with_its_line() {
        assert_eq!(
            stated("---\ndescription: >-\n  How the guides\n  are written.\nname: guides\n---\n"),
            Some((5, "guides"))
        );
        assert_eq!(
            stated("---\nname: \"guides\"\n---\n"),
            Some((2, "\"guides\""))
        );
        assert_eq!(stated("--- \nname:  guides \n---  \n"), Some((2, "guides")));
    }
}
