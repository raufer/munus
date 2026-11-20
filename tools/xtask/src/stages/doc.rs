// SPDX-License-Identifier: Apache-2.0
//! The documentation, built as a check: `cargo doc` over the workspace's own
//! crates, with rustdoc's warnings denied.

use crate::context::Context;
use crate::finding::Outcome;
use crate::stage::cargo_lints;
use crate::stage::cargo_messages::{Levels, compiler_findings};
use crate::stage::tool::{CARGO_INSTALL, Tool, rust_decision};
use crate::stage::{Decision, Kind, Stage};
use crate::stages::cargo_for;
use crate::system::System;

/// The documentation build.
#[derive(Clone, Copy, Debug)]
pub struct Doc;

impl Stage for Doc {
    fn name(&self) -> &'static str {
        "rustdoc"
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        rust_decision(context)
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let tool = Tool::new("cargo", CARGO_INSTALL);
        let invocation = cargo_for(
            context,
            &["doc"],
            "--workspace",
            &["--no-deps", "--message-format", "json"],
        )
        .with_env("RUSTDOCFLAGS", "-D warnings");
        match tool.launch(system, &invocation) {
            Ok(output) => {
                // A message with no code is the compiler's, such as a syntax
                // error that `clippy` reports too: one id prints it once.
                let mut findings =
                    compiler_findings(&output.stdout, &context.root, Levels::Errors, "rustc");
                // A lint of cargo's own that stops the build is `clippy`'s
                // finding too, and the run prints it once.
                findings.extend(cargo_lints::cargo_findings(&output.stderr, &context.root));
                tool.judge(&invocation, &output, findings)
            }
            Err(failed) => failed,
        }
    }
}
