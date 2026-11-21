// SPDX-License-Identifier: Apache-2.0
//! A publishing run that can be started again. `packaging/published.py`
//! decides, for each artefact, from what its registry answers: `publish`
//! when the registry holds no such version, `skip` when it holds the same
//! digest, `stop` when it holds other bytes. The stage hands it a fake
//! registry's answer for each of the three cases on each of the four
//! registries (crates.io, `PyPI`, npm and the release on GitHub) and holds
//! each outcome; each finding falls on the script.

use crate::context::Context;
use crate::finding::{Finding, Outcome};
use crate::release::{LINT, script, unwritten};
use crate::system::System;

/// The script that asks each registry, from the root.
pub const PUBLISHED: &str = "packaging/published.py";

/// The fake registries' answers: for each registry, nothing held, the same
/// digest held, another held; each with the outcome it must give.
pub const CASES: [(&str, &str, &str); 12] = [
    (
        r#"{"registry":"crates","version":"1.0.0","name":"munus-wire","digest":"aa","answer":""}"#,
        "publish",
        "crates.io holds nothing",
    ),
    (
        r#"{"registry":"crates","version":"1.0.0","name":"munus-wire","digest":"aa","answer":"{\"vers\":\"0.9.0\",\"cksum\":\"cc\"}\n{\"vers\":\"1.0.0\",\"cksum\":\"aa\"}\n"}"#,
        "skip",
        "crates.io holds the same digest",
    ),
    (
        r#"{"registry":"crates","version":"1.0.0","name":"munus-wire","digest":"aa","answer":"{\"vers\":\"1.0.0\",\"cksum\":\"bb\"}\n"}"#,
        "stop",
        "crates.io holds other bytes",
    ),
    (
        r#"{"registry":"pypi","name":"w.whl","digest":"aa","answer":""}"#,
        "publish",
        "PyPI holds nothing",
    ),
    (
        r#"{"registry":"pypi","name":"w.whl","digest":"aa","answer":"{\"urls\":[{\"filename\":\"w.whl\",\"digests\":{\"sha256\":\"aa\"}}]}"}"#,
        "skip",
        "PyPI holds the same digest",
    ),
    (
        r#"{"registry":"pypi","name":"w.whl","digest":"aa","answer":"{\"urls\":[{\"filename\":\"w.whl\",\"digests\":{\"sha256\":\"bb\"}}]}"}"#,
        "stop",
        "PyPI holds other bytes",
    ),
    (
        r#"{"registry":"npm","name":"@munus/munus@1.0.0","digest":"sha512-aa","answer":""}"#,
        "publish",
        "npm holds nothing",
    ),
    (
        r#"{"registry":"npm","name":"@munus/munus@1.0.0","digest":"sha512-aa","answer":"sha512-aa\n"}"#,
        "skip",
        "npm holds the same digest",
    ),
    (
        r#"{"registry":"npm","name":"@munus/munus@1.0.0","digest":"sha512-aa","answer":"sha512-bb\n"}"#,
        "stop",
        "npm holds other bytes",
    ),
    (
        r#"{"registry":"github","name":"SHA256SUMS","digest":"aa","answer":""}"#,
        "publish",
        "GitHub holds no release",
    ),
    (
        r#"{"registry":"github","name":"SHA256SUMS","digest":"aa","answer":"{\"assets\":[{\"name\":\"SHA256SUMS\",\"digest\":\"sha256:aa\"}]}"}"#,
        "skip",
        "GitHub holds the same digest",
    ),
    (
        r#"{"registry":"github","name":"SHA256SUMS","digest":"aa","answer":"{\"assets\":[{\"name\":\"SHA256SUMS\",\"digest\":\"sha256:bb\"}]}"}"#,
        "stop",
        "GitHub holds other bytes",
    ),
];

/// Hands the script the fake registries' answers; returns what it printed.
///
/// # Errors
///
/// Returns the outcome of a file that cannot be written, or of `uv` that
/// cannot start.
pub fn ask(context: &Context, system: &dyn System) -> Result<(bool, String), Outcome> {
    let cases: Vec<&str> = CASES.iter().map(|(case, _, _)| *case).collect();
    let path = context.scratch(LINT.id()).join("published-cases.json");
    system
        .write(&path, &format!("[{}]", cases.join(",")))
        .map_err(|why| unwritten(&why))?;
    let shown = path.display().to_string();
    let (_, output) = script(context, system, PUBLISHED, &["check", &shown])?;
    Ok((output.succeeded(), output.stdout))
}

/// The finding of each case whose outcome is not the one it must give.
#[must_use]
pub fn answers(answer: (bool, &str)) -> Vec<Finding> {
    let (passed, printed) = answer;
    let said: Vec<&str> = printed.lines().map(str::trim).collect();
    let mut found = Vec::new();
    if !passed || said.len() != CASES.len() {
        found.push(at_script(&format!(
            "`published.py check` gave {} outcomes of {} and passed: {passed}",
            said.len(),
            CASES.len()
        )));
    }
    for ((_, wanted, when), got) in CASES.iter().zip(&said) {
        if got != wanted {
            found.push(at_script(&format!(
                "When {when}, the script says `{got}`, and it must say `{wanted}`"
            )));
        }
    }
    found
}

fn at_script(message: &str) -> Finding {
    Finding::new(
        LINT,
        PUBLISHED,
        1,
        message,
        "Make `published.py` publish what a registry does not hold, leave out what it holds with the same digest, and stop at what it holds with other bytes.",
    )
}

#[cfg(test)]
mod tests {
    use super::{CASES, answers};

    /// The judge of the outcomes that `published.py check` printed passes each
    /// case's outcome as it must be, and finds another outcome and a failed
    /// run.
    ///
    /// Scenario: the cases of what a registry answers, and what
    /// `published.py check` printed for them: each case's outcome as it must
    /// be, the script passing; then the first `stop`, for crates.io holding
    /// other bytes, printed as `skip`; then a run that failed and printed
    /// nothing.
    ///
    /// Expected behavior:
    /// - every outcome as it must be gives no finding;
    /// - the `skip` gives one finding, whose message holds
    ///   ``When crates.io holds other bytes, the script says `skip` ``;
    /// - the failed run gives one finding.
    #[test]
    fn each_registry_s_three_answers_give_their_outcomes() {
        let right = CASES
            .iter()
            .map(|(_, wanted, _)| *wanted)
            .collect::<Vec<_>>()
            .join("\n");

        assert_eq!(answers((true, &right)), Vec::new());
        let wrong = right.replacen("stop", "skip", 1);
        let found = answers((true, &wrong));
        assert_eq!(found.len(), 1);
        assert!(
            found[0]
                .message
                .contains("When crates.io holds other bytes, the script says `skip`")
        );
        assert_eq!(answers((false, "")).len(), 1);
    }
}
