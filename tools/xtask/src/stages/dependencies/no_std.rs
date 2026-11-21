// SPDX-License-Identifier: Apache-2.0
//! The kernel built for `wasm32v1-none`, a target that has no `std`: the half of `MAP-004`
//! that no manifest shows. The map lint holds that the kernel declares no dependency; this
//! build holds that it uses no `std`, in itself or through a dependency, which a build for the
//! machine it runs on lets through (`extern crate std;` under `#![no_std]` compiles there).
//!
//! It runs `cargo build -p munus-kernel --lib --target wasm32v1-none` when the change affects the
//! kernel or the workspace's build, and its errors are findings under the compiler's own
//! codes. The target it builds for must be named by `targets` of `rust-toolchain.toml`, so
//! that rustup installs it with the toolchain: a file that does not name it is a finding of
//! `PIN-001`, of this stage and of `cargo xtask doctor` alike. A target that is not installed
//! is no fault of the change: it is cargo's failure, with the command that installs it, which
//! `doctor` names too.

use std::path::Path;

use serde_json::Value;

use crate::affected::{self, Scope};
use crate::context::Context;
use crate::doctor::TOOLCHAIN;
use crate::doctor::toolchain::{KERNEL, TARGET, unnamed};
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::stage::cargo_messages::{Levels, compiler_findings};
use crate::stage::tool::{CARGO_INSTALL, Tool, cargo};
use crate::stage::{Decision, Kind, Stage};
use crate::system::System;

/// The compiler's code for a crate it cannot find, which a use of `std` meets on the target.
const MISSING_CRATE: &str = "E0463";

/// What the compiler notes when the target's own crates are not installed.
const NOT_INSTALLED: &str = "target may not be installed";

/// The kernel's build for a target with no `std`.
#[derive(Clone, Copy, Debug)]
pub struct NoStd;

impl Stage for NoStd {
    fn name(&self) -> &'static str {
        TARGET
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        match affected::scope(context) {
            Scope::Workspace => Decision::Run,
            Scope::Crates(crates) if crates.iter().any(|affected| affected.package == KERNEL) => {
                Decision::Run
            }
            Scope::Nothing | Scope::Crates(_) => Decision::Skip(context.change.untouched(
                &format!("nothing of `{KERNEL}` and no file of the workspace's build"),
            )),
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        // A file that cannot be read names no target, which is the finding.
        let toolchain = system
            .read(&context.root.join(TOOLCHAIN))
            .unwrap_or_default();
        let unnamed: Vec<Finding> = unnamed(&toolchain).into_iter().collect();
        let tool = Tool::new("cargo", CARGO_INSTALL);
        let invocation = cargo(
            context,
            &[
                "build",
                "-p",
                KERNEL,
                "--lib",
                "--target",
                TARGET,
                "--message-format",
                "json",
            ],
        );
        let output = match tool.launch(system, &invocation) {
            Ok(output) => output,
            Err(failed) => return failed,
        };
        if not_installed(&output.stdout) {
            let mut outcome = Outcome::failed(ToolFailure::new(
                "cargo",
                &format!(
                    "The target `{TARGET}` is not installed for the compiler in use, so `{KERNEL}` cannot be built for it."
                ),
                &format!(
                    "Install it with `rustup target add {TARGET}`, as `targets` of `rust-toolchain.toml` names it; `cargo xtask doctor` checks it."
                ),
            ));
            outcome.findings.extend(unnamed);
            return outcome;
        }
        let manifest = context
            .packages
            .iter()
            .find(|package| package.name == KERNEL)
            .map_or("Cargo.toml", |package| package.manifest.as_str());
        let findings = compiler_findings(&output.stdout, &context.root, Levels::Errors, "rustc")
            .into_iter()
            .map(|finding| placed(finding, &output.stdout, manifest))
            .chain(unnamed)
            .collect();
        tool.judge(&invocation, &output, findings)
    }
}

/// Places a finding where the change would mend it. An error in a dependency, outside the
/// repository, falls on the first line of the kernel's manifest, `manifest`, naming the
/// dependency from the build's messages; a crate the build cannot find is `std`, or a crate
/// that needs it. Either says why the kernel has none. Any other error is the compiler's as
/// `clippy` reports it too, and keeps its own fix, so that the two print one line.
fn placed(finding: Finding, stdout: &str, manifest: &str) -> Finding {
    let fix = format!(
        "`{KERNEL}` builds for `{TARGET}`, which has no `std` (`MAP-004`): use `core` and `alloc` in its place, and take no dependency."
    );
    if Path::new(&finding.path).is_absolute() {
        let dependency = dependency(stdout, &finding.path).unwrap_or_else(|| "A crate".to_owned());
        let message = format!(
            "`{dependency}`, which `{KERNEL}` depends on, does not build for `{TARGET}`. {}",
            finding.message
        );
        Finding::new(finding.lint.clone(), manifest, 1, &message, &fix)
    } else if finding.lint.as_str() == MISSING_CRATE {
        Finding::new(
            finding.lint.clone(),
            &finding.path,
            finding.line,
            &finding.message,
            &fix,
        )
    } else {
        finding
    }
}

