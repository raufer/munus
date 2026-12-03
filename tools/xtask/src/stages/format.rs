// SPDX-License-Identifier: Apache-2.0
//! The format check: `rustfmt` over every crate, checked and never rewritten,
//! with one finding for each file that it would change.
//!
//! rustfmt reads the configuration nearest each file, and one below the root
//! would replace the root's. `--config-path` names the root's, or an empty
//! one when the root holds none, so that every file is laid out by the same
//! rules, and a configuration below the root is refused
//! ([`crate::stages::nested`]).
//!
//! `cargo fmt` takes no `--locked`, and resolves no dependency, so it never
//! writes `Cargo.lock`.
//!
//! A file that does not parse is one finding, never rustfmt's failure. Where
//! the compiler reported that file, the finding is the compiler's, which
//! `clippy` and `rustdoc` print as one, and rustfmt's is dropped by
//! [`yield_to_compiler`]; where it reported nothing for it, as for a module
//! that `cfg` leaves out of this machine's build, the finding is rustfmt's,
//! at the line rustfmt gives. The two are told apart by file alone, since
//! their lines and words can differ for one fault.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::context::Context;
use crate::finding::lints::Staged;
use crate::finding::{Code, Finding, Outcome, ToolFailure, relative};
use crate::stage::cargo_messages::place;
use crate::stage::tool::{Tool, rust_decision};
use crate::stage::{Decision, Kind, Note, Report, Stage};
use crate::stages::{cargo_for, nested};
use crate::system::System;

/// The stage's name, and the id of its findings.
pub const NAME: &str = "rustfmt";

/// The id of the stage's own findings.
pub const LINT: Staged = Staged::Rustfmt;

/// How the message of a file that does not parse opens.
const UNPARSED: &str = "The file does not parse: ";

/// The format check.
#[derive(Clone, Copy, Debug)]
pub struct Format;

impl Stage for Format {
    fn name(&self) -> &'static str {
        NAME
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        rust_decision(context)
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let tool = Tool::new(
            NAME,
            "Install the formatter with `rustup component add rustfmt`.",
        );
        let configuration = match root_configuration(context, system) {
            Ok(configuration) => configuration,
            Err(failed) => return failed,
        };
        let invocation = cargo_for(
            context,
            &["fmt"],
            "--all",
            &[
                "--check",
                "--",
                "--color",
                "never",
                "--config-path",
                &configuration.to_string_lossy(),
            ],
        );
        let mut outcome = match tool.launch(system, &invocation) {
            Ok(output) => {
                let mut findings = findings(&output.stdout, &context.root);
                findings.extend(unparsed(&output.stderr, &context.root));
                tool.judge(&invocation, &output, findings)
            }
            Err(failed) => failed,
        };
        outcome.absorb(Outcome::found(nested(
            context,
            system,
            LINT,
            &CONFIGURATIONS,
        )));
        outcome
    }
}

/// The names of rustfmt's configuration, in the order rustfmt looks for them
/// in a folder, which `verify` reads at the root alone.
pub const CONFIGURATIONS: [&str; 2] = [".rustfmt.toml", "rustfmt.toml"];

/// Returns the configuration that rustfmt is given for every file: the
/// root's, else an empty one written under the target directory, so that a
/// configuration below the root is never read.
fn root_configuration(context: &Context, system: &dyn System) -> Result<PathBuf, Outcome> {
    if let Some(found) = CONFIGURATIONS
        .iter()
        .map(|name| context.root.join(name))
        .find(|path| system.read(path).is_ok())
    {
        return Ok(found);
    }
    let empty = context.scratch("rustfmt.toml");
    system.write(&empty, "").map_err(|why| {
        Outcome::failed(ToolFailure::new(
            NAME,
            &format!("`{}` cannot be written: {why}", empty.display()),
            &format!(
                "Make `{}` writable, and run `cargo xtask verify` again.",
                context.target.display()
            ),
        ))
    })?;
    Ok(empty)
}

