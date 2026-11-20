// SPDX-License-Identifier: Apache-2.0
//! The cases that the release's own scripts hold of themselves.
//! `packaging/package.py check` plants each fault in a good wheel and holds
//! that the one list of what a wheel may hold refuses it, and holds `PyPI`'s
//! rule for a platform tag, npm's order, the npm packages' lack of install
//! scripts and the one gzip. `packaging/npm/check.js` runs the package that
//! chooses with no platform's package, with `MUNUS_BINARY`, and with its
//! platform's package, and holds that it asks no network. Each prints one
//! line a case, `pass: …` or `FAIL: …`. A failed case, a script that fails
//! with none failed, or another count of cases than the stage holds, is a
//! finding on the script.

use crate::context::Context;
use crate::finding::{Finding, Outcome};
use crate::release::{LINT, PRODUCER, script};
use crate::stages::Tool;
use crate::system::{Invocation, System};

/// The chooser's cases, from the root, which Node runs.
pub const CHOOSER_CASES: &str = "packaging/npm/check.js";

/// How many cases the producer holds.
pub const PRODUCER_COUNT: usize = 23;

/// How many cases the chooser's script holds.
pub const CHOOSER_COUNT: usize = 9;

/// What one script answered: its path, its count of cases, whether it
/// passed, and what it printed.
pub type Answer = (&'static str, usize, bool, String);

/// Runs both scripts' cases; returns each answer.
///
/// # Errors
///
/// Returns the outcome of `uv` or `node` that cannot start.
pub fn ask(context: &Context, system: &dyn System) -> Result<[Answer; 2], Outcome> {
    let (_, producer) = script(context, system, PRODUCER, &["check"])?;
    let node = Tool::new(
        "node",
        "Install a Node that `engines.node` of `site/package.json` admits, and put it on `PATH`.",
    );
    let chooser = node.launch(
        system,
        &Invocation::new("node", &[CHOOSER_CASES], &context.root),
    )?;
    Ok([
        (
            PRODUCER,
            PRODUCER_COUNT,
            producer.succeeded(),
            producer.stdout,
        ),
        (
            CHOOSER_CASES,
            CHOOSER_COUNT,
            chooser.succeeded(),
            chooser.stdout,
        ),
    ])
}

/// The findings of one script's answer.
#[must_use]
pub fn answers(answer: (&str, usize, bool, &str)) -> Vec<Finding> {
    let (file, count, passed, printed) = answer;
    let fix = format!(
        "Make each case of `{file}` pass, and keep the {count} that the stage holds; a new case moves the count in `tools/xtask/src/release/cases.rs`."
    );
    let cases: Vec<&str> = printed
        .lines()
        .filter(|line| line.starts_with("pass: ") || line.starts_with("FAIL: "))
        .collect();
    let mut found: Vec<Finding> = cases
        .iter()
        .filter_map(|line| line.strip_prefix("FAIL: "))
        .map(|case| {
            Finding::new(
                LINT,
                file,
                1,
                &format!("A case of `{file}` fails: {case}"),
                &fix,
            )
        })
        .collect();
    if found.is_empty() && !passed {
        found.push(Finding::new(
            LINT,
            file,
            1,
            &format!("`{file}` fails, and no case says why"),
            &fix,
        ));
    }
    if cases.len() != count {
        found.push(Finding::new(
            LINT,
            file,
            1,
            &format!(
                "`{file}` holds {} cases, and the stage holds {count}",
                cases.len()
            ),
            &fix,
        ));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::answers;

    #[test]
    fn a_failed_case_a_silent_failure_and_a_lost_case_are_each_found() {
        let two = "pass: one\npass: two\n";

        assert_eq!(answers(("x.py", 2, true, two)), Vec::new());
        let failed = answers(("x.py", 2, false, "pass: one\nFAIL: two\n"));
        assert_eq!(failed.len(), 1);
        assert!(failed[0].message.contains("A case of `x.py` fails: two"));
        let silent = answers(("x.py", 2, false, two));
        assert!(silent[0].message.contains("no case says why"));
        let lost = answers(("x.py", 3, true, two));
        assert!(
            lost[0]
                .message
                .contains("holds 2 cases, and the stage holds 3")
        );
    }
}
