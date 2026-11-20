// SPDX-License-Identifier: Apache-2.0
//! `GUIDE-002`: each hub within its class's allowance in lines and tokens,
//! a hub that the change grew 2% under it, the allowances along every chain
//! within 7,800 tokens, and the hubs of a chain within 32 KiB.
//!
//! A token is four characters, rounded up. A chain is what one session
//! reads: the root, each hub above, and the hub itself; its allowance is
//! the sum of theirs, for each place on it that holds a hub or must.

use std::collections::BTreeSet;

use crate::finding::Finding;
use crate::stages::guides::Scope;
use crate::stages::guides::class::{CHAIN_BYTES, CHAIN_TOKENS};
use crate::stages::guides::tree::{Tree, hub_path};

/// The lint's id.
pub const ID: &str = "GUIDE-002";

/// How far under its allowance a hub that the change grew ends, in percent.
pub const HEADROOM: usize = 2;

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

/// Returns `GUIDE-002`'s findings over the hubs with a class that `scope`
/// judges; `grown` names the folders of the hubs that the change grew.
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
    use crate::stages::guides::Scope;
    use crate::stages::guides::tree::Tree;
    use std::collections::BTreeSet;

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

    #[test]
    fn a_token_is_four_characters_rounded_up_and_not_four_bytes() {
        assert_eq!(tokens(""), 0);
        assert_eq!(tokens("abcd"), 1);
        assert_eq!(tokens("abcde"), 2);
        assert_eq!(tokens("— — "), 1);
    }

    #[test]
    fn a_grown_hub_ends_two_percent_under_its_allowance() {
        assert_eq!(ceiling(2_400, Growth::Grown), 2_352);
        assert_eq!(ceiling(600, Growth::Grown), 588);
        assert_eq!(ceiling(250, Growth::Grown), 245);
        assert_eq!(ceiling(1_200, Growth::Kept), 1_200);
    }

    #[test]
    fn numbers_are_written_with_commas() {
        assert_eq!(thousands(7), "7");
        assert_eq!(thousands(7_800), "7,800");
        assert_eq!(thousands(32_768), "32,768");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }
}
