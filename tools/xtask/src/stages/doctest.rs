// SPDX-License-Identifier: Apache-2.0
//! The doc tests: every example in the documentation, compiled and run by
//! `cargo test --doc`, which nextest does not run.
//!
//! `cargo test --doc` refuses a crate that has no library, a binary alone
//! among them, so the stage leaves such a crate out, and does not run when
//! the change touches no other. `cargo` leaves them out itself when it is
//! asked for the whole workspace.

use std::path::Path;
use std::sync::OnceLock;

use crate::affected::{self, Scope};
use crate::context::Context;
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, relative};
use crate::map::table::quoted;
use crate::stage::cargo_lints;
use crate::stage::cargo_messages::{Levels, compiler_findings};
use crate::stage::tool::{CARGO_INSTALL, Tool, cargo, no_crate};
use crate::stage::{Decision, Kind, Stage};
use crate::stages::graph::Graph;
use crate::stages::nextest::{rewrite, switched};
use crate::system::System;

/// The doc tests.
#[derive(Clone, Debug)]
pub struct Doctest {
    graph: Graph,
    /// Why the stage started no doc test, once a run has found that it must
    /// not.
    held: OnceLock<&'static str>,
}

impl Doctest {
    /// Returns the stage, which reads in `graph` which crates have a library.
    #[must_use]
    pub fn new(graph: &Graph) -> Self {
        Self {
            graph: graph.clone(),
            held: OnceLock::new(),
        }
    }

    /// Returns cargo's arguments that choose the crates to test and the
    /// crates left out, or why the stage does not run.
    fn plan(&self, context: &Context) -> Result<Plan, String> {
        let chosen: Vec<String> = match affected::scope(context) {
            Scope::Crates(crates) => crates.into_iter().map(|found| found.package).collect(),
            Scope::Workspace => return Ok(Plan::new(vec!["--workspace".to_owned()], Vec::new())),
            Scope::Nothing => return Err(no_crate(context)),
        };
        let (tested, left_out): (Vec<String>, Vec<String>) = match &self.graph {
            Graph::Known(members) => chosen.into_iter().partition(|name| {
                members
                    .iter()
                    .any(|member| member.name == *name && member.doc_tested)
            }),
            // What cannot be read leaves no crate out: more than the change
            // needs, never less.
            Graph::Unread | Graph::Unknown(_) => (chosen, Vec::new()),
        };
        if tested.is_empty() {
            return Err(format!(
                "The change touches only crates with no library for `cargo test --doc` to test: {}.",
                quoted(&left_out)
            ));
        }
        let args = tested
            .into_iter()
            .flat_map(|name| ["-p".to_owned(), name])
            .collect();
        Ok(Plan::new(args, left_out))
    }
}

/// What the stage runs: cargo's arguments that choose the crates, and the
/// crates of the change that it leaves out.
struct Plan {
    args: Vec<String>,
    left_out: Vec<String>,
}

impl Plan {
    const fn new(args: Vec<String>, left_out: Vec<String>) -> Self {
        Self { args, left_out }
    }
}

