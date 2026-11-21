// SPDX-License-Identifier: Apache-2.0
//! The one form of a test's doc, which `TEST-005` holds, read from the
//! doc's blocks as [`commonmark`] gives them: what a doc lacks of the form's
//! three parts, and whether its labels are in order. Only the blocks at the
//! top of the doc are judged, in their order:
//!
//! - **the first line**: the first block is a paragraph that opens with
//!   neither label;
//! - **`Scenario:`** opens a paragraph;
//! - **`Expected behavior:`** is a paragraph by itself, and the block right
//!   after it is a list with an item that opens with `- `;
//! - `Scenario:` stands before `Expected behavior:`, the first paragraph
//!   that opens with it deciding where a doc holds two.
//!
//! So a label or an item counts for nothing inside a code block, fenced or
//! indented, a block quote, a list's item, a heading or an HTML block; nor
//! does a label in another case, with a space before its colon, or with text
//! after `Expected behavior:` in its paragraph. A doc's empty lines make no
//! block, so an empty line above the first paragraph is no part missing.
//!
//! [`commonmark`]: crate::rules::commonmark

use crate::rules::commonmark::{self, Block};

/// The label that opens the scenario's paragraph.
pub const SCENARIO: &str = "Scenario:";

/// The label that stands above the list of what the test expects.
pub const EXPECTED: &str = "Expected behavior:";

/// What opens each item of that list.
pub const ITEM: &str = "- ";

/// Names a part of the form that a doc lacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// A first paragraph that opens with neither label.
    FirstLine,
    /// A paragraph that opens with `Scenario:`.
    Scenario,
    /// A paragraph that is `Expected behavior:` alone.
    Expected,
    /// An item of the list right after `Expected behavior:`.
    Item,
}

impl Part {
    /// Returns what the doc holds no part of, as the finding words it.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::FirstLine => "no first line that says what the test holds",
            Self::Scenario => "no paragraph that opens with `Scenario:`",
            Self::Expected => "no `Expected behavior:` list",
            Self::Item => "no item under `Expected behavior:`",
        }
    }
}

/// Holds what a doc lacks of the form.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Judged {
    /// Each part missing, in the form's order.
    pub missing: Vec<Part>,
    /// Whether `Expected behavior:` comes before `Scenario:`.
    pub out_of_order: bool,
}

/// Returns what the doc of `lines`, each without its marker, lacks of the
/// form; a doc of no block lacks every part.
#[must_use]
pub fn judge(lines: &[String]) -> Judged {
    let blocks = commonmark::blocks(&text(lines));
    let opens = |block: &Block, label: &str| matches!(block, Block::Paragraph(text) if text.starts_with(label));
    let scenario = blocks.iter().position(|block| opens(block, SCENARIO));
    let expected = blocks
        .iter()
        .position(|block| matches!(block, Block::Paragraph(text) if text == EXPECTED));
    let mut missing = Vec::new();
    let first = blocks.first().is_some_and(|first| {
        matches!(first, Block::Paragraph(_)) && !opens(first, SCENARIO) && !opens(first, EXPECTED)
    });
    if !first {
        missing.push(Part::FirstLine);
    }
    if scenario.is_none() {
        missing.push(Part::Scenario);
    }
    match expected {
        None => missing.push(Part::Expected),
        Some(at) => {
            let listed = matches!(
                blocks.get(at + 1),
                Some(Block::List(items)) if items.iter().any(|item| item.starts_with(ITEM))
            );
            if !listed {
                missing.push(Part::Item);
            }
        }
    }
    Judged {
        missing,
        out_of_order: matches!((scenario, expected), (Some(scenario), Some(expected)) if expected < scenario),
    }
}

