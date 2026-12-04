// SPDX-License-Identifier: Apache-2.0
//! Holds the names a tool's lists give to the members of the workspace: a
//! name that is neither a member's word nor a crate or tool the map gives a
//! section is a fault. The map read alone cannot tell, since a member it does
//! not name is known only from the workspace ([`super::check`] checks the map
//! whole by itself).

use crate::finding::Finding;
use crate::map::table::{Table, fault};

/// Returns a fault for each name in the `may_import` or `tests_may_import` of
/// a tool the workspace holds that is neither the word of a member nor a
/// crate or tool the map gives a section, at the tool's section of `text`: a
/// name the judge could never match lets nothing in, and reads as if it did.
/// `words` are the members' words; the lists of a tool the workspace does not
/// hold are not read, since nothing is judged by them.
#[must_use]
pub fn unknown(table: &Table, text: &str, words: &[&str]) -> Vec<Finding> {
    let mut faults = Vec::new();
    for known in table
        .tools
        .iter()
        .filter(|known| words.contains(&known.name.as_str()))
    {
        let at = text.find(&format!("[tool.{}]", known.name)).unwrap_or(0);
        let lists = [
            ("may_import", &known.may_import),
            ("tests_may_import", &known.tests_may_import),
        ];
        for (list, names) in lists {
            let sure = |name: &&String| {
                words.contains(&name.as_str())
                    || table.crates.iter().any(|rule| &&rule.name == name)
                    || table.tools.iter().any(|tool| &&tool.name == name)
            };
            for unknown in names.iter().filter(|name| !sure(name)) {
                faults.push(fault(
                    text,
                    at,
                    &format!(
                        "`{list}` of `[tool.{}]` names `{unknown}`, which is no crate or tool of the workspace.",
                        known.name
                    ),
                    "Name a member by its word, the name the map gives it, or take the name out.",
                ));
            }
        }
    }
    faults
}

#[cfg(test)]
mod tests {
    use crate::map::read::read;

    /// The tree's own map.
    const MAP: &str = include_str!("../../../../crates/map.toml");

    /// A name in a held tool's lists that is no member's word is a fault at
    /// the tool's section, and the lists of a tool not held are not read.
    ///
    /// Scenario: the tree's map, read whole, against the words of a workspace
    /// that holds `replay` and `replay-machine` and the crates they name but
    /// `store`; then the map with `kernell` in `replay`'s `may_import`; then
    /// the tree's map against a workspace that holds `xtask` and `replay`
    /// alone, whose names `kernel`, `cel` and `wire` each have a section of
    /// the map; then against a workspace that holds `replay-machine` and the
    /// crates it names but `replay` and `store`.
    ///
    /// Expected behavior:
    /// - `store` in `tests_may_import` of `replay-machine` is one fault, at
    ///   line 126;
    /// - `kernell` in `may_import` of `replay` is one more, at line 123;
    /// - with no `replay-machine` held, nothing is a fault: a name the map
    ///   gives a section is known;
    /// - with no `replay` held, `store` alone is a fault: `replay` is a tool
    ///   the map gives a section, so it is known.
    #[test]
    fn a_name_in_a_held_tool_s_lists_that_is_no_member_is_a_fault_at_its_section() {
        let held = [
            "xtask",
            "replay",
            "replay-machine",
            "kernel",
            "cel",
            "wire",
            "machine",
            "store-embedded",
        ];
        let found = |text: &str, words: &[&str]| -> Vec<String> {
            let table = read(text).expect("the map reads");
            super::unknown(&table, text, words)
                .into_iter()
                .map(|finding| format!("{}: {}", finding.line, finding.message))
                .collect()
        };
        let misspelt = MAP.replacen(
            "may_import = [\"kernel\", \"cel\", \"wire\"]",
            "may_import = [\"kernell\", \"cel\", \"wire\"]",
            1,
        );

        assert_eq!(
            found(MAP, &held),
            [
                "126: `tests_may_import` of `[tool.replay-machine]` names `store`, which is no crate or tool of the workspace."
            ]
        );
        assert_eq!(
            found(&misspelt, &held),
            [
                "123: `may_import` of `[tool.replay]` names `kernell`, which is no crate or tool of the workspace.",
                "126: `tests_may_import` of `[tool.replay-machine]` names `store`, which is no crate or tool of the workspace.",
            ]
        );
        assert_eq!(found(MAP, &["xtask", "replay"]), Vec::<String>::new());
        assert_eq!(
            found(
                MAP,
                &[
                    "xtask",
                    "replay-machine",
                    "kernel",
                    "machine",
                    "store-embedded"
                ]
            ),
            [
                "126: `tests_may_import` of `[tool.replay-machine]` names `store`, which is no crate or tool of the workspace."
            ]
        );
    }
}
