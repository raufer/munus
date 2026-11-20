// SPDX-License-Identifier: Apache-2.0
//! One model's tests, run by pytest through `uv run --locked`, read back from
//! the `JUnit` report that pytest writes.
//!
//! The model's environment, its report and Hypothesis's examples are kept
//! under the target directory, so that a run writes nothing into the tree.
//! The stage runs when the change touches a file under the model's folder,
//! and no other model's suite runs for it.

use crate::context::Context;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::junit::Failed;
use crate::stage::{Decision, Kind, Stage};
use crate::stages::{Tool, at_file};
use crate::system::{Invocation, Output, System};

/// pytest's exit code when it collected no test.
const NO_TESTS: i32 = 5;

/// One model's tests.
#[derive(Clone, Debug)]
pub struct Pytest {
    /// The model's folder, from the root, such as `models/reference`.
    model: String,
}

impl Pytest {
    /// Returns the stage that runs the tests of the model in `model`.
    #[must_use]
    pub fn new(model: &str) -> Self {
        Self {
            model: model.to_owned(),
        }
    }

    fn key(&self) -> String {
        self.model.replace('/', "-")
    }

    /// The command that runs the suite, its report written to `report`.
    fn invocation(&self, context: &Context, report: &str) -> Invocation {
        let environment = context.scratch("venv").join(self.key());
        let examples = context.scratch("hypothesis").join(self.key());
        Invocation::new(
            "uv",
            &[
                "run",
                "--locked",
                "pytest",
                "-q",
                "-p",
                "no:cacheprovider",
                "-o",
                "junit_family=xunit1",
                "--junitxml",
                report,
            ],
            &context.root.join(&self.model),
        )
        .with_env("UV_PROJECT_ENVIRONMENT", &environment.to_string_lossy())
        .with_env("HYPOTHESIS_STORAGE_DIRECTORY", &examples.to_string_lossy())
        .with_env("PYTHONDONTWRITEBYTECODE", "1")
    }

    /// The findings that pytest's and uv's exit say without a report: no test
    /// collected, or a lock that does not match the project.
    fn said(&self, output: &Output) -> Vec<Finding> {
        let mut findings = Vec::new();
        if output.code == Some(NO_TESTS) {
            findings.push(at_file(
                "pytest",
                &format!("{}/pyproject.toml", self.model),
                &format!("The suite of `{}` collected no test.", self.model),
                &format!(
                    "Run `uv run pytest -q` in `{}`, and restore the tests it no longer collects.",
                    self.model
                ),
            ));
        }
        if output.stderr.contains("needs to be updated") {
            findings.push(at_file(
                "uv",
                &format!("{}/uv.lock", self.model),
                "The lock file does not match `pyproject.toml`.",
                &format!(
                    "Run `uv lock` in `{}`, and keep the lock in the change.",
                    self.model
                ),
            ));
        }
        findings
    }
}

impl Stage for Pytest {
    fn name(&self) -> &str {
        &self.model
    }

    fn kind(&self) -> Kind {
        Kind::Test
    }

