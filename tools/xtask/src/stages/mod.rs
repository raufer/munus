// SPDX-License-Identifier: Apache-2.0
//! The stages that `verify` runs over this repository, and what they share:
//! starting a tool, and telling a tool's findings from its failure.
//!
//! Each stage reads its tool's own report into findings. A tool that exits
//! non-zero and reports nothing that reads as a finding has failed.

pub mod cargo_lints;
pub mod cargo_messages;
pub mod clippy;
pub mod dependencies;
pub mod dependents;
pub mod doc;
pub mod doctest;
pub mod format;
pub mod graph;
pub mod guides;
pub mod jscpd;
pub mod nextest;
pub mod pytest;
pub mod reuse;
pub mod site;

use std::path::Path;

use crate::affected;
use crate::changed::{Change, untracked};
use crate::context::Context;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::junit::{self, Failed};
use crate::known;
use crate::known::listed::listed;
use crate::stage::{Decision, Stage};
use crate::stages::graph::Graph;
use crate::system::{Invocation, Output, RunError, System};

/// How to install cargo, which every cargo command needs.
pub const CARGO_INSTALL: &str =
    "Install the Rust toolchain with `rustup`, and put `cargo` on `PATH`.";

/// Returns every stage of `verify`, in the order their notes are shown: the
/// lints, the kernel's build with no `std`, the dependency policy and the
/// unused dependencies of [`dependencies`], the portal's build of [`site`], the checks of
/// [`crate::rules`], the map lint of [`crate::map`], code written twice of
/// [`jscpd`], the lints on the hubs of [`guides`],
/// the known findings and the trailers of [`crate::known`], the generated
/// files of `gen::Gen`, then the tests, then
/// one run of tests for each model. `graph` is what the doc tests read of the
/// workspace. Each stage whose findings `known.toml` may hold is wrapped by
/// [`crate::known::listed::listed`].
///
/// The check of the crates that depend on a changed one,
/// [`dependents::Dependents`], is not in the list: with it, `verify` after a
/// one-line edit of a stand-in kernel of 20,000 lines took a median past the
/// 10 seconds that the plan allows. It goes after `clippy` when it is let in.
///
/// Nor is the check of a feature that only the tests turn on,
/// [`dependencies::features::Features`]: on the tree as it stands it finds
/// five features of `hashbrown` that `referencing` turns on in the tests of
/// `cli`, through `jsonschema`, which is a crate this list does not own. It
/// goes after `shear` when it is let in.
#[must_use]
pub fn standard(context: &Context, graph: &Graph) -> Vec<Box<dyn Stage>> {
    let mut stages: Vec<Box<dyn Stage>> = vec![
        Box::new(format::Format),
        Box::new(clippy::Clippy),
        Box::new(doc::Doc),
        Box::new(dependencies::no_std::NoStd),
        Box::new(reuse::Reuse),
        Box::new(dependencies::deny::Deny),
        Box::new(dependencies::shear::Shear),
        Box::new(dependencies::package::Package),
        Box::new(site::Site),
    ];
    stages.extend(crate::rules::standard().into_iter().map(listed));
    stages.push(listed(Box::new(crate::map::Map)));
    stages.push(Box::new(jscpd::Jscpd));
    stages.push(Box::new(guides::Guides));
    stages.push(Box::new(known::Known));
    stages.push(Box::new(crate::r#gen::Gen));
    stages.extend([
        Box::new(nextest::Nextest) as Box<dyn Stage>,
        Box::new(doctest::Doctest::new(graph)),
        Box::new(crate::release::Release),
    ]);
    for model in &context.models {
        stages.push(Box::new(pytest::Pytest::new(model)));
    }
    stages
}

/// Holds a tool's name as a person installs it, and how to install it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tool {
    /// The tool's name.
    pub name: String,
    /// What to do when it is missing, as an instruction.
    pub install: String,
}

impl Tool {
    /// Returns a tool with its name and how to install it.
    #[must_use]
    pub fn new(name: &str, install: &str) -> Self {
        Self {
            name: name.to_owned(),
            install: install.to_owned(),
        }
    }

    /// Runs `invocation` as this tool. A program that cannot start is the
    /// failure of that program, which is cargo when this tool is a cargo
    /// command.
    ///
    /// # Errors
    ///
    /// Returns an [`Outcome`] that holds the failure when it cannot start.
    pub fn launch(&self, system: &dyn System, invocation: &Invocation) -> Result<Output, Outcome> {
        system.run(invocation).map_err(|error| {
            let program = invocation.name();
            let message = match error {
                RunError::NotFound => format!("The program `{program}` was not found on `PATH`."),
                RunError::Refused(why) => format!("The program `{program}` could not start: {why}"),
            };
            let install = if program == "cargo" && self.name != "cargo" {
                CARGO_INSTALL
            } else {
                &self.install
            };
            Outcome::failed(ToolFailure::new(&program, &message, install))
        })
    }

    /// Returns the failed cases of the `JUnit` report at `report`. No report
    /// is no case: the tool stopped before it wrote one, and its exit decides.
    ///
    /// # Errors
    ///
    /// Returns this tool's failure when the report is there and cannot be read.
    pub fn cases(&self, system: &dyn System, report: &Path) -> Result<Vec<Failed>, ToolFailure> {
        let Ok(xml) = system.read(report) else {
            return Ok(Vec::new());
        };
        junit::failed(&xml).map_err(|why| {
            ToolFailure::new(
                &self.name,
                &format!("The report `{}` cannot be read: {why}", report.display()),
                &format!(
                    "Read `{}` by hand, and run `cargo xtask verify` again.",
                    report.display()
                ),
            )
        })
    }

    /// Returns the outcome of a run: its findings when it reported any, clean
    /// when it exited 0, and else this tool's failure. A cargo command that
    /// cargo does not have is a tool that is not installed.
    #[must_use]
    pub fn judge(
        &self,
        invocation: &Invocation,
        output: &Output,
        findings: Vec<Finding>,
    ) -> Outcome {
        if !findings.is_empty() || output.succeeded() {
            return Outcome::found(findings);
        }
        if output.stderr.contains("error: no such command") {
            let message = format!(
                "`{}` is not a command that cargo has, so `{}` is not installed.",
                invocation.short(),
                self.name
            );
            return Outcome::failed(ToolFailure::new(&self.name, &message, &self.install));
        }
        let code = output
            .code
            .map_or_else(|| "a signal".to_owned(), |code| format!("code {code}"));
        let message = format!(
            "`{}` ended with {code} and reported no finding. It printed: {}",
            invocation.short(),
            output.last_words()
        );
        let fix = format!(
            "Run `{}` alone to read the whole of its output, and correct what stops it.",
            invocation.shown()
        );
        Outcome::failed(ToolFailure::new(&self.name, &message, &fix))
    }
}

/// Returns an invocation of cargo at the repository's root.
#[must_use]
pub fn cargo(context: &Context, args: &[&str]) -> Invocation {
    Invocation::new(&context.cargo, args, &context.root)
}

/// Returns an invocation of cargo with `command`, then the arguments that
/// choose the crates the change affects (`whole` for the workspace), then
/// `rest`.
#[must_use]
pub fn cargo_for(context: &Context, command: &[&str], whole: &str, rest: &[&str]) -> Invocation {
    let chosen = affected::packages(&affected::scope(context), whole);
    let mut args: Vec<&str> = command.to_vec();
    args.extend(chosen.iter().map(String::as_str));
    args.extend_from_slice(rest);
    cargo(context, &args)
}

/// Returns whether the change affects a crate of the Rust workspace, the
/// decision of every stage that runs cargo.
#[must_use]
pub fn rust_decision(context: &Context) -> Decision {
    match affected::scope(context) {
        affected::Scope::Nothing => Decision::Skip(no_crate(context)),
        affected::Scope::Workspace | affected::Scope::Crates(_) => Decision::Run,
    }
}

/// Returns why a stage that runs cargo does not run for a change that
/// affects no crate.
#[must_use]
pub fn no_crate(context: &Context) -> String {
    context
        .change
        .untouched("no Rust crate and no file of the workspace's build")
}

/// Returns a finding at `path`'s first line, for a fact about a whole file.
#[must_use]
pub fn at_file(lint: &str, path: &str, message: &str, fix: &str) -> Finding {
    Finding::new(lint, path, 1, message, fix)
}

/// Returns a finding, under `lint`, for each file named one of `names` that
/// lies below the root: in the change's paths, or every file that git
/// tracks or would track when the change is unknown.
#[must_use]
pub fn nested(context: &Context, system: &dyn System, lint: &str, names: &[&str]) -> Vec<Finding> {
    let paths: Vec<String> = match context.against() {
        Change::Known { paths, .. } => paths
            .iter()
            .filter(|changed| !changed.deleted)
            .map(|changed| changed.path.clone())
            .collect(),
        Change::Unknown(_) => tracked(context, system),
    };
    paths
        .iter()
        .filter(|path| {
            let file = Path::new(path);
            file.parent().is_some_and(|folder| !folder.as_os_str().is_empty())
                && file
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| names.contains(&name))
        })
        .map(|path| {
            let name = Path::new(path)
                .file_name()
                .map_or_default(|name| name.to_string_lossy().into_owned());
            Finding::new(
                lint,
                path,
                1,
                &format!(
                    "The file `{name}` replaces the root's configuration for every crate below it, so a run by hand there judges by other rules than `verify`"
                ),
                &format!("Remove it, and change the root's `{name}`, which its owner reviews"),
            )
        })
        .collect()
}

/// Every file that git tracks, or would track, at the root; none outside a
/// git repository.
fn tracked(context: &Context, system: &dyn System) -> Vec<String> {
    let invocation = Invocation::new(
        "git",
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
        &context.root,
    );
    system
        .run(&invocation)
        .ok()
        .filter(Output::succeeded)
        .map_or_default(|output| {
            untracked(&output.stdout)
                .into_iter()
                .map(|changed| changed.path)
                .collect()
        })
}
