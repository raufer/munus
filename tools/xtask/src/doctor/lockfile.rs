// SPDX-License-Identifier: Apache-2.0
//! `Cargo.lock`, the pin of every dependency, asserted once before any stage
//! of `verify` starts: cargo resolves the workspace with `--locked`, and stops
//! where it would write the lockfile. A lockfile that does not fit is one
//! finding of `PIN-002` at the root manifest, and the run stops there; so it
//! does where cargo cannot resolve the workspace, as cargo's failure.
//!
//! This is what makes every later stage meet a fitting lockfile, so that no
//! command of `verify` writes it, the few that start without `--locked`
//! among them. `cargo metadata --no-deps` resolves nothing, so it asserts
//! nothing: the assertion asks for the whole graph.

use crate::context::Context;
use crate::finding::lints::House;
use crate::finding::{Finding, Outcome};
use crate::stage::tool::{CARGO_INSTALL, Tool, cargo};
use crate::system::System;

/// The id of the finding: `Cargo.lock` fits every manifest.
pub const LINT: House = House::Pin002;

/// The manifest at which the finding is given, from the root.
const MANIFEST: &str = "Cargo.toml";

/// What cargo says when `--locked` stopped it from writing the lockfile.
const STOPPED: &str = "--locked was passed";

/// The command that writes the lockfile to fit, which the fix names.
const MEND: &str = "cargo metadata --format-version 1 --offline";

/// Returns the outcome of asserting the lockfile: nothing where it fits,
/// `PIN-002` where cargo would write it, and cargo's failure where cargo
/// could not resolve the workspace.
#[must_use]
pub fn fits(context: &Context, system: &dyn System) -> Outcome {
    let tool = Tool::new("cargo", CARGO_INSTALL);
    let invocation = cargo(context, &["metadata", "--format-version", "1"]);
    let output = match tool.launch(system, &invocation) {
        Ok(output) => output,
        Err(failed) => return failed,
    };
    if output.succeeded() {
        return Outcome::default();
    }
    if !output.stderr.contains(STOPPED) {
        return tool.judge(&invocation, &output, Vec::new());
    }
    Outcome::found(vec![Finding::new(
        LINT,
        MANIFEST,
        1,
        "`Cargo.lock` does not fit the manifests of the workspace, so cargo would write it; `verify` asks cargo with `--locked`, which stopped it, and no stage ran",
        &fix(&output.stderr),
    )])
}

/// Returns the fix: cargo's own `help:` line as cargo printed it, then the
/// command it comes to for this run.
fn fix(stderr: &str) -> String {
    let help = stderr
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("help:"));
    match help {
        Some(help) => format!(
            "Cargo says `{help}` Here that command is `{MEND}`: run it at the root, and commit the `Cargo.lock` it writes"
        ),
        None => format!("Run `{MEND}` at the root, and commit the `Cargo.lock` it writes"),
    }
}
