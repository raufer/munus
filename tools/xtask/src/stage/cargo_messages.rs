// SPDX-License-Identifier: Apache-2.0
//! Reads what the compilers report into findings: their JSON messages on
//! standard output. Cargo's own lints, on standard error, are
//! [`super::cargo_lints`]'s.
//!
//! A finding keeps the tool's own code as its id: `clippy::map_identity`,
//! `E0425`, `rustdoc::broken_intra_doc_links`.

use std::path::Path;

use serde_json::Value;

use crate::finding::{Code, Finding, relative};

/// Names which levels of a compiler's message become findings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Levels {
    /// Errors alone: a stage whose warnings another stage already reports.
    Errors,
    /// Errors and warnings.
    ErrorsAndWarnings,
}

impl Levels {
    fn admit(self, level: &str) -> bool {
        match self {
            Self::Errors => level == "error",
            Self::ErrorsAndWarnings => level == "error" || level == "warning",
        }
    }
}

/// The help lines that name no fix: the address every denied lint carries,
/// the `allow` that the workspace's lints refuse (`-D warnings`, or a group
/// such as `-D clippy::pedantic`), and rustdoc's pointer to its guide.
const GENERIC_HELP: [&str; 3] = [
    "for further information visit",
    "to override `-D ",
    "The following guide may be of use",
];

/// Returns a finding for each compiler message on `stdout` that `levels`
/// admits; `fallback` is the id of a message that has no code of its own.
#[must_use]
pub fn compiler_findings(
    stdout: &str,
    root: &Path,
    levels: Levels,
    fallback: &str,
) -> Vec<Finding> {
    stdout
        .lines()
        .filter(|line| line.starts_with('{'))
        // A line that is not JSON is a test's or a tool's own text, printed
        // between the messages, and is no message.
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|value| value.get("reason").and_then(Value::as_str) == Some("compiler-message"))
        .filter_map(|value| compiler_finding(&value, root, levels, fallback))
        .collect()
}

fn compiler_finding(value: &Value, root: &Path, levels: Levels, fallback: &str) -> Option<Finding> {
    let message = value.get("message")?;
    let level = message.get("level").and_then(Value::as_str)?;
    if !levels.admit(level) {
        return None;
    }
    let code = message
        .get("code")
        .and_then(|code| code.get("code"))
        .and_then(Value::as_str);
    let primary = message
        .get("spans")
        .and_then(Value::as_array)
        .and_then(|spans| {
            spans
                .iter()
                .find(|span| span.get("is_primary").and_then(Value::as_bool) == Some(true))
        });
    let (path, line) = match (primary, code) {
        (Some(span), _) => (
            span.get("file_name").and_then(Value::as_str)?.to_owned(),
            span.get("line_start").and_then(Value::as_u64).unwrap_or(1),
        ),
        // A message with neither a place nor a code is a summary, such as
        // "aborting due to 2 previous errors", which repeats the others.
        (None, None) => return None,
        (None, Some(_)) => (
            value
                .get("target")
                .and_then(|target| target.get("src_path"))
                .and_then(Value::as_str)?
                .to_owned(),
            1,
        ),
    };
    let text = message.get("message").and_then(Value::as_str)?;
    let id = code.unwrap_or(fallback);
    let fix = help(message).unwrap_or_else(|| explain(id));
    Some(Finding::new(
        Code::foreign(id),
        &relative(&path, root),
        // A file of more than four billion lines is past every allowance.
        u32::try_from(line).unwrap_or(u32::MAX),
        text,
        &fix,
    ))
}

/// The first help line of a message that says what to change, with the code
/// it suggests when it suggests one replacement, as in "try
/// `Self::ToolFailed`". Several replacements are insertions at several
/// places, such as `<` and `>` around an address, and none is shown alone.
fn help(message: &Value) -> Option<String> {
    let child = message
        .get("children")
        .and_then(Value::as_array)?
        .iter()
        .filter(|child| child.get("level").and_then(Value::as_str) == Some("help"))
        .find(|child| {
            child
                .get("message")
                .and_then(Value::as_str)
                .is_some_and(|text| !GENERIC_HELP.iter().any(|generic| text.starts_with(generic)))
        })?;
    let text = child.get("message").and_then(Value::as_str)?;
    let suggested: Vec<&str> =
        child
            .get("spans")
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |spans| {
                spans
                    .iter()
                    .filter_map(|span| span.get("suggested_replacement").and_then(Value::as_str))
                    .map(str::trim)
                    .filter(|replacement| !replacement.is_empty())
                    .collect()
            });
    Some(match suggested.as_slice() {
        [code] if !text.contains(code) => format!("{text} `{code}`"),
        _ => text.to_owned(),
    })
}

/// The command that explains a code, for a message that gives no help.
fn explain(id: &str) -> String {
    if let Some(name) = id.strip_prefix("clippy::") {
        format!("read `cargo clippy --explain {name}`, and change the code as it says")
    } else if id
        .strip_prefix('E')
        .is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
    {
        format!("read `rustc --explain {id}`, and change the code as it says")
    } else if id.starts_with("rustdoc::") {
        "run `cargo doc --workspace --no-deps` to read the whole message, and change the documentation as it says".to_owned()
    } else {
        "run `cargo clippy --workspace --all-targets` to read the whole message, and change the code as it says".to_owned()
    }
}