/// Returns one finding for each file that rustfmt's standard error names in
/// a diagnostic of the parser, in the compiler's form: a heading `error: …`
/// or `error[E…]: …`, then the place, `--> path:line:column`. A file's first
/// diagnostic gives its line and its message.
#[must_use]
pub fn unparsed(stderr: &str, root: &Path) -> Vec<Finding> {
    let mut found: Vec<Finding> = Vec::new();
    let mut lines = stderr
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    while let Some(line) = lines.next() {
        let Some(rest) = line.strip_prefix("error") else {
            continue;
        };
        let message = rest.strip_prefix(": ").or_else(|| {
            rest.strip_prefix("[E")
                .and_then(|rest| rest.split_once("]: "))
                .filter(|(digits, _)| compiler(&format!("E{digits}")))
                .map(|(_, message)| message)
        });
        let (Some(message), Some(at)) = (
            message,
            lines.next().and_then(|next| next.strip_prefix("--> ")),
        ) else {
            continue;
        };
        let (path, line) = place(at);
        let path = relative(&path, root);
        if found.iter().all(|finding| finding.path != path) {
            found.push(Finding::new(
                LINT,
                &path,
                line,
                &format!("{UNPARSED}{message}"),
                "Correct the code at that line as the message says; `cargo fmt --all --check` prints the whole of it",
            ));
        }
    }
    found
}

/// Drops each of rustfmt's findings of a file that does not parse where the
/// compiler reported that same file with an error of its own (`rustc`, or a
/// code such as `E0765`), so that one file is one line; the note of `rustfmt`
/// then counts what is printed. It takes the settled report, since the
/// compiler's findings are other stages'.
pub fn yield_to_compiler(report: &mut Report) {
    let compiled: BTreeSet<String> = report
        .outcome
        .findings
        .iter()
        .filter(|finding| compiler(finding.lint.as_str()))
        .map(|finding| finding.path.clone())
        .collect();
    let before = report.outcome.findings.len();
    report.outcome.findings.retain(|finding| {
        !(finding.lint == Code::from(LINT)
            && finding.message.starts_with(UNPARSED)
            && compiled.contains(&finding.path))
    });
    let dropped = before - report.outcome.findings.len();
    for note in &mut report.notes {
        if let Note::Ran {
            stage, findings, ..
        } = note
            && stage == NAME
        {
            *findings = findings.saturating_sub(dropped);
        }
    }
}

/// Whether an id is one of the compiler's own errors: `rustc`, for a message
/// with no code, or a code such as `E0425`.
fn compiler(lint: &str) -> bool {
    lint == "rustc"
        || lint
            .strip_prefix('E')
            .is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
}

