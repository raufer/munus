// SPDX-License-Identifier: Apache-2.0
//! The stage `release`: every artefact of a release takes the workspace's one
//! version, and the scope on npm and the project on `PyPI` are stated once, in
//! `packaging/release.toml`.
//!
//! The version is `version` of `[workspace.package]` in the root `Cargo.toml`.
//! A published crate inherits it (`version.workspace = true`), so each crate's
//! package carries it. The other artefacts are written by the one producer,
//! `packaging/package.py`, from the binary that the workflow builds: the stage
//! asks the producer for the name of every file a release holds, and writes
//! the npm package that chooses a platform's package, which needs no binary,
//! under `<target>/xtask/release/`; each name must carry the version, and the
//! package's name, version and dependencies must be the scope's and the
//! version. Nothing else under `packaging/`, nor the workflow
//! `.github/workflows/release.yml`, may spell the scope or the version, so
//! that a change to either is one line. [`stated`] reads the two homes, and
//! [`checks`] judges what the producer wrote.

pub mod checks;
pub mod stated;

use std::path::Path;

use crate::context::Context;
use crate::finding::{Finding, Outcome};
use crate::stage::{Decision, Kind, Stage};
use crate::stages::Tool;
use crate::system::{Invocation, System};

/// The id of every finding of the stage.
pub const LINT: &str = "release";

/// The one home of the scope, the project and the platforms, from the root.
pub const HOME: &str = "packaging/release.toml";

/// The producer of every artefact but the crates, from the root.
pub const PRODUCER: &str = "packaging/package.py";

/// The workflow that builds and publishes a release, from the root.
pub const WORKFLOW: &str = ".github/workflows/release.yml";

/// The folder of the release's own files, from the root.
const PACKAGING: &str = "packaging/";

/// Every artefact of a release takes the workspace's one version, and the
/// scope and the project are stated once.
#[derive(Clone, Copy, Debug)]
pub struct Release;

impl Stage for Release {
    fn name(&self) -> &'static str {
        LINT
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        let manifests = context
            .packages
            .iter()
            .filter(|member| member.published.is_some())
            .any(|member| context.change.touches(&member.manifest));
        if manifests
            || context.change.touches(PACKAGING)
            || context.change.touches(WORKFLOW)
            || context.change.touches("Cargo.toml")
        {
            Decision::Run
        } else {
            Decision::Skip(context.change.untouched(
                "nothing of a release: not `packaging/`, its workflow, the root `Cargo.toml` or a published crate's manifest",
            ))
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let stated = match stated::Stated::read(context, system) {
            Ok(stated) => stated,
            Err(finding) => return Outcome::found(vec![*finding]),
        };
        let mut findings = stated::inherited(context, system);
        findings.extend(stated::elsewhere(context, system, &stated));
        let out = context.scratch(LINT);
        let listing = match produce(
            context,
            system,
            &["bundles", "--within", "artefacts", "--list"],
        ) {
            Ok(stdout) => stdout,
            Err(failed) => return with(failed, findings),
        };
        findings.extend(checks::names(&listing, &stated));
        let out_text = out.display().to_string();
        let folder = match produce(context, system, &["chooser", "--out", &out_text]) {
            Ok(stdout) => stdout.trim().to_owned(),
            Err(failed) => return with(failed, findings),
        };
        let manifest = Path::new(&folder).join("package.json");
        match system.read(&manifest) {
            Ok(text) => findings.extend(checks::chooser(&text, &stated)),
            Err(why) => findings.push(checks::at_producer(
                &format!("The producer wrote no `{}`: {why}", manifest.display()),
                "Run the producer's command `chooser` alone, and correct what stops it.",
            )),
        }
        Outcome::found(findings)
    }
}

/// Runs the producer with `args`, through `uv`, at the root; returns what it
/// printed, or the outcome of its failure.
fn produce(context: &Context, system: &dyn System, args: &[&str]) -> Result<String, Outcome> {
    let uv = context.pin("uv").unwrap_or("its pinned version");
    let tool = Tool::new(
        "uv",
        &format!("Install `uv` {uv}, which runs the producer, and put it on `PATH`."),
    );
    let mut line = vec!["run", "--no-project", PRODUCER];
    line.extend_from_slice(args);
    let invocation = Invocation::new("uv", &line, &context.root);
    let output = tool.launch(system, &invocation)?;
    if output.succeeded() {
        Ok(output.stdout)
    } else {
        Err(tool.judge(&invocation, &output, Vec::new()))
    }
}

/// The outcome of a failed producer, with the findings made before it.
fn with(mut failed: Outcome, findings: Vec<Finding>) -> Outcome {
    failed.findings.extend(findings);
    failed
}