/// Splits `path:line:column`, `path:line` or `path` into a path and a line.
pub(crate) fn place(text: &str) -> (String, u32) {
    let parts: Vec<&str> = text.split(':').collect();
    let number = |part: Option<&&str>| part.and_then(|part| part.parse::<u32>().ok());
    let count = parts.len();
    let numbers = parts
        .iter()
        .rev()
        .take(2)
        .take_while(|part| part.parse::<u32>().is_ok())
        .count();
    let (path_parts, line) = match numbers {
        2 => (count - 2, number(parts.get(count - 2))),
        1 => (count - 1, number(parts.last())),
        _ => (count, None),
    };
    let path = parts
        .get(..path_parts)
        .map_or_else(|| text.to_owned(), |head| head.join(":"));
    (path, line.unwrap_or(1))
}

#[cfg(test)]
mod tests {
    use super::{Levels, compiler_findings, place};
    use std::path::Path;

    const CLIPPY: &str = r#"{"reason":"compiler-artifact","target":{}}
{"reason":"compiler-message","target":{"src_path":"/r/a/src/lib.rs"},"message":{"level":"error","code":{"code":"clippy::map_identity"},"message":"unnecessary map of the identity function","spans":[{"file_name":"a/src/lib.rs","line_start":11,"is_primary":true}],"children":[{"level":"help","message":"for further information visit https://example.org","spans":[]},{"level":"help","message":"to override `-D warnings` add `#[allow(clippy::map_identity)]`","spans":[]},{"level":"help","message":"remove the call to `map`","spans":[]}]}}
{"reason":"compiler-message","target":{"src_path":"/r/a/src/lib.rs"},"message":{"level":"error","code":null,"message":"aborting due to 1 previous error","spans":[],"children":[]}}
{"reason":"compiler-message","target":{"src_path":"/r/a/src/lib.rs"},"message":{"level":"warning","code":{"code":"E0425"},"message":"cannot find value `x`","spans":[{"file_name":"/r/a/src/main.rs","line_start":2,"is_primary":true}],"children":[]}}
not json"#;

    /// A compiler's message keeps its code, its place and its help.
    ///
    /// Scenario: what cargo printed as JSON: a line that is no message; an
    /// error of `clippy::map_identity` at line 11 of a crate's root, whose help
    /// gives a link, an `allow` and the change to make; the error that aborts
    /// the build; a warning `E0425` at line 2 of a path under the root, with no
    /// help; and a line that is not JSON. Errors and warnings are both read.
    ///
    /// Expected behavior:
    /// - the findings are, in order,
    ///   ``[clippy::map_identity] a/src/lib.rs:11: Unnecessary map of the identity function. — fix: Remove the call to `map`.``
    ///   and
    ///   ``[E0425] a/src/main.rs:2: Cannot find value `x`. — fix: Read `rustc --explain E0425`, and change the code as it says.``,
    ///   and no other.
    #[test]
    fn a_compiler_message_keeps_its_code_place_and_help() {
        let findings =
            compiler_findings(CLIPPY, Path::new("/r"), Levels::ErrorsAndWarnings, "rustc");

        assert_eq!(
            findings.iter().map(ToString::to_string).collect::<Vec<_>>(),
            [
                "[clippy::map_identity] a/src/lib.rs:11: Unnecessary map of the identity function. — fix: Remove the call to `map`.",
                "[E0425] a/src/main.rs:2: Cannot find value `x`. — fix: Read `rustc --explain E0425`, and change the code as it says.",
            ]
        );
    }