/// Returns one finding for each file that `rustfmt --check` shows a change
/// for, at the line of its first change. Each change is a heading
/// `Diff in path:line:` at the first line of context shown before it.
#[must_use]
pub fn findings(stdout: &str, root: &Path) -> Vec<Finding> {
    let mut findings: Vec<Finding> = Vec::new();
    let mut lines = stdout.lines().peekable();
    while let Some(text) = lines.next() {
        let Some(heading) = text.strip_prefix("Diff in ") else {
            continue;
        };
        let (path, start) = place(heading.trim_end_matches(':'));
        let mut context = 0;
        while lines.next_if(|next| next.starts_with(' ')).is_some() {
            context += 1;
        }
        let line = start.saturating_add(context);
        let path = relative(&path, root);
        if findings.iter().all(|finding| finding.path != path) {
            findings.push(Finding::new(
                LINT,
                &path,
                line,
                "The file is not laid out as `rustfmt` lays it out.",
                "Run `cargo fmt --all`.",
            ));
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::{findings, unparsed};
    use std::path::Path;

    /// Each file that `rustfmt` would change is one finding, at its first
    /// change.
    ///
    /// Scenario: what `cargo fmt --check` printed of three changes: two in a
    /// crate's root, the first a hunk at line 2 whose first changed line is its
    /// fourth, and one in another crate's `main.rs` at line 1.
    ///
    /// Expected behavior:
    /// - the findings are, in order, `[rustfmt]` at line 5 of `a/src/lib.rs`
    ///   and `[rustfmt]` at line 1 of `b/src/main.rs`, each asserted whole: the
    ///   file is not laid out as `rustfmt` lays it out, and the fix is to run
    ///   `cargo fmt --all`.
    #[test]
    fn each_file_with_a_change_is_one_finding_at_its_first_change() {
        let stdout = "Diff in /r/a/src/lib.rs:2:\n a\n b\n c\n-x\n+y\n d\nDiff in /r/a/src/lib.rs:12:\n-x\nDiff in /r/b/src/main.rs:1:\n-z\n";

        let lines: Vec<String> = findings(stdout, Path::new("/r"))
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            lines,
            [
                "[rustfmt] a/src/lib.rs:5: The file is not laid out as `rustfmt` lays it out. — fix: Run `cargo fmt --all`.",
                "[rustfmt] b/src/main.rs:1: The file is not laid out as `rustfmt` lays it out. — fix: Run `cargo fmt --all`.",
            ]
        );
    }

    /// `cargo fmt --check` that prints no change has no finding.
    ///
    /// Scenario: `cargo fmt --check` prints nothing.
    ///
    /// Expected behavior:
    /// - there is no finding.
    #[test]
    fn output_with_no_change_has_no_finding() {
        assert_eq!(findings("", Path::new("/r")), []);
    }

    /// What `cargo fmt --check` printed on standard error for a module that
    /// does not parse, the repository's root written `/r`.
    const MODULE: &str = "error: unknown start of token: \\\n  --> /r/tools/xtask/src/stages/doc.rs:30:39\n   |\n30 |         let tool = Tool::new(\"cargo\", \\&CARGO_INSTALL);\n   |                                       ^\n\nError writing files: failed to resolve mod `doc`: cannot parse /r/tools/xtask/src/stages/doc.rs\n";

    /// The heads of the findings of files that do not parse.
    fn heads(stderr: &str) -> Vec<String> {
        unparsed(stderr, Path::new("/r"))
            .iter()
            .map(|finding| format!("{}:{}: {}", finding.path, finding.line, finding.message))
            .collect()
    }

    /// Each file that a diagnostic of the parser names is one finding, at its
    /// first diagnostic, and nothing else is.
    ///
    /// Scenario: what `cargo fmt --check` printed on standard error: a module
    /// that does not parse, with the line that fails to resolve it; the crate's
    /// root that does not parse, which no other line names; a diagnostic with a
    /// code; two diagnostics in one file; cargo fmt's own refusal of a package
    /// that is not a member; and an error in rustfmt's configuration.
    ///
    /// Expected behavior:
    /// - the module is one finding at line 30, that the file does not parse,
    ///   with the parser's words;
    /// - the crate's root is one finding at line 44;
    /// - the diagnostic with a code is one finding at line 43, without its
    ///   code;
    /// - the two diagnostics in one file are one finding, at the first one's
    ///   line 34;
    /// - the refusal and the error in the configuration are no finding.
    #[test]
    fn each_file_named_by_a_diagnostic_of_the_parser_is_one_finding_and_nothing_else_is() {
        // The crate's root, which rustfmt names in no line of its own.
        let root = "error: unknown start of token: \\\n  --> /r/tools/xtask/src/lib.rs:44:18\n   |\n44 | fn f() { let a = \\&1; }\n   |                  ^\n\n";
        // A diagnostic with a code, cut to its heading, its place and the line after.
        let coded = "error[E0765]: unterminated double quote string\n  --> /r/tools/xtask/src/stages/doc.rs:43:92\n   |\n\nError writing files: failed to resolve mod `doc`: cannot parse /r/tools/xtask/src/stages/doc.rs\n";
        // Two diagnostics in one file, cut the same way: the first gives the line.
        let twice = "error: prefix `workspace` is unknown\n  --> /r/tools/xtask/src/stages/doc.rs:34:16\n   |\n\nerror[E0765]: unterminated double quote string\n  --> /r/tools/xtask/src/stages/doc.rs:43:92\n   |\n";
        // cargo fmt's own refusal, cut to its first two lines.
        let refused = "package `nonexistent` is not a member of the workspace\nThis utility formats all bin and lib files of the current crate using rustfmt.\n";

        assert_eq!(
            heads(MODULE),
            [
                "tools/xtask/src/stages/doc.rs:30: The file does not parse: unknown start of token: \\."
            ]
        );
        assert_eq!(
            heads(root),
            ["tools/xtask/src/lib.rs:44: The file does not parse: unknown start of token: \\."]
        );
        assert_eq!(
            heads(coded),
            [
                "tools/xtask/src/stages/doc.rs:43: The file does not parse: unterminated double quote string."
            ]
        );
        assert_eq!(
            heads(twice),
            [
                "tools/xtask/src/stages/doc.rs:34: The file does not parse: prefix `workspace` is unknown."
            ]
        );
        assert_eq!(heads(refused), Vec::<String>::new());
        assert_eq!(
            heads("error: cannot parse the config\n"),
            Vec::<String>::new()
        );
    }
}
