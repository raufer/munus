// SPDX-License-Identifier: Apache-2.0
//! The crates that depend on a changed one, directly or through others,
//! compiled by `cargo check` over every target, and nothing more: their lints
//! and their tests are CI's.
//!
//! A change that renames what another crate calls passes every stage that
//! runs on the changed crate alone. This stage finds it on the laptop, with
//! the compiler's own finding. The crates come from the workspace's own
//! description ([`Graph`]); a changed crate is left out, since `clippy`
//! compiles it already, so that no finding is printed twice. When the
//! description cannot be read, every crate but the changed ones is checked:
//! more than the change needs, never less.
//!
//! The stage is not in the list that [`super::standard`] returns, which says
//! why; it goes after `clippy` when it is let in.

use crate::affected::{self, Scope};
use crate::context::Context;
use crate::finding::Outcome;
use crate::map::table::quoted;
use crate::stage::cargo_lints::cargo_findings;
use crate::stage::cargo_messages::{Levels, compiler_findings};
use crate::stage::tool::{CARGO_INSTALL, Tool, cargo, no_crate};
use crate::stage::{Decision, Kind, Stage};
use crate::stages::graph::{Graph, dependents};
use crate::system::System;

/// The check of the crates that depend on a changed one.
#[derive(Clone, Debug)]
pub struct Dependents {
    graph: Graph,
}

/// What the stage runs: cargo's arguments that choose the crates, and the
/// sentence its note adds, which says which crates and why.
struct Plan {
    args: Vec<String>,
    said: String,
}

impl Dependents {
    /// Returns the stage, which reads in `graph` which crates depend on which.
    #[must_use]
    pub fn new(graph: &Graph) -> Self {
        Self {
            graph: graph.clone(),
        }
    }

    /// Returns what the stage runs, or why it does not run.
    fn plan(&self, context: &Context) -> Result<Plan, String> {
        let changed: Vec<String> = match affected::scope(context) {
            Scope::Crates(crates) => crates.into_iter().map(|found| found.package).collect(),
            Scope::Workspace => {
                return Err(
                    "The change reaches every crate, and `clippy` compiles each of them."
                        .to_owned(),
                );
            }
            Scope::Nothing => return Err(no_crate(context)),
        };
        let members = match &self.graph {
            Graph::Known(members) => members,
            Graph::Unknown(why) => return Ok(every_crate_but(&changed, why)),
            Graph::Unread => {
                return Ok(every_crate_but(
                    &changed,
                    "The workspace's description was not read.",
                ));
            }
        };
        let found = dependents(members, &changed);
        if found.is_empty() {
            return Err(format!(
                "No crate depends on {}, which the change touches.",
                quoted(&changed)
            ));
        }
        Ok(Plan {
            args: found
                .iter()
                .flat_map(|name| ["-p".to_owned(), name.clone()])
                .collect(),
            said: format!(
                "It checked the crates that depend on {}, directly or through others: {}.",
                quoted(&changed),
                quoted(&found)
            ),
        })
    }
}

/// The plan when which crates depend on `changed` is unknown, for the reason
/// `why`: every crate of the workspace but `changed`.
fn every_crate_but(changed: &[String], why: &str) -> Plan {
    let mut args = vec!["--workspace".to_owned()];
    args.extend(
        changed
            .iter()
            .flat_map(|name| ["--exclude".to_owned(), name.clone()]),
    );
    Plan {
        args,
        said: format!(
            "It checked every crate but {}, since which crates depend on them is unknown. {why}",
            quoted(changed)
        ),
    }
}

impl Stage for Dependents {
    fn name(&self) -> &'static str {
        "dependents"
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        match self.plan(context) {
            Ok(_) => Decision::Run,
            Err(why) => Decision::Skip(why),
        }
    }

    fn detail(&self, context: &Context) -> Option<String> {
        self.plan(context).ok().map(|plan| plan.said)
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let tool = Tool::new("cargo", CARGO_INSTALL);
        // A stage runs only once it decided to, so its plan is there.
        let Ok(plan) = self.plan(context) else {
            return Outcome::default();
        };
        let mut args: Vec<&str> = vec!["check"];
        args.extend(plan.args.iter().map(String::as_str));
        args.extend(["--all-targets", "--message-format", "json"]);
        let invocation = cargo(context, &args);
        match tool.launch(system, &invocation) {
            Ok(output) => {
                // What the compiler refuses, since a dependent's warnings
                // are CI's; and cargo's own lints, read as `clippy` reads
                // them, so that one that both runs print is printed once.
                let mut findings =
                    compiler_findings(&output.stdout, &context.root, Levels::Errors, "rustc");
                findings.extend(cargo_findings(&output.stderr, &context.root));
                tool.judge(&invocation, &output, findings)
            }
            Err(failed) => failed,
        }
    }
}
