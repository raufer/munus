// SPDX-License-Identifier: Apache-2.0
//! `GUIDE-002`: each hub within its class's allowance in lines and tokens,
//! a hub that the change grew 2% under it, the allowances along every chain
//! within 7,800 tokens, the hubs of a chain within 32 KiB, and each skill's
//! index within 300 lines and 5,000 tokens.
//!
//! A token is four characters, rounded up. A chain is what one session
//! reads: the root, each hub above, and the hub itself; its allowance is
//! the sum of theirs, for each place on it that holds a hub or must. A
//! skill's index is read when its skill is loaded, on no chain, so it has an
//! allowance of its own, which it may fill.

use std::collections::BTreeSet;

use crate::finding::Finding;
use crate::finding::lints::House;
use crate::stages::guides::Scope;
use crate::stages::guides::class::{CHAIN_BYTES, CHAIN_TOKENS};
use crate::stages::guides::tree::{Tree, hub_path, index_path};

/// The lint's id.
pub const ID: House = House::Guide002;

/// How far under its allowance a hub that the change grew ends, in percent.
pub const HEADROOM: usize = 2;

/// The most lines a skill's index holds.
pub const INDEX_LINES: usize = 300;

/// The most tokens a skill's index holds.
pub const INDEX_TOKENS: usize = 5_000;

/// What a skill's index over its allowance does instead of dropping what
/// is true and needed.
const INDEX_FIX: &str = "Bring the index within its allowance without dropping what is true and needed: move its depth to a reference under the skill's `references/`, or say it in fewer words";

/// What a hub over its allowance does instead of dropping a rule.
const FIX: &str = "Bring the hub within its allowance without dropping a rule: move each rule to the hub that owns it, or make it a line that points at the rule's one home";

/// Returns how many tokens `text` holds: four characters each, rounded up.
#[must_use]
pub fn tokens(text: &str) -> usize {
    text.chars().count().div_ceil(4)
}

/// Names whether the change grew a hub.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Growth {
    /// It holds more characters than at the base, or is new.
    Grown,
    /// It holds no more than at the base, or the base is unknown.
    Kept,
}

/// Returns the most tokens a hub of `allowance` may hold: all of them, or
/// [`HEADROOM`] percent fewer when the change grew it.
#[must_use]
pub const fn ceiling(allowance: usize, growth: Growth) -> usize {
    match growth {
        Growth::Grown => allowance * (100 - HEADROOM) / 100,
        Growth::Kept => allowance,
    }
}

/// Returns `GUIDE-002`'s findings over the hubs with a class and the
/// skills' indexes that `scope` judges; `grown` names the folders of the
/// hubs that the change grew.
#[must_use]
pub fn findings(tree: &Tree, scope: &Scope, grown: &BTreeSet<String>) -> Vec<Finding> {
    let mut found = Vec::new();
    for (folder, text) in tree.hubs.iter().filter(|(folder, _)| scope.covers(folder)) {
        let Some(class) = tree.class(folder) else {
            continue;
        };
        let path = hub_path(folder);
        let lines = text.lines().count();
        if lines > class.lines() {
            found.push(Finding::new(
                ID,
                &path,
                u32::try_from(class.lines() + 1).unwrap_or(u32::MAX),
                &format!(
                    "The hub holds {lines} lines, and {} holds {} at most",
                    class.name(),
                    class.lines()
                ),
                FIX,
            ));
        }
        let held = tokens(text);
        let growth = if grown.contains(folder) {
            Growth::Grown
        } else {
            Growth::Kept
        };
        let cap = ceiling(class.tokens(), growth);
        if held > cap {
            let message = if cap < class.tokens() {
                format!(
                    "The change grew the hub to {} tokens, four characters each, and a hub that a change grows ends {HEADROOM}% under its allowance of {}: {} at most",
                    thousands(held),
                    thousands(class.tokens()),
                    thousands(cap)
                )
            } else {
                format!(
                    "The hub holds {} tokens, four characters each, and {} holds {} at most",
                    thousands(held),
                    class.name(),
                    thousands(class.tokens())
                )
            };
            found.push(Finding::new(ID, &path, 1, &message, FIX));
        }
        found.extend(chain(tree, folder));
    }
    found.extend(indexes(tree, scope));
    found
}

