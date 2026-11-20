// SPDX-License-Identifier: Apache-2.0
//! The rule of a step that runs a command whose failure must fail it: the
//! secret scan's self-check, `.github/secrets-canary.sh`, and the audit of
//! the site's lockfile, `pnpm … audit`. Every script runs under `bash -e`,
//! so such a command's failure stops its step unless the script lets it
//! through. Each way it can is a finding, at the step's line:
//!
//! - `||` after the command, with a branch that does not fail (`|| true`,
//!   `|| :`, `|| echo …`);
//! - the command in a subshell, `( … )`, with a command after it inside;
//! - `set +e` (or `set +o errexit`) before it, with no `set -e` between;
//! - the command as the condition of an `if` whose branch for its failure
//!   does not fail, or that has none.
//!
//! A branch fails when it runs `exit` or `return` with a code other than 0,
//! or `false`. The script is read as code ([`shell`](super::shell)), a line
//! at a time: a form written across lines other than an `if` is not read.

use serde_json::Value;

use super::scanned::CANARY;
use super::{Found, shell};

/// The command that audits the site's lockfile, by its two words.
const AUDIT: [&str; 2] = ["pnpm", "audit"];

/// The words that close a branch of an `if` and start the next.
const ELSE: [&str; 2] = ["else", "elif"];

/// The rule over each step of a job.
pub(super) fn swallowed(found: &mut Found<'_>, id: &str, steps: &[Value]) {
    for (at, step) in steps.iter().enumerate() {
        let Some(script) = step.get("run").and_then(Value::as_str) else {
            continue;
        };
        let lines = shell::code(script);
        for (index, line) in lines.iter().enumerate() {
            let Some((name, after)) = guarded(line) else {
                continue;
            };
            let tail = line.get(after..).unwrap_or_default();
            let head = line.get(..after).unwrap_or_default();
            let form = if branch_lets_through(tail) {
                Some("`||` runs a branch that does not fail")
            } else if in_subshell_with_more(head, tail) {
                Some("it runs in a subshell with a command after it")
            } else if errexit_off(lines.get(..index).unwrap_or_default()) {
                Some("`set +e` comes before it")
            } else if condition_lets_through(lines.get(index..).unwrap_or_default()) {
                Some("it is the condition of an `if` whose branch for its failure does not fail")
            } else {
                None
            };
            if let Some(form) = form {
                found.at_step(
                    id,
                    at,
                    line.trim(),
                    &format!("A step of `{id}` runs `{name}` so that its failure does not fail the step: {form}"),
                    "Run it as a command of its own, or as the condition of an `if` whose branch for its failure runs `exit 1`, so that its failure fails the step.",
                );
            }
        }
    }
}

/// The command a line runs whose failure must fail its step, by its name,
/// and where on the line the command ends.
fn guarded(line: &str) -> Option<(&'static str, usize)> {
    if let Some(at) = line.find(CANARY) {
        return Some((CANARY, at + CANARY.len()));
    }
    let pnpm = word_at(line, AUDIT[0], 0)?;
    let audit = word_at(line, AUDIT[1], pnpm)?;
    Some(("pnpm audit", audit + AUDIT[1].len()))
}

/// Where the word `word` starts on `line`, at or after `from`.
fn word_at(line: &str, word: &str, from: usize) -> Option<usize> {
    let mut offset = 0;
    line.split(|c: char| c.is_whitespace() || "();|&".contains(c))
        .find_map(|part| {
            let start = offset;
            offset += part.len() + 1;
            (start >= from && part == word).then_some(start)
        })
}

/// Whether what follows the command holds `||` with a branch that does not
/// fail.
fn branch_lets_through(tail: &str) -> bool {
    tail.split_once("||")
        .is_some_and(|(_, branch)| !fails(branch.split(['(', ')']).next().unwrap_or(branch)))
}

/// Whether the command runs inside a subshell that runs another command
/// after it.
fn in_subshell_with_more(head: &str, tail: &str) -> bool {
    let open = head.matches('(').count() > head.matches(')').count();
    let group = tail.split(')').next().unwrap_or_default();
    open && (group.contains(';') || group.contains("&&") || group.contains('&'))
}

/// Whether `set +e` stands before, with no `set -e` after it.
fn errexit_off(before: &[&str]) -> bool {
    before
        .iter()
        .rev()
        .find_map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            let set = words.iter().position(|word| *word == "set")?;
            let given = words.get(set + 1..).unwrap_or_default();
            if given
                .iter()
                .any(|word| word.starts_with('+') && word.contains('e'))
                || given.windows(2).any(|pair| pair == ["+o", "errexit"])
            {
                Some(true)
            } else if given
                .iter()
                .any(|word| word.starts_with('-') && word.contains('e'))
                || given.windows(2).any(|pair| pair == ["-o", "errexit"])
            {
                Some(false)
            } else {
                None
            }
        })
        .unwrap_or(false)
}

/// Whether the first line opens an `if` whose condition is the command and
/// whose branch for the command's failure does not fail: the `then` branch
/// of `if !`, else the `else` branch, which may be missing.
fn condition_lets_through(from: &[&str]) -> bool {
    let words: Vec<&str> = from
        .iter()
        .flat_map(|line| {
            line.split_whitespace()
                .flat_map(|word| word.split_inclusive(';'))
                .flat_map(|word| match word.strip_suffix(';') {
                    Some(bare) => vec![bare, ";"],
                    None => vec![word],
                })
                .chain([";"])
        })
        .filter(|word| !word.is_empty())
        .collect();
    if words.first() != Some(&"if") {
        return false;
    }
    let negated = words.get(1) == Some(&"!");
    let mut depth = 0_usize;
    let mut then_branch = Vec::new();
    let mut else_branch = Vec::new();
    let mut in_then = false;
    let mut in_else = false;
    for word in words.iter().skip(1) {
        match *word {
            "if" => depth += 1,
            "fi" if depth == 0 => break,
            "fi" => depth -= 1,
            "then" if depth == 0 && !in_then && !in_else => {
                in_then = true;
                continue;
            }
            other if depth == 0 && ELSE.contains(&other) => {
                in_then = false;
                in_else = true;
                continue;
            }
            _ => {}
        }
        if in_then {
            then_branch.push(*word);
        } else if in_else {
            else_branch.push(*word);
        }
    }
    let failing = if negated { then_branch } else { else_branch };
    !fails(&failing.join(" "))
}

/// Whether a branch fails: one of its commands is `exit` or `return` with a
/// code other than 0, or `false`. A command is what stands between `;`,
/// `&&`, `||`, `{` and `}`; a word after the first of a command, as in
/// `echo exit 1`, is an argument.
fn fails(branch: &str) -> bool {
    branch
        .split([';', '{', '}', '&', '|', '\n'])
        .map(|command| command.split_whitespace().collect::<Vec<_>>())
        .any(|words| match words.as_slice() {
            ["false", ..] => true,
            ["exit" | "return", code, ..] => *code != "0",
            _ => false,
        })
}

#[cfg(test)]
mod tests {
    use super::fails;

    #[test]
    fn a_branch_fails_by_a_code_other_than_0_or_by_false() {
        assert!(fails(" { echo no; exit 1; }"));
        assert!(fails("false"));
        assert!(fails("return 3"));
        assert!(!fails(" true"));
        assert!(!fails(" :"));
        assert!(!fails(" echo exit 1"));
        assert!(!fails(" exit 0"));
        assert!(!fails(" exit"));
    }
}