impl Stage for Doctest {
    fn name(&self) -> &'static str {
        "doctest"
    }

    fn kind(&self) -> Kind {
        Kind::Test
    }

    fn decide(&self, context: &Context) -> Decision {
        match self.plan(context) {
            Ok(_) => Decision::Run,
            Err(why) => Decision::Skip(why),
        }
    }

    fn detail(&self, context: &Context) -> Option<String> {
        if let Some(why) = self.held.get() {
            return Some((*why).to_owned());
        }
        let left_out = self.plan(context).ok()?.left_out;
        (!left_out.is_empty()).then(|| {
            format!(
                "It left out {}, with no library for `cargo test --doc` to test.",
                quoted(&left_out)
            )
        })
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let tool = Tool::new("cargo", CARGO_INSTALL);
        let set = rewrite::entries(context, system);
        if !set.is_empty() {
            self.held.get_or_init(|| rewrite::HELD);
            return Outcome::found(set);
        }
        // A stage runs only once it decided to, so its plan is there.
        let Ok(plan) = self.plan(context) else {
            return Outcome::default();
        };
        let mut args: Vec<&str> = vec!["test", "--doc"];
        args.extend(plan.args.iter().map(String::as_str));
        args.extend(["--message-format", "json"]);
        let invocation = rewrite::without(cargo(context, &args));
        let mut outcome = match tool.launch(system, &invocation) {
            Ok(output) => {
                let mut findings =
                    compiler_findings(&output.stdout, &context.root, Levels::Errors, "rustc");
                findings.extend(failures(&output.stdout, &context.root));
                findings.extend(cargo_lints::cargo_findings(&output.stderr, &context.root));
                tool.judge(&invocation, &output, findings)
            }
            Err(failed) => failed,
        };
        outcome.absorb(Outcome::found(switched::manifest_keys(
            context,
            system,
            Staged::Doctest,
            &["doctest"],
        )));
        outcome
    }
}

/// Returns a finding for each doc test that the test harness reports failed,
/// read from its heading `---- path - item (line N) stdout ----`.
#[must_use]
pub fn failures(stdout: &str, root: &Path) -> Vec<Finding> {
    stdout
        .lines()
        .filter_map(|line| line.strip_prefix("---- ")?.strip_suffix(" stdout ----"))
        .filter_map(|heading| {
            let (path, rest) = heading.split_once(" - ")?;
            let (item, line) = rest.rsplit_once(" (line ")?;
            let line = line.strip_suffix(')')?.parse::<u32>().ok()?;
            Some(Finding::new(
                Staged::Doctest,
                &relative(path, root),
                line,
                &format!("The example in the documentation of `{item}` failed."),
                "Run `cargo test --doc --workspace` to read its output, and correct the example or the item.",
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::failures;
    use std::path::Path;

    /// A failed doc test is a finding at its example.
    ///
    /// Scenario: what `cargo test --doc` printed for two failed examples: one
    /// of `add`, at line 5 of a crate's root named from the root, and one of
    /// `x::Y::new`, at line 40 of a file named by its whole path under the root
    /// `/r`.
    ///
    /// Expected behavior:
    /// - the findings are, in order, the whole `[doctest]` finding at line 5 of
    ///   `a/src/lib.rs` for `add` and the whole `[doctest]` finding at line 40
    ///   of `b/src/x.rs` for `x::Y::new`, each saying that the example in the
    ///   documentation of its item failed, with the fix to run
    ///   `cargo test --doc --workspace` to read its output and correct the
    ///   example or the item.
    #[test]
    fn a_failed_doc_test_is_found_at_its_example() {
        let stdout = "running 2 tests\ntest a/src/lib.rs - add (line 5) ... FAILED\n\nfailures:\n\n---- a/src/lib.rs - add (line 5) stdout ----\nTest executable failed (exit status: 101).\n\n---- /r/b/src/x.rs - x::Y::new (line 40) stdout ----\n";

        let lines: Vec<String> = failures(stdout, Path::new("/r"))
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            lines,
            [
                "[doctest] a/src/lib.rs:5: The example in the documentation of `add` failed. — fix: Run `cargo test --doc --workspace` to read its output, and correct the example or the item.",
                "[doctest] b/src/x.rs:40: The example in the documentation of `x::Y::new` failed. — fix: Run `cargo test --doc --workspace` to read its output, and correct the example or the item.",
            ]
        );
    }

    /// A run of doc tests that passes has no finding.
    ///
    /// Scenario: what `cargo test --doc` printed for one example that passed.
    ///
    /// Expected behavior:
    /// - there is no finding.
    #[test]
    fn a_passing_run_has_no_finding() {
        let stdout = "running 1 test\ntest a/src/lib.rs - add (line 5) ... ok\n";

        assert_eq!(failures(stdout, Path::new("/r")), []);
    }
}
