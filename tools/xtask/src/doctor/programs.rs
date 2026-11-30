// SPDX-License-Identifier: Apache-2.0
//! The programs that a command of the tool runs and no pin fixes, which
//! `doctor --land` checks: one today, `gh`, which starts and says a version.
//!
//! `cargo xtask land` reaches GitHub through `gh`, GitHub's own command
//! line. It has no pin: CI never runs it, and an exact pin would fail every
//! laptop whose `gh` is a release ahead. So the check is only that the
//! program is there and answers, which needs no network; whether it is
//! signed in is found by the first call that asks GitHub anything.

use crate::context::Context;
use crate::finding::{Outcome, ToolFailure};
use crate::system::{Invocation, RunError, System};

use super::version;

/// The program that reaches GitHub, as a failure names it.
pub const GH: &str = "gh";

/// The variable by which `gh` is told the repository, before its own choice
/// among the checkout's remotes: `land` sets it on every start of `gh`, and
/// the guard before a shell command reads it on a typed one.
pub const REPOSITORY: &str = "GH_REPO";

/// How to make `gh` run, as an instruction.
const INSTALL: &str = "Install `gh`, put it on `PATH`, and sign in with `gh auth login`; `cargo xtask doctor --land` checks that it starts.";

/// Checks that `gh` starts and says its version.
#[must_use]
pub fn check(context: &Context, system: &dyn System) -> Outcome {
    let invocation = Invocation::new("gh", &["--version"], &context.root);
    match system.run(&invocation) {
        Ok(output) if output.succeeded() && version(&output.stdout).is_some() => Outcome::default(),
        Ok(output) => Outcome::failed(ToolFailure::new(
            GH,
            &format!(
                "`{}` reported no version. It printed: {}",
                invocation.shown(),
                output.last_words()
            ),
            INSTALL,
        )),
        Err(error) => Outcome::failed(unstarted(&error)),
    }
}

/// Returns the failure of a `gh` that did not start.
#[must_use]
pub fn unstarted(error: &RunError) -> ToolFailure {
    ToolFailure::new(GH, &error.sentence(GH), INSTALL)
}