/// The findings of the skills' indexes that `scope` judges: each within
/// [`INDEX_LINES`] and [`INDEX_TOKENS`].
fn indexes(tree: &Tree, scope: &Scope) -> Vec<Finding> {
    let mut found = Vec::new();
    for (folder, index) in tree
        .skills
        .iter()
        .filter(|(folder, _)| scope.covers(folder))
    {
        let Some(index) = index else {
            continue;
        };
        let path = index_path(folder);
        let lines = index.lines().count();
        if lines > INDEX_LINES {
            found.push(Finding::new(
                ID,
                &path,
                u32::try_from(INDEX_LINES + 1).unwrap_or(u32::MAX),
                &format!(
                    "The index holds {lines} lines, and a skill's index holds {INDEX_LINES} at most"
                ),
                INDEX_FIX,
            ));
        }
        let held = tokens(index);
        if held > INDEX_TOKENS {
            found.push(Finding::new(
                ID,
                &path,
                1,
                &format!(
                    "The index holds {} tokens, four characters each, and a skill's index holds {} at most",
                    thousands(held),
                    thousands(INDEX_TOKENS)
                ),
                INDEX_FIX,
            ));
        }
    }
    found
}

/// The findings of the chain that ends at the hub in `folder`.
fn chain(tree: &Tree, folder: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    let path = hub_path(folder);
    let links = tree.chain(folder);
    let parts: Vec<(String, usize)> = links
        .iter()
        .filter_map(|link| {
            tree.class(link)
                .map(|class| (hub_path(link), class.tokens()))
        })
        .collect();
    let allowed: usize = parts.iter().map(|(_, tokens)| tokens).sum();
    if allowed > CHAIN_TOKENS {
        let shown: Vec<String> = parts
            .iter()
            .map(|(hub, tokens)| format!("`{hub}` {}", thousands(*tokens)))
            .collect();
        found.push(Finding::new(
            ID,
            &path,
            1,
            &format!(
                "The allowances of the hubs read on the way to this hub add up to {} tokens ({}), over the {} that a chain holds",
                thousands(allowed),
                shown.join(", "),
                thousands(CHAIN_TOKENS)
            ),
            &format!(
                "Move this hub's rules into the hub of the folder above, and remove this hub, so that the chain's allowances add up to {} at most",
                thousands(CHAIN_TOKENS)
            ),
        ));
    }
    let bytes: usize = links
        .iter()
        .filter_map(|link| tree.hubs.get(link))
        .map(String::len)
        .sum();
    if bytes > CHAIN_BYTES {
        found.push(Finding::new(
            ID,
            &path,
            1,
            &format!(
                "The hubs read on the way to this hub hold {} bytes together, over the {} at which a reader stops adding hubs",
                thousands(bytes),
                thousands(CHAIN_BYTES)
            ),
            "Write the hubs of this chain in fewer bytes: a character past ASCII, such as `—`, costs two bytes or more",
        ));
    }
    found
}

