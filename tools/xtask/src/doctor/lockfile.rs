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
//! nothing: the assertion asks for the graph, of this machine's platform
//! alone, so that it needs no crate that only another platform builds. The
//! lockfile is held for every platform all the same.
//!
//! It is seen where the built tool is started directly. `cargo xtask` is
//! cargo's own `run --locked` (`.cargo/config.toml`), so there cargo stops
//! first, with its own error, and the tool never starts; the stop hook reads
//! that error as this finding ([`found`]).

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
pub const STOPPED: &str = "--locked was passed";

/// Returns the outcome of asserting the lockfile: nothing where it fits,
/// `PIN-002` where cargo would write it, and cargo's failure where cargo
/// could not resolve the workspace.
#[must_use]
pub fn fits(context: &Context, system: &dyn System) -> Outcome {
    let tool = Tool::new("cargo", CARGO_INSTALL);
    let invocation = cargo(
        context,
        &[
            "metadata",
            "--format-version",
            "1",
            "--filter-platform",
            "host-tuple",
        ],
    );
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
    Outcome::found(vec![found(&output.stderr)])
}

/// Returns the finding where cargo, asked with `--locked`, stopped at a
/// lockfile that does not fit, as its `stderr` says ([`STOPPED`]).
#[must_use]
pub fn found(stderr: &str) -> Finding {
    Finding::new(
        LINT,
        MANIFEST,
        1,
        "`Cargo.lock` does not fit the manifests of the workspace, so cargo would write it; `verify` asks cargo with `--locked`, which stopped it, and no stage ran",
        &fix(stderr),
    )
}

/// Returns the fix: cargo's own `help:` line as cargo printed it, then the
/// registry's.
fn fix(stderr: &str) -> String {
    let mend = LINT.entry().fix.text();
    stderr
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("help:"))
        .map_or_else(
            || mend.to_owned(),
            |help| format!("Cargo says `{help}` {mend}"),
        )
}
