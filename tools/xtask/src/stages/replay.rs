// SPDX-License-Identifier: Apache-2.0
//! The conformance kit: every vector under `spec/vectors/`, replayed against
//! the kernel's driver by the tool `replay`, as `cargo run -p replay` starts
//! it in the build that the tests made.
//!
//! The replayer prints each vector that failed as a finding in the
//! repository's form, `[replay] path:line: what — fix: how`, and nothing else
//! on standard output: a vector out of scope, at an input or a read that the
//! kernel has not built, is no finding. The stage reads those lines back.
//! It runs for a change to the vectors, to the replayer, to the kernel whose
//! driver it is, or to the workspace's build.

use crate::affected::WORKSPACE_FILES;
use crate::context::Context;
use crate::finding::{Finding, Outcome};
use crate::stage::tool::{CARGO_INSTALL, Tool, cargo};
use crate::stage::{Decision, Kind, Stage};
use crate::system::System;

/// The id of a vector that failed, the replayer's own.
pub const LINT: &str = "replay";

/// The folder of the kit's vectors, from the root.
pub const VECTORS: &str = "spec/vectors";

/// The paths from the root whose change concerns the stage, beside the
/// workspace's build: the vectors, the replayer and the kernel.
pub const WATCHES: [&str; 3] = [
    "spec/vectors/",
    "tools/replay/",
    "crates/contexts/plane/domain/kernel/",
];

/// The kit's vectors, replayed against the kernel.
#[derive(Clone, Copy, Debug)]
pub struct Replay;

impl Stage for Replay {
    fn name(&self) -> &'static str {
        "replay"
    }

    fn kind(&self) -> Kind {
        Kind::Test
    }

    fn decide(&self, context: &Context) -> Decision {
        if WATCHES
            .iter()
            .chain(WORKSPACE_FILES.iter())
            .any(|watched| context.change.touches(watched))
        {
            Decision::Run
        } else {
            Decision::Skip(context.change.untouched(
                "no vector under `spec/vectors/`, nothing of `replay` or the kernel, and not the workspace's build",
            ))
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let invocation = cargo(context, &["run", "--quiet", "-p", "replay", "--", VECTORS]);
        let tool = Tool::new("replay", CARGO_INSTALL);
        let output = match tool.launch(system, &invocation) {
            Ok(output) => output,
            Err(failed) => return failed,
        };
        let findings: Vec<Finding> = output.stdout.lines().filter_map(finding).collect();
        tool.judge(&invocation, &output, findings)
    }

    fn detail(&self, _context: &Context) -> Option<String> {
        Some(format!(
            "It replayed every vector of `{VECTORS}/` against the kernel's driver; a vector out of scope, at an input or a read that the kernel has not built, is no finding."
        ))
    }
}

/// Returns the finding that one line of the replayer's report gives, or
/// `None` for a line that is not one: `[replay] <path>:<line>: <what> — fix:
/// <how>`.
#[must_use]
pub fn finding(line: &str) -> Option<Finding> {
    let rest = line.strip_prefix(&format!("[{LINT}] "))?;
    let (place, said) = rest.split_once(": ")?;
    let (path, number) = place.rsplit_once(':')?;
    let (what, fix) = said.split_once(" — fix: ")?;
    Some(Finding::new(LINT, path, number.parse().ok()?, what, fix))
}