    /// Errors alone leave the warnings out.
    ///
    /// Scenario: the same messages, with errors alone read.
    ///
    /// Expected behavior:
    /// - one finding is given;
    /// - it is the finding of `clippy::map_identity`.
    #[test]
    fn errors_alone_leave_out_warnings() {
        let findings = compiler_findings(CLIPPY, Path::new("/r"), Levels::Errors, "rustc");

        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].lint.as_str(), "clippy::map_identity");
    }

    /// A message with no code takes the stage's id.
    ///
    /// Scenario: an error with no code at line 4 of a crate's root, read by the
    /// stage `rustdoc`.
    ///
    /// Expected behavior:
    /// - the finding's id is `rustdoc`;
    /// - its fix opens with ``Run `cargo clippy --workspace --all-targets` ``.
    #[test]
    fn a_message_with_no_code_takes_the_stage_s_id() {
        let line = r#"{"reason":"compiler-message","target":{},"message":{"level":"error","code":null,"message":"expected `;`","spans":[{"file_name":"a/src/lib.rs","line_start":4,"is_primary":true}],"children":[]}}"#;

        let findings = compiler_findings(line, Path::new("/r"), Levels::Errors, "rustdoc");

        assert_eq!(findings[0].lint.as_str(), "rustdoc");
        assert!(
            findings[0]
                .fix
                .starts_with("Run `cargo clippy --workspace --all-targets`")
        );
    }

    /// A line of help carries the code it suggests.
    ///
    /// Scenario: an error of `clippy::match_wildcard_for_single_variants` whose
    /// help says `try` and suggests `Self::ToolFailed` in place of the code.
    ///
    /// Expected behavior:
    /// - the fix is ``Try `Self::ToolFailed`.``.
    #[test]
    fn a_help_line_carries_the_code_it_suggests() {
        let line = r#"{"reason":"compiler-message","target":{},"message":{"level":"error","code":{"code":"clippy::match_wildcard_for_single_variants"},"message":"wildcard matches only a single variant","spans":[{"file_name":"a.rs","line_start":9,"is_primary":true}],"children":[{"level":"help","message":"try","spans":[{"file_name":"a.rs","line_start":9,"suggested_replacement":"Self::ToolFailed"}]}]}}"#;

        let findings = compiler_findings(line, Path::new("/r"), Levels::Errors, "rustc");

        assert_eq!(findings[0].fix, "Try `Self::ToolFailed`.");
    }

    /// Help that offers an `allow`, a guide, or several insertions names no
    /// code in the fix.
    ///
    /// Scenario: three errors: `clippy::doc_markdown`, whose one help offers an
    /// `allow`; `rustdoc::missing_crate_level_docs`, whose one help points at a
    /// guide; and `rustdoc::bare_urls`, whose help suggests two insertions.
    ///
    /// Expected behavior:
    /// - the fixes are, in order,
    ///   ``Read `cargo clippy --explain doc_markdown`, and change the code as it says.``,
    ///   ``Run `cargo doc --workspace --no-deps` to read the whole message, and change the documentation as it says.``
    ///   and `Use an automatic link instead.`.
    #[test]
    fn help_that_offers_an_allow_or_a_guide_or_several_insertions_names_no_code() {
        let pedantic = r#"{"reason":"compiler-message","target":{},"message":{"level":"error","code":{"code":"clippy::doc_markdown"},"message":"m","spans":[{"file_name":"a.rs","line_start":2,"is_primary":true}],"children":[{"level":"help","message":"to override `-D clippy::pedantic` add `#[allow(clippy::doc_markdown)]`","spans":[]}]}}"#;
        let guide = r#"{"reason":"compiler-message","target":{},"message":{"level":"error","code":{"code":"rustdoc::missing_crate_level_docs"},"message":"m","spans":[{"file_name":"a.rs","line_start":1,"is_primary":true}],"children":[{"level":"help","message":"The following guide may be of use:\nhttps://example.org","spans":[]}]}}"#;
        let insertions = r#"{"reason":"compiler-message","target":{},"message":{"level":"error","code":{"code":"rustdoc::bare_urls"},"message":"m","spans":[{"file_name":"a.rs","line_start":3,"is_primary":true}],"children":[{"level":"help","message":"use an automatic link instead","spans":[{"suggested_replacement":"<"},{"suggested_replacement":">"}]}]}}"#;

        let fixes: Vec<String> = [pedantic, guide, insertions]
            .iter()
            .flat_map(|line| compiler_findings(line, Path::new("/r"), Levels::Errors, "rustc"))
            .map(|finding| finding.fix)
            .collect();

        assert_eq!(
            fixes,
            [
                "Read `cargo clippy --explain doc_markdown`, and change the code as it says.",
                "Run `cargo doc --workspace --no-deps` to read the whole message, and change the documentation as it says.",
                "Use an automatic link instead.",
            ]
        );
    }

    /// A Clippy lint without help points at its explanation.
    ///
    /// Scenario: a warning of `clippy::too_many_lines` with no help, with
    /// errors and warnings both read.
    ///
    /// Expected behavior:
    /// - the fix is
    ///   ``Read `cargo clippy --explain too_many_lines`, and change the code as it says.``.
    #[test]
    fn a_clippy_lint_without_help_points_at_its_explanation() {
        let line = r#"{"reason":"compiler-message","target":{},"message":{"level":"warning","code":{"code":"clippy::too_many_lines"},"message":"this function has too many lines (81/80)","spans":[{"file_name":"a.rs","line_start":1,"is_primary":true}],"children":[]}}"#;

        let findings = compiler_findings(line, Path::new("/r"), Levels::ErrorsAndWarnings, "rustc");

        assert_eq!(
            findings[0].fix,
            "Read `cargo clippy --explain too_many_lines`, and change the code as it says."
        );
    }

    /// A place that cargo prints is split into its path and its line.
    ///
    /// Scenario: three places: a path with a line and a column, a path with a
    /// line, and a path alone.
    ///
    /// Expected behavior:
    /// - the first two are `a/b.rs` at line 9;
    /// - the path alone is at line 1.
    #[test]
    fn a_place_is_split_into_its_path_and_line() {
        assert_eq!(place("a/b.rs:9:1"), ("a/b.rs".to_owned(), 9));
        assert_eq!(place("a/b.rs:9"), ("a/b.rs".to_owned(), 9));
        assert_eq!(place("a/Cargo.toml"), ("a/Cargo.toml".to_owned(), 1));
    }
}