/// Returns the text of the doc of `lines`, each without its marker, as
/// rustdoc reads it: each line without the margin that every line holding
/// more than spaces opens with, the lines joined by `\n`.
#[must_use]
pub fn text(lines: &[String]) -> String {
    let margin = |line: &str| line.len() - line.trim_start_matches([' ', '\t']).len();
    let common = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| margin(line))
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|line| line.get(common..).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::{Judged, Part, judge};

    /// Returns what the doc `text`, its lines split at `\n`, lacks of the form.
    fn lacks(text: &str) -> Judged {
        judge(&text.split('\n').map(str::to_owned).collect::<Vec<_>>())
    }

    /// A label or an item inside any block but a paragraph or the list after the label counts for nothing.
    ///
    /// Scenario: a table of docs, each in the form line by line but for one
    /// label or item, which stands in another block: `Scenario:` in a fence,
    /// indented four spaces, in a block quote, as a list's item, in a heading
    /// of each kind and in an HTML block; `Expected behavior:` in a fence; the
    /// item in a fence and in a block quote; the first paragraph in a fence; a
    /// fence never closed after the first line; and a doc in the form with a
    /// second list in a fence after its own. What varies is the doc.
    ///
    /// Expected behavior:
    /// - each doc lacks the parts beside it, in the form's order, and states
    ///   no label out of order.
    #[test]
    fn a_label_or_an_item_inside_any_other_block_counts_for_nothing() {
        let tail = "\n\nExpected behavior:\n- y.";
        let cases = [
            (
                format!("A.\n\n```\n\nScenario: x.\n```{tail}"),
                vec![Part::Scenario],
            ),
            (
                format!("A.\n\n    Scenario: x.{tail}"),
                vec![Part::Scenario],
            ),
            (format!("A.\n\n> Scenario: x.{tail}"), vec![Part::Scenario]),
            (format!("A.\n\n- Scenario: x.{tail}"), vec![Part::Scenario]),
            (format!("A.\n\n# Scenario: x.{tail}"), vec![Part::Scenario]),
            (
                format!("A.\n\nScenario: x.\n---{tail}"),
                vec![Part::Scenario],
            ),
            (
                format!("A.\n\n<pre>\n\nScenario: x.\n</pre>{tail}"),
                vec![Part::Scenario],
            ),
            (
                "A.\n\nScenario: x.\n\n~~~\nExpected behavior:\n~~~\n- y.".to_owned(),
                vec![Part::Expected],
            ),
            (
                "A.\n\nScenario: x.\n\nExpected behavior:\n\n```\n- y.\n```".to_owned(),
                vec![Part::Item],
            ),
            (
                "A.\n\nScenario: x.\n\nExpected behavior:\n\n> - y.".to_owned(),
                vec![Part::Item],
            ),
            (
                format!("```\nA.\n```\n\nScenario: x.{tail}"),
                vec![Part::FirstLine],
            ),
            (
                format!("A.\n\n```\nScenario: x.{tail}"),
                vec![Part::Scenario, Part::Expected],
            ),
            (
                format!("A.\n\nScenario: x.{tail}\n\n```\n- z.\n```"),
                vec![],
            ),
        ];
        for (text, missing) in cases {
            let expected = Judged {
                missing,
                out_of_order: false,
            };
            assert_eq!(lacks(&text), expected, "{text:?}");
        }
    }

    /// A paragraph holds a label only as the form says, and empty lines and the margin make no block.
    ///
    /// Scenario: a table of docs, each beside the parts it lacks: a doc that
    /// opens with `Scenario:`; an empty line above a doc in the form, and above
    /// a first line with no label after it; `Expected behavior:` with text on
    /// its paragraph's next line, with text after it on its own line, and on
    /// the line under the scenario with no empty line between; a paragraph
    /// between the label and its list; an item marked with `*`; `Scenario:`
    /// on an indented inner line of a paragraph; each label in another case
    /// or with a space before its colon; an empty line between the label and
    /// its list; every line of a doc in the form four spaces in; a doc whose
    /// first block is a list; and a doc in the form with a second paragraph
    /// that opens with `Scenario:` after its list. What varies is the doc.
    ///
    /// Expected behavior:
    /// - each doc lacks the parts beside it, in the form's order, and states
    ///   no label out of order.
    #[test]
    fn a_paragraph_holds_a_label_only_as_the_form_says() {
        let form = "A.\n\nScenario: x.\n\nExpected behavior:\n- y.";
        let cases = [
            (
                "Scenario: x.\n\nExpected behavior:\n- y.".to_owned(),
                vec![Part::FirstLine],
            ),
            (format!("\n{form}"), vec![]),
            ("\nA.".to_owned(), vec![Part::Scenario, Part::Expected]),
            (
                "A.\n\nScenario: x.\n\nExpected behavior:\nnone.\n- y.".to_owned(),
                vec![Part::Expected],
            ),
            (
                "A.\n\nScenario: x.\n\nExpected behavior: y.\n- y.".to_owned(),
                vec![Part::Expected],
            ),
            (
                "A.\n\nScenario: x.\nExpected behavior:\n- y.".to_owned(),
                vec![Part::Expected],
            ),
            (
                "A.\n\nScenario: x.\n\nExpected behavior:\n\nnone.\n\n- y.".to_owned(),
                vec![Part::Item],
            ),
            (
                "A.\n\nScenario: x.\n\nExpected behavior:\n* y.".to_owned(),
                vec![Part::Item],
            ),
            (
                "A.\n\nB.\n  Scenario: x.\n\nExpected behavior:\n- y.".to_owned(),
                vec![Part::Scenario],
            ),
            (
                "A.\n\nscenario: x.\n\nExpected Behavior:\n- y.".to_owned(),
                vec![Part::Scenario, Part::Expected],
            ),
            (
                "A.\n\nScenario : x.\n\nExpected behavior :\n- y.".to_owned(),
                vec![Part::Scenario, Part::Expected],
            ),
            (
                "A.\n\nScenario: x.\n\nExpected behavior:\n\n- y.".to_owned(),
                vec![],
            ),
            (
                form.replace('\n', "\n    ").replacen("A.", "    A.", 1),
                vec![],
            ),
            (format!("- A.\n\n{form}"), vec![Part::FirstLine]),
            (format!("{form}\n\nScenario: again."), vec![]),
        ];
        for (text, missing) in cases {
            let expected = Judged {
                missing,
                out_of_order: false,
            };
            assert_eq!(lacks(&text), expected, "{text:?}");
        }
    }
}