    fn decide(&self, context: &Context) -> Decision {
        if context.change.touches(&format!("{}/", self.model)) {
            Decision::Run
        } else {
            Decision::Skip(
                context
                    .change
                    .untouched(&format!("nothing under `{}`", self.model)),
            )
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let version = context.pin("uv").unwrap_or("its pinned version");
        let tool = Tool::new(
            "uv",
            &format!("Install `uv` {version}, and put it on `PATH`."),
        );
        let report = context
            .scratch("pytest")
            .join(format!("{}.xml", self.key()));
        if let Err(why) = system.remove(&report) {
            let message = format!(
                "The old report `{}` cannot be removed: {why}",
                report.display()
            );
            return Outcome::failed(ToolFailure::new(
                "uv",
                &message,
                "Remove the file by hand, and run `cargo xtask verify` again.",
            ));
        }
        let invocation = self.invocation(context, &report.to_string_lossy());
        let output = match tool.launch(system, &invocation) {
            Ok(output) => output,
            Err(failed) => return failed,
        };
        if output.succeeded() {
            return Outcome::default();
        }
        let mut findings = self.said(&output);
        // With no report, uv or pytest stopped before any test ran: a tool's
        // failure, judged below.
        match tool.cases(system, &report) {
            Ok(cases) => findings.extend(cases.iter().map(|case| self.finding(case))),
            Err(failure) => {
                return Outcome {
                    findings,
                    failures: vec![failure],
                };
            }
        }
        tool.judge(&invocation, &output, findings)
    }
}

impl Pytest {
    /// Returns the finding for one failed test: at the line of the test file
    /// where it failed, else where the test starts, else at the model's
    /// `pyproject.toml`.
    #[must_use]
    pub fn finding(&self, case: &Failed) -> Finding {
        let raised = case.file.as_deref().and_then(|file| {
            case.text.lines().rev().find_map(|line| {
                line.strip_prefix(file)?
                    .strip_prefix(':')?
                    .split_once(':')?
                    .0
                    .parse::<u32>()
                    .ok()
            })
        });
        // pytest counts a test's line from 0.
        let line = raised.or_else(|| case.line.map(|line| line.saturating_add(1)));
        let (path, line) = match (&case.file, line) {
            (Some(file), line) => (format!("{}/{file}", self.model), line.unwrap_or(1)),
            (None, _) => (format!("{}/pyproject.toml", self.model), 1),
        };
        let said = case.message.lines().next().map_or("", str::trim);
        let message = if said.is_empty() {
            format!("The test `{}` failed.", case.name)
        } else {
            format!("The test `{}` failed: {said}", case.name)
        };
        let target = case.file.as_ref().map_or_else(
            || case.name.clone(),
            |file| format!("{file}::{}", case.name),
        );
        let fix = format!(
            "Run `uv run pytest {target}` in `{}` to read its output, and correct the test or the model.",
            self.model
        );
        Finding::new("pytest", &path, line, &message, &fix)
    }
}

#[cfg(test)]
mod tests {
    use super::Pytest;
    use crate::junit::Failed;

    #[test]
    fn a_failed_test_is_found_at_the_line_that_raised() {
        let case = Failed {
            class: "tests.test_decisions".to_owned(),
            name: "test_planted".to_owned(),
            file: Some("tests/test_decisions.py".to_owned()),
            line: Some(31),
            message: "assert 1 == 2".to_owned(),
            text: "def test_planted():\n>       assert 1 == 2\n\ntests/test_decisions.py:33: AssertionError".to_owned(),
        };

        assert_eq!(
            Pytest::new("models/reference").finding(&case).to_string(),
            "[pytest] models/reference/tests/test_decisions.py:33: The test `test_planted` failed: assert 1 == 2. — fix: Run `uv run pytest tests/test_decisions.py::test_planted` in `models/reference` to read its output, and correct the test or the model."
        );
    }

    #[test]
    fn without_a_traceback_the_test_is_found_where_it_starts() {
        let case = Failed {
            name: "test_x".to_owned(),
            file: Some("tests/test_x.py".to_owned()),
            line: Some(9),
            ..Failed::default()
        };

        let found = Pytest::new("models/m").finding(&case);

        assert_eq!(
            (found.path.as_str(), found.line),
            ("models/m/tests/test_x.py", 10)
        );
        assert_eq!(found.message, "The test `test_x` failed.");
    }

    #[test]
    fn a_collection_error_with_no_file_is_found_at_the_project() {
        let case = Failed {
            name: "tests.test_x".to_owned(),
            message: "collection failure".to_owned(),
            ..Failed::default()
        };

        let found = Pytest::new("models/m").finding(&case);

        assert_eq!(
            (found.path.as_str(), found.line),
            ("models/m/pyproject.toml", 1)
        );
    }
}
