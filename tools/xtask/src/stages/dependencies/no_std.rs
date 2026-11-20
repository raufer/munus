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
use crate::doctor::{self, LINT, Pinned, TOOLCHAIN, TOOLCHAIN_TABLE};
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::stage::{Decision, Kind, Stage};
use crate::stages::cargo_messages::{Levels, compiler_findings};
use crate::stages::{CARGO_INSTALL, Tool, cargo};
use crate::system::{Invocation, RunError, System};

/// The crate that builds with no `std`.
pub const KERNEL: &str = "munus-kernel";

/// The target it builds for, which `targets` of the root `rust-toolchain.toml` names.
pub const TARGET: &str = "wasm32v1-none";

/// The compiler's code for a crate it cannot find, which a use of `std` meets on the target.
const MISSING_CRATE: &str = "E0463";

/// The key of the toolchain file that names the targets to install beside the host's.
const TARGETS: &str = "targets";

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

/// Returns the targets that `targets` under `[toolchain]` names in `toolchain`,
/// the text of `rust-toolchain.toml`: each quoted name of a list on one line.
#[must_use]
pub fn targets(toolchain: &str) -> Vec<String> {
    doctor::entry(toolchain, TOOLCHAIN_TABLE, TARGETS).map_or_else(Vec::new, |(_, value)| {
        value
            .split('"')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect()
    })
}

/// The finding of a `toolchain`, the text of `rust-toolchain.toml`, whose
/// `targets` does not name the target this stage builds for: rustup then
/// installs none, and a machine without it meets the compiler's own message.
/// It falls on the line of `targets`, or of `[toolchain]` where there is none.
#[must_use]
pub fn unnamed(toolchain: &str) -> Option<Finding> {
    if targets(toolchain).iter().any(|target| target == TARGET) {
        return None;
    }
    Some(Finding::new(
        LINT,
        TOOLCHAIN,
        doctor::line_of(toolchain, TOOLCHAIN_TABLE, Some(TARGETS)),
        &format!(
            "`{TARGETS}` of `{TOOLCHAIN}` does not name `{TARGET}`, which the stage `{TARGET}` builds `{KERNEL}` for, so rustup does not install it with the toolchain."
        ),
        &format!(
            "Add `{TARGETS} = [\"{TARGET}\"]` under `{TOOLCHAIN_TABLE}` in `{TOOLCHAIN}`, or add `\"{TARGET}\"` to the list that `{TARGETS}` holds."
        ),
    ))
}

/// For `cargo xtask doctor`: whether the compiler in use has `target`
/// installed, the folder of the target's own crates, as `rustc` names it,
/// holding something. A target that is not is a finding of `PIN-001` at
/// `targets` of `toolchain`, the text of `rust-toolchain.toml`.
#[must_use]
pub fn installed(target: &str, context: &Context, system: &dyn System, toolchain: &str) -> Outcome {
    let rustc = system.var("RUSTC").unwrap_or_else(|| "rustc".to_owned());
    let invocation = Invocation::new(
        &rustc,
        &["--print", "target-libdir", "--target", target],
        &context.root,
    );
    let install = format!("Install it with `rustup target add {target}`.");
    let output = match system.run(&invocation) {
        Ok(output) if output.succeeded() => output,
        Ok(output) => {
            let message = format!(
                "`{}` named no folder. It printed: {}",
                invocation.shown(),
                output.last_words()
            );
            return Outcome::failed(ToolFailure::new(&rustc, &message, &install));
        }
        Err(RunError::NotFound | RunError::Refused(_)) => {
            let message = format!("The program `{rustc}` could not start.");
            let pin = doctor::channel(toolchain).unwrap_or_default();
            return Outcome::failed(ToolFailure::new(
                &rustc,
                &message,
                &Pinned::Rustc.install(&pin),
            ));
        }
    };
    if !system.list(Path::new(output.stdout.trim())).is_empty() {
        return Outcome::default();
    }
    Outcome::found(vec![Finding::new(
        LINT,
        TOOLCHAIN,
        doctor::line_of(toolchain, TOOLCHAIN_TABLE, Some(TARGETS)),
        &format!(
            "The target `{target}` that `{TARGETS}` names is not installed for the compiler in use: `{}` names a folder that holds nothing.",
            invocation.shown()
        ),
        &format!(
            "{install} Or remove it from `{TARGETS}` in `{TOOLCHAIN}` in the change that stops building for it."
        ),
    )])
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
        Finding::new(&finding.lint, manifest, 1, &message, &fix)
    } else if finding.lint == MISSING_CRATE {
        Finding::new(
            &finding.lint,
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
    use super::{Finding, not_installed, placed, targets, unnamed};

    const MEMCHR: &str = r#"{"reason":"compiler-message","package_id":"registry+https://github.com/rust-lang/crates.io-index#memchr@2.8.3","message":{"spans":[{"file_name":"/home/registry/memchr-2.8.3/src/lib.rs"}]}}"#;

    #[test]
    fn the_targets_are_the_quoted_names_of_the_toolchain_file_s_list() {
        let text = "[toolchain]\nchannel = \"1.100.0\"\ntargets = [\"wasm32v1-none\", \"x\"]\n";

        assert_eq!(targets(text), ["wasm32v1-none", "x"]);
        assert_eq!(
            targets("[toolchain]\nchannel = \"1.100.0\"\n"),
            Vec::<String>::new()
        );
        assert_eq!(targets("targets = [\"y\"]\n"), Vec::<String>::new());
    }

    #[test]
    fn a_toolchain_file_that_does_not_name_the_target_is_a_finding_at_its_list_or_its_table() {
        let named = "[toolchain]\nchannel = \"1.100.0\"\ntargets = [\"wasm32v1-none\"]\n";
        let other = "[toolchain]\nchannel = \"1.100.0\"\ntargets = [\"x\"]\n";
        let none = "# a comment\n[toolchain]\nchannel = \"1.100.0\"\n";

        assert_eq!(unnamed(named), None);
        assert_eq!(unnamed(other).map(|found| found.line), Some(3));
        assert_eq!(unnamed(none).map(|found| found.line), Some(2));
        assert_eq!(unnamed("").map(|found| found.line), Some(1));
    }

    #[test]
    fn a_crate_the_build_cannot_find_says_why_the_kernel_has_no_std() {
        let found = placed(
            Finding::new(
                "E0463",
                "k/src/lib.rs",
                18,
                "can't find crate for `std`",
                "read `rustc --explain E0463`",
            ),
            "",
            "k/Cargo.toml",
        );
        let other = placed(
            Finding::new("E0425", "k/src/lib.rs", 3, "cannot find value", "x"),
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

    #[test]
    fn an_error_in_a_dependency_falls_on_the_kernel_s_manifest_and_names_it() {
        let found = placed(
            Finding::new(
                "E0463",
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

    #[test]
    fn a_note_that_the_target_may_not_be_installed_is_read_from_any_message() {
        let missing = r#"{"reason":"compiler-message","message":{"children":[{"message":"the `wasm32v1-none` target may not be installed"}]}}"#;
        let std = r#"{"reason":"compiler-message","message":{"children":[{"message":"the `wasm32v1-none` target may not support the standard library"}]}}"#;

        assert!(not_installed(missing));
        assert!(!not_installed(std));
        assert!(!not_installed("not json"));
    }
}