/// `number` with a comma between each three digits.
fn thousands(number: usize) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Growth, ceiling, findings, thousands, tokens};
    use crate::context::{Change, Changed};
    use crate::stages::guides::Scope;
    use crate::stages::guides::tree::Tree;
    use std::collections::BTreeSet;

    /// A chain of hubs within its allowances in tokens, and past 32 KiB in
    /// bytes, is a finding.
    ///
    /// Scenario: three hubs, the root, `crates` and `crates/cli`, each written
    /// in a character of three bytes so that each is within its allowance in
    /// tokens and the chain to `crates/cli` holds 50,400 bytes; then the same
    /// tree without the hub of `crates/cli`.
    ///
    /// Expected behavior:
    /// - the chain gives one finding;
    /// - it opens as a `GUIDE-002` finding at line 1 of `crates/cli/AGENTS.md`,
    ///   whose message opens by saying the hubs read on the way to it hold
    ///   50,400 bytes together, over the 32,768;
    /// - without the hub of `crates/cli`, there is no finding.
    #[test]
    fn a_chain_within_its_allowances_in_tokens_past_32_kib_in_bytes_fails() {
        // Each `—` is one character and three bytes, so every hub is within
        // its tokens and the chain to `crates/cli` holds 50,400 bytes.
        let mut tree = Tree::default();
        for (folder, characters) in [("", 4_000), ("crates", 3_200), ("crates/cli", 9_600)] {
            tree.hubs.insert(folder.to_owned(), "—".repeat(characters));
        }

        let found: Vec<String> = findings(&tree, &Scope::All, &BTreeSet::new())
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("[GUIDE-002] crates/cli/AGENTS.md:1: The hubs read on the way to this hub hold 50,400 bytes together, over the 32,768"));
        tree.hubs.remove("crates/cli");
        assert_eq!(findings(&tree, &Scope::All, &BTreeSet::new()), Vec::new());
    }

    /// Returns the findings of a tree whose one skill, `guides`, has an
    /// index of the lines that `groups` gives, each a count of lines and
    /// their width in characters, the line's end among them, written in the
    /// character `fill`; each finding as the line it prints.
    fn index_of(fill: char, groups: &[(usize, usize)]) -> Vec<String> {
        let mut tree = Tree::default();
        let index: String = groups
            .iter()
            .map(|(lines, width)| {
                format!("{}\n", fill.to_string().repeat(width - 1)).repeat(*lines)
            })
            .collect();
        tree.skills
            .insert(".agents/skills/guides".to_owned(), Some(index));
        findings(&tree, &Scope::All, &BTreeSet::new())
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    /// A skill's index may fill its allowance of 300 lines and 5,000 tokens,
    /// and one line or one token more is a finding.
    ///
    /// Scenario: four indexes of the skill `guides`: one of 300 lines and
    /// 20,000 characters, which are 5,000 tokens; the same written in a
    /// character of three bytes, which is 60,000 bytes and still 5,000
    /// tokens; one of 301 lines and 3,010 characters; and one of 300 lines and
    /// 20,001 characters, which are 5,001 tokens.
    ///
    /// Expected behavior:
    /// - the first gives no finding;
    /// - the one written in a character of three bytes gives none either: a
    ///   token is four characters, and not four bytes;
    /// - the second gives the one finding of its lines, whole: `GUIDE-002` at
    ///   line 301 of the index, the first past its allowance;
    /// - the third gives the one finding of its tokens, whole: `GUIDE-002` at
    ///   line 1 of the index.
    #[test]
    fn a_skill_s_index_may_fill_its_allowance_and_one_line_or_token_more_fails() {
        assert_eq!(index_of('a', &[(100, 68), (200, 66)]), Vec::<String>::new());
        assert_eq!(index_of('—', &[(100, 68), (200, 66)]), Vec::<String>::new());
        assert_eq!(
            index_of('a', &[(301, 10)]),
            [
                "[GUIDE-002] .agents/skills/guides/SKILL.md:301: The index holds 301 lines, and a skill's index holds 300 at most. — fix: Bring the index within its allowance without dropping what is true and needed: move its depth to a reference under the skill's `references/`, or say it in fewer words."
            ]
        );
        assert_eq!(
            index_of('a', &[(99, 68), (1, 69), (200, 66)]),
            [
                "[GUIDE-002] .agents/skills/guides/SKILL.md:1: The index holds 5,001 tokens, four characters each, and a skill's index holds 5,000 at most. — fix: Bring the index within its allowance without dropping what is true and needed: move its depth to a reference under the skill's `references/`, or say it in fewer words."
            ]
        );
    }

    /// A skill's index is judged when its skill holds a changed path, and a
    /// folder with no index has no allowance to pass.
    ///
    /// Scenario: the skill `guides` with an index of 301 lines, and a folder
    /// `drafts` of the skills that holds no index; a change against `main` of
    /// a hub alone, then a change of a reference of `guides`, then a change
    /// of a file of `drafts`.
    ///
    /// Expected behavior:
    /// - the change of the hub gives no finding;
    /// - the change of the file of `drafts` gives none: a folder with no
    ///   index has no allowance to pass;
    /// - the change of the reference gives one, at line 301 of the index of
    ///   `guides`.
    #[test]
    fn a_skill_s_index_is_judged_when_its_skill_holds_a_changed_path() {
        let mut tree = Tree::default();
        tree.skills
            .insert(".agents/skills/guides".to_owned(), Some("a\n".repeat(301)));
        tree.skills.insert(".agents/skills/drafts".to_owned(), None);
        let change = |path: &str| {
            Scope::of(&Change::Known {
                base: "main".to_owned(),
                from: "0123".to_owned(),
                paths: vec![Changed {
                    path: path.to_owned(),
                    deleted: false,
                }],
            })
        };

        let hub = findings(&tree, &change("docs/AGENTS.md"), &BTreeSet::new());
        let reference: Vec<String> = findings(
            &tree,
            &change(".agents/skills/guides/references/hubs.md"),
            &BTreeSet::new(),
        )
        .iter()
        .map(ToString::to_string)
        .collect();

        assert_eq!(hub, Vec::new());
        assert_eq!(
            findings(
                &tree,
                &change(".agents/skills/drafts/notes.md"),
                &BTreeSet::new()
            ),
            Vec::new()
        );
        assert_eq!(reference.len(), 1, "{reference:?}");
        assert!(reference[0].starts_with("[GUIDE-002] .agents/skills/guides/SKILL.md:301: "));
    }

    /// A token is four characters, rounded up, and not four bytes.
    ///
    /// Scenario: four texts: empty, four letters, five letters, and four
    /// characters two of which take three bytes each.
    ///
    /// Expected behavior:
    /// - the empty text is 0 tokens;
    /// - four letters are 1 token, and five are 2;
    /// - the four characters of more bytes are 1 token.
    #[test]
    fn a_token_is_four_characters_rounded_up_and_not_four_bytes() {
        assert_eq!(tokens(""), 0);
        assert_eq!(tokens("abcd"), 1);
        assert_eq!(tokens("abcde"), 2);
        assert_eq!(tokens("— — "), 1);
    }

    /// A hub that the change grew ends two percent under its allowance, and one
    /// it kept may fill it.
    ///
    /// Scenario: the allowances in tokens of a language hub, a hub and a map
    /// hub, each for a hub that grew; and the root's, for a hub that the change
    /// kept.
    ///
    /// Expected behavior:
    /// - a grown language hub ends at 2,352 tokens of 2,400;
    /// - a grown hub ends at 588 of 600;
    /// - a grown map hub ends at 245 of 250;
    /// - the kept root may hold its whole 1,200.
    #[test]
    fn a_grown_hub_ends_two_percent_under_its_allowance() {
        assert_eq!(ceiling(2_400, Growth::Grown), 2_352);
        assert_eq!(ceiling(600, Growth::Grown), 588);
        assert_eq!(ceiling(250, Growth::Grown), 245);
        assert_eq!(ceiling(1_200, Growth::Kept), 1_200);
    }

    /// Numbers are written with commas between their thousands.
    ///
    /// Scenario: 7, 7,800, 32,768 and 1,234,567.
    ///
    /// Expected behavior:
    /// - they are written `7`, `7,800`, `32,768` and `1,234,567`.
    #[test]
    fn numbers_are_written_with_commas() {
        assert_eq!(thousands(7), "7");
        assert_eq!(thousands(7_800), "7,800");
        assert_eq!(thousands(32_768), "32,768");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }
}
