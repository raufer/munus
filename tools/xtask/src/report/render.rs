// SPDX-License-Identifier: Apache-2.0
//! Renders an outcome: the findings on standard output in the format asked
//! for, each failed tool as one line on standard error, and the notes there.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::time::Duration;

use serde_json::{Value, json};

use crate::context::Change;
use crate::finding::{Finding, Outcome};
use crate::stage::Note;

/// Names the forms a finding is rendered in; each holds the same fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// `[LINT-ID] path:line: what — fix: how`, for people and agents.
    Text,
    /// One JSON object a line, for tools.
    Json,
    /// One workflow command a line, which GitHub Actions shows as an annotation.
    Github,
}

/// Returns one finding in `format`, as one line with no line break.
#[must_use]
pub fn finding(finding: &Finding, format: Format) -> String {
    shaped(finding, format, Weight::Finding)
}

/// Names what a rendered finding weighs: a finding, which moves the exit
/// code, or a note at its place, which does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Weight {
    /// A finding.
    Finding,
    /// A note at its place.
    Note,
}

/// Returns a finding that moves no exit code, a note at its place, in
/// `format`: `note: ` before the finding in text, the finding's object with
/// `"note": true` in JSON, and in GitHub's form a warning, which GitHub shows
/// on the line it names. The semantic tier gives one for each break of a
/// rule that does not gate.
#[must_use]
pub fn advice(advice: &Finding, format: Format) -> String {
    shaped(advice, format, Weight::Note)
}

/// Returns `found` in `format`, with the weight it has.
fn shaped(found: &Finding, format: Format, weight: Weight) -> String {
    let note = weight == Weight::Note;
    match format {
        Format::Text if note => format!("note: {found}"),
        Format::Text => found.to_string(),
        // The fields are sorted by name before they are written, so that a
        // tool that reads the line as text meets one form, whatever order
        // the code names them in; the map keeps the order it is given.
        Format::Json => {
            let mut fields = BTreeMap::from([
                ("fix", json!(found.fix)),
                ("line", json!(found.line)),
                ("lint", json!(found.lint.as_str())),
                ("message", json!(found.message)),
                ("path", json!(found.path)),
            ]);
            if note {
                fields.insert("note", json!(true));
            }
            Value::Object(
                fields
                    .into_iter()
                    .map(|(name, value)| (name.to_owned(), value))
                    .collect(),
            )
            .to_string()
        }
        Format::Github => format!(
            "::{} file={},line={},title={}::{}",
            if note { "warning" } else { "error" },
            property(&found.path),
            found.line,
            property(found.lint.as_str()),
            data(&format!("{} — fix: {}", found.message, found.fix)),
        ),
    }
}

