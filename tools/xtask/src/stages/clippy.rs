// SPDX-License-Identifier: Apache-2.0
//! The lints of the compiler and of Clippy over every target of every crate,
//! with warnings denied, cargo's own warnings among them.
//!
//! `-D warnings` reaches the compiler and Clippy alone. A crate that forgets
//! `[lints] workspace = true` is caught by cargo's own warning, which
//! `CARGO_BUILD_WARNINGS=deny` turns into a failure.
//!
//! Clippy starts without `--locked`, as every command whose words hold `--`
//! does (`stage::tool::cargo`). The early assertion covers it: `verify`
//! asserted the lockfile before any stage started (`doctor::lockfile`), so
//! it meets a fitting one and writes nothing.
//!
//! Clippy reads the `clippy.toml` nearest each crate, and one below the root
//! would replace the root's. `CLIPPY_CONF_DIR` names the root, so that every
//! crate is judged by the root's configuration, and a configuration below it
//! is refused ([`crate::stages::nested`]).

use crate::context::Context;
use crate::finding::Outcome;
use crate::finding::lints::Staged;
use crate::stage::cargo_lints::cargo_findings;
use crate::stage::cargo_messages::{Levels, compiler_findings};
use crate::stage::tool::{Tool, rust_decision};
use crate::stage::{Decision, Kind, Stage};
use crate::stages::{cargo_for, nested};

/// The names of Clippy's configuration, which `verify` reads at the root
/// alone.
pub const CONFIGURATIONS: [&str; 2] = ["clippy.toml", ".clippy.toml"];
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
        .with_env("CARGO_BUILD_WARNINGS", "deny")
        .with_env("CLIPPY_CONF_DIR", &context.root.to_string_lossy());
        let mut outcome = Outcome::found(nested(context, system, Staged::Clippy, &CONFIGURATIONS));
        outcome.absorb(match tool.launch(system, &invocation) {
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
        });
        outcome
    }
}