/// The package, as `<name>@<version>`, of the first message of the build whose span lies in
/// `file`.
fn dependency(stdout: &str, file: &str) -> Option<String> {
    stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|value| {
            value
                .pointer("/message/spans")
                .and_then(Value::as_array)
                .is_some_and(|spans| {
                    spans
                        .iter()
                        .any(|span| span.get("file_name").and_then(Value::as_str) == Some(file))
                })
        })
        .and_then(|value| {
            let id = value.get("package_id")?.as_str()?;
            id.rsplit_once('#').map(|(_, package)| package.to_owned())
        })
}

/// Whether the build's messages say that the target is not installed.
fn not_installed(stdout: &str) -> bool {
    stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|value| value.pointer("/message/children")?.as_array().cloned())
        .flatten()
        .filter_map(|child| child.get("message")?.as_str().map(str::to_owned))
        .any(|message| message.contains(NOT_INSTALLED))
}

#[cfg(test)]
mod tests {
    use super::{Finding, not_installed, placed};
    use crate::finding::Code;

    const MEMCHR: &str = r#"{"reason":"compiler-message","package_id":"registry+https://github.com/rust-lang/crates.io-index#memchr@2.8.3","message":{"spans":[{"file_name":"/home/registry/memchr-2.8.3/src/lib.rs"}]}}"#;

    /// A crate that the kernel's build cannot find says why the kernel has no
    /// `std`.
    ///
    /// Scenario: two findings of the kernel's build for its target, each in its
    /// own source: `E0463`, that the crate `std` cannot be found, at line 18;
    /// and `E0425`, a value that cannot be found, at line 3.
    ///
    /// Expected behavior:
    /// - the finding of `E0463` stays at line 18 of `k/src/lib.rs`;
    /// - its fix says the kernel has no `std`, naming `MAP-004`;
    /// - the finding of `E0425` keeps its own fix.
    #[test]
    fn a_crate_the_build_cannot_find_says_why_the_kernel_has_no_std() {
        let found = placed(
            Finding::new(
                Code::foreign("E0463"),
                "k/src/lib.rs",
                18,
                "can't find crate for `std`",
                "read `rustc --explain E0463`",
            ),
            "",
            "k/Cargo.toml",
        );
        let other = placed(
            Finding::new(
                Code::foreign("E0425"),
                "k/src/lib.rs",
                3,
                "cannot find value",
                "x",
            ),
            "",
            "k/Cargo.toml",
        );

        assert_eq!((found.path.as_str(), found.line), ("k/src/lib.rs", 18));
        assert!(
            found.fix.contains("which has no `std` (`MAP-004`)"),
            "{found:?}"
        );
        assert_eq!(other.fix, "X.");
    }

    /// A finding in a dependency of the kernel falls on the kernel's manifest,
    /// and names the dependency.
    ///
    /// Scenario: a finding of `E0463` at line 198 of a source of `memchr` 2.8.3
    /// in the registry, which the compiler's message attributes to that
    /// package.
    ///
    /// Expected behavior:
    /// - it falls at line 1 of the kernel's manifest;
    /// - its message is
    ///   `` `memchr@2.8.3`, which `munus-kernel` depends on, does not build for `wasm32v1-none`. Can't find crate for `std`. ``.
    #[test]
    fn an_error_in_a_dependency_falls_on_the_kernel_s_manifest_and_names_it() {
        let found = placed(
            Finding::new(
                Code::foreign("E0463"),
                "/home/registry/memchr-2.8.3/src/lib.rs",
                198,
                "can't find crate for `std`",
                "read `rustc --explain E0463`",
            ),
            MEMCHR,
            "k/Cargo.toml",
        );

        assert_eq!((found.path.as_str(), found.line), ("k/Cargo.toml", 1));
        assert_eq!(
            found.message,
            "`memchr@2.8.3`, which `munus-kernel` depends on, does not build for `wasm32v1-none`. Can't find crate for `std`."
        );
    }

    /// A note that the target may not be installed is read from any of the
    /// compiler's messages.
    ///
    /// Scenario: a message whose note says that `wasm32v1-none` may not be
    /// installed; a message whose note says that the target may not support the
    /// standard library; and a line that is not JSON.
    ///
    /// Expected behavior:
    /// - the first says the target may not be installed;
    /// - neither the second nor the line that is not JSON does.
    #[test]
    fn a_note_that_the_target_may_not_be_installed_is_read_from_any_message() {
        let missing = r#"{"reason":"compiler-message","message":{"children":[{"message":"the `wasm32v1-none` target may not be installed"}]}}"#;
        let std = r#"{"reason":"compiler-message","message":{"children":[{"message":"the `wasm32v1-none` target may not support the standard library"}]}}"#;

        assert!(not_installed(missing));
        assert!(!not_installed(std));
        assert!(!not_installed("not json"));
    }
}