/// Writes the findings to `out` and the failed tools to `err`.
///
/// # Errors
///
/// Returns the error of a stream that cannot be written.
pub fn outcome(
    outcome: &Outcome,
    format: Format,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<()> {
    for found in &outcome.findings {
        writeln!(out, "{}", finding(found, format))?;
    }
    for failure in &outcome.failures {
        writeln!(err, "{failure}")?;
    }
    Ok(())
}

/// Writes to `err` one note on the changed set, one for each stage, whether
/// it ran or not, and one for the whole run.
///
/// # Errors
///
/// Returns the error of a stream that cannot be written.
pub fn notes(
    notes: &[Note],
    change: &Change,
    took: Duration,
    err: &mut dyn Write,
) -> io::Result<()> {
    match change {
        Change::Unknown(why) => writeln!(err, "note: {why} Every stage runs.")?,
        Change::Known { base, from, paths } => writeln!(
            err,
            "note: the change against `{base}`, from `{from}`, holds {} path(s).",
            paths.len()
        )?,
    }
    let mut ran = 0;
    for note in notes {
        match note {
            Note::Ran {
                stage,
                took,
                findings,
                failures,
                detail,
            } => {
                ran += 1;
                let detail = detail
                    .as_ref()
                    .map_or_else(String::new, |text| format!(" {text}"));
                writeln!(
                    err,
                    "note: `{stage}` ran in {:.2} s, with {findings} finding(s) and {failures} failed tool(s).{detail}",
                    took.as_secs_f64()
                )?;
            }
            Note::Skipped { stage, why } => writeln!(err, "note: `{stage}` did not run. {why}")?,
        }
    }
    writeln!(
        err,
        "note: `verify` ran {ran} of {} stage(s) in {:.2} s.",
        notes.len(),
        took.as_secs_f64()
    )
}

/// Escapes a workflow command's message.
fn data(text: &str) -> String {
    text.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Escapes a workflow command's property.
fn property(text: &str) -> String {
    data(text).replace(':', "%3A").replace(',', "%2C")
}

#[cfg(test)]
mod tests {
    use super::{Format, finding};
    use crate::finding::Finding;

    fn sample() -> Finding {
        Finding::new(
            crate::finding::Code::foreign("clippy::x"),
            "a,b.rs",
            4,
            "50% of it",
            "do `y`",
        )
    }

    /// A finding rendered as text is the one format,
    /// `[LINT-ID] path:line: what — fix: how`.
    ///
    /// Scenario: a finding of `clippy::x` at line 4 of `a,b.rs`, a path with a
    /// comma, whose message holds a `%` and whose fix is given in lower case.
    ///
    /// Expected behavior:
    /// - it renders as ``[clippy::x] a,b.rs:4: 50% of it. — fix: Do `y`.``.
    #[test]
    fn text_is_the_one_format() {
        assert_eq!(
            finding(&sample(), Format::Text),
            "[clippy::x] a,b.rs:4: 50% of it. — fix: Do `y`."
        );
    }

    /// A finding rendered as JSON holds the same fields.
    ///
    /// Scenario: the same finding of `clippy::x` at line 4 of `a,b.rs`.
    ///
    /// Expected behavior:
    /// - it renders as one JSON object with its fix, line, lint, message and
    ///   path, in that order, the message and the fix each made a sentence.
    #[test]
    fn json_holds_the_same_fields() {
        assert_eq!(
            finding(&sample(), Format::Json),
            r#"{"fix":"Do `y`.","line":4,"lint":"clippy::x","message":"50% of it.","path":"a,b.rs"}"#
        );
    }

    /// A finding rendered for GitHub escapes what GitHub's commands reserve.
    ///
    /// Scenario: the same finding of `clippy::x` at line 4 of `a,b.rs`.
    ///
    /// Expected behavior:
    /// - it renders as one `::error` command, with the comma of the path, the
    ///   colons of the lint and the `%` of the message escaped, and the fix
    ///   after the message.
    #[test]
    fn github_escapes_what_its_commands_reserve() {
        assert_eq!(
            finding(&sample(), Format::Github),
            "::error file=a%2Cb.rs,line=4,title=clippy%3A%3Ax::50%25 of it. — fix: Do `y`."
        );
    }

    /// A note at a place is the finding marked as a note in each format, and
    /// a warning for GitHub.
    ///
    /// Scenario: the same finding of `clippy::x` at line 4 of `a,b.rs`,
    /// rendered as a note at its place, which moves no exit code.
    ///
    /// Expected behavior:
    /// - as text it is the finding's line after `note: `;
    /// - as JSON it is the finding's object with `"note": true` among its
    ///   fields, in their order;
    /// - for GitHub it is one `::warning` command, escaped as an `::error` is.
    #[test]
    fn a_note_at_a_place_is_the_finding_marked_as_a_note_and_a_warning_for_github() {
        assert_eq!(
            super::advice(&sample(), Format::Text),
            "note: [clippy::x] a,b.rs:4: 50% of it. — fix: Do `y`."
        );
        assert_eq!(
            super::advice(&sample(), Format::Json),
            r#"{"fix":"Do `y`.","line":4,"lint":"clippy::x","message":"50% of it.","note":true,"path":"a,b.rs"}"#
        );
        assert_eq!(
            super::advice(&sample(), Format::Github),
            "::warning file=a%2Cb.rs,line=4,title=clippy%3A%3Ax::50%25 of it. — fix: Do `y`."
        );
    }
}
