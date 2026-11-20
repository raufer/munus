// SPDX-License-Identifier: Apache-2.0
//! The lines a leaf states for its refusals are held themselves, and the
//! reader's own refusals are run against every leaf: round 2's review found a
//! leaf that passed the census while its stated lines were not its own.

use munus_cli::{Command, Tree};
use serde_json::{Map, Value};
use wire::{Leaf, Reason, Refusal, Text};

use crate::census::{census, reader_lines};
use crate::planted::{Failed, planted, with};

/// Refuses every word as a form the leaf does not take.
fn any_word(leaf: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    if words.is_empty() {
        return Ok(Map::new());
    }
    Err(Box::new(Refusal::invalid_usage(&leaf.template)))
}

/// Returns `command` with its stated lines replaced by `stated`.
fn stating(command: &Command, stated: &[(Reason, &str)]) -> Result<Command, Failed> {
    let mut again = Command::new(command.leaf().clone(), command.resolver(), command.runner());
    for (reason, line) in stated {
        again = again.refusing(*reason, Text::new(line)?);
    }
    Ok(again)
}

/// Returns what the census finds of the leaf at `path` of `tree`, by its check `refusals`.
fn refusals(tree: &Tree, path: &str) -> Vec<String> {
    census(tree)
        .into_iter()
        .filter(|finding| finding.leaf == path && finding.check == "refusals")
        .map(|finding| finding.what)
        .collect()
}

/// Returns whether one of `findings` holds `what`.
fn holds(findings: &[String], what: &str) -> bool {
    findings.iter().any(|finding| finding.contains(what))
}

/// A leaf that borrows another leaf's line, states one outside `munus`, and refuses with a
/// reason it does not list, fails the check `refusals`.
///
/// Scenario: the program's tree with one more leaf, `other`, which does not list
/// `invalid_usage` and refuses every word with it, and which states for `unknown_name` the
/// line `munus describe refsued`, another leaf's, and for `unknown_option` the line
/// `other --undeclared`, without the program's name.
///
/// Expected behavior:
/// - a finding holds the words
///   `` `munus describe refsued` stated for `unknown_name` does not call the leaf's own path ``;
/// - a finding holds the words
///   `` `other --undeclared` stated for `unknown_option` cannot be read ``;
/// - a finding holds the words ``reaches `describe`, not its own leaf``;
/// - a finding holds the words `refuses with Known(InvalidUsage), which its leaf does not list`.
#[test]
fn a_leaf_that_borrows_a_line_states_one_outside_munus_and_refuses_what_it_does_not_list_fails()
-> Result<(), Failed> {
    let base = planted("other", crate::planted::fine)?;
    let mut leaf = base.leaf().clone();
    leaf.errors
        .retain(|error| error.reason() != &wire::Open::Known(Reason::InvalidUsage));
    let other = Command::new(leaf, any_word, base.runner());
    let other = stating(
        &other,
        &[
            (Reason::UnknownName, "munus describe refsued"),
            (Reason::UnknownOption, "other --undeclared"),
        ],
    )?;
    let findings = refusals(&with(other)?, "other");
    assert!(
        holds(
            &findings,
            "`munus describe refsued` stated for `unknown_name` does not call the leaf's own path"
        ),
        "{findings:#?}"
    );
    assert!(
        holds(
            &findings,
            "`other --undeclared` stated for `unknown_option` cannot be read"
        ),
        "{findings:#?}"
    );
    assert!(
        holds(&findings, "reaches `describe`, not its own leaf"),
        "{findings:#?}"
    );
    assert!(
        holds(
            &findings,
            "refuses with Known(InvalidUsage), which its leaf does not list"
        ),
        "{findings:#?}"
    );
    Ok(())
}

/// A stated line with a quote left open fails the check `refusals`.
///
/// Scenario: the program's tree with one more leaf, `open`, made right but for its line for
/// `unknown_name`, `munus open 'qqq`, which leaves a quote open.
///
/// Expected behavior:
/// - the findings of `refusals` on `open` are asserted whole, one finding:
///   `` the line `munus open 'qqq` stated for `unknown_name` cannot be read as one command
///   of `munus` ``.
#[test]
fn a_stated_line_with_a_quote_left_open_fails() -> Result<(), Failed> {
    let base = planted("open", crate::planted::fine)?;
    let open = stating(
        &base,
        &[
            (Reason::UnknownName, "munus open 'qqq"),
            (Reason::UnknownOption, "munus open --undeclared"),
            (Reason::InvalidUsage, "munus open word"),
        ],
    )?;
    let findings = refusals(&with(open)?, "open");
    assert_eq!(
        findings,
        [
            "the line `munus open 'qqq` stated for `unknown_name` cannot be read as one command of `munus`"
        ]
    );
    Ok(())
}

/// A leaf that neither lists a refusal of the reader's nor states its line fails the check
/// `refusals`.
///
/// Scenario: the program's tree with one more leaf, `quiet`, made right but that it does not
/// list `invalid_usage` and states no line for it, which the reader still gives for a flag
/// given a value.
///
/// Expected behavior:
/// - a finding holds the words
///   `` `munus quiet --help=1` refuses with Known(InvalidUsage), which its leaf does not list ``.
#[test]
fn a_leaf_that_lists_neither_the_reader_s_refusal_nor_states_its_line_fails() -> Result<(), Failed>
{
    let base = planted("quiet", crate::planted::fine)?;
    let mut leaf = base.leaf().clone();
    leaf.errors
        .retain(|error| error.reason() != &wire::Open::Known(Reason::InvalidUsage));
    let quiet = stating(
        &Command::new(leaf, base.resolver(), base.runner()),
        &[
            (Reason::UnknownName, "munus quiet qqq"),
            (Reason::UnknownOption, "munus quiet --undeclared"),
        ],
    )?;
    let findings = refusals(&with(quiet)?, "quiet");
    assert!(
        holds(
            &findings,
            "`munus quiet --help=1` refuses with Known(InvalidUsage), which its leaf does not list"
        ),
        "{findings:#?}"
    );
    Ok(())
}

/// The lines that the reader refuses are made from the leaf's declaration.
///
/// Scenario: the leaf `describe` of the program's tree, whose template declares no option
/// that takes a value and whose `parameters` require nothing; each line that the census makes
/// for it, cut to 30 characters.
///
/// Expected behavior:
/// - there are four lines;
/// - the first is `describe --undeclared`;
/// - the second is `describe --help=1`.
#[test]
fn the_reader_s_lines_are_made_from_the_declaration() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;
    let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    let lines: Vec<String> = reader_lines(describe)
        .iter()
        .map(|words| words.join(" ").chars().take(30).collect())
        .collect();
    assert_eq!(lines.len(), 4);
    assert_eq!(
        lines.first().map(String::as_str),
        Some("describe --undeclared")
    );
    assert_eq!(lines.get(1).map(String::as_str), Some("describe --help=1"));
    Ok(())
}
