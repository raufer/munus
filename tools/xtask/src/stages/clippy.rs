// SPDX-License-Identifier: Apache-2.0
//! The lints of the compiler and of Clippy over every target of every crate,
//! with warnings denied, cargo's own warnings among them.
//!
//! `-D warnings` reaches the compiler and Clippy alone. A crate that forgets
//! `[lints] workspace = true` is caught by cargo's own warning, which
//! `CARGO_BUILD_WARNINGS=deny` turns into a failure.

use crate::context::Context;
use crate::finding::Outcome;
use crate::stage::{Decision, Kind, Stage};
use crate::stages::cargo_lints::cargo_findings;
use crate::stages::cargo_messages::{Levels, compiler_findings};
use crate::stages::{Tool, cargo_for, rust_decision};
use crate::system::System;

/// The compiler's and Clippy's lints.
#[derive(Clone, Copy, Debug)]
pub struct Clippy;

impl Stage for Clippy {
    fn name(&self) -> &'static str {
        "clippy"
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        rust_decision(context)
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let tool = Tool::new(
            "clippy",
            "Install Clippy with `rustup component add clippy`.",
        );
        let invocation = cargo_for(
            context,
            &["clippy"],
            "--workspace",
            &[
                "--all-targets",
                "--message-format",
                "json",
                "--",
                "-D",
                "warnings",
            ],
        )
        .with_env("CARGO_BUILD_WARNINGS", "deny");
        match tool.launch(system, &invocation) {
            Ok(output) => {
                let mut findings = compiler_findings(
                    &output.stdout,
                    &context.root,
                    Levels::ErrorsAndWarnings,
                    "rustc",
                );
                findings.extend(cargo_findings(&output.stderr, &context.root));
                tool.judge(&invocation, &output, findings)
            }
            Err(failed) => failed,
        }
    }
}
