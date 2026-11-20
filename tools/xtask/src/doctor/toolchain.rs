// SPDX-License-Identifier: Apache-2.0
//! The targets that `targets` of `rust-toolchain.toml` pins beside the
//! compiler: what it names, the one target the kernel builds for, which it
//! must name, and whether the compiler in use has each installed. The
//! stage that builds the kernel for that target and `cargo xtask doctor`
//! both read them here.

use std::path::Path;

use crate::context::Context;
use crate::doctor::{self, LINT, Pinned, TOOLCHAIN, TOOLCHAIN_TABLE};
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::system::{Invocation, RunError, System};

/// The crate that builds with no `std`.
pub const KERNEL: &str = "munus-kernel";

/// The target it builds for, which `targets` of the root `rust-toolchain.toml` names.
pub const TARGET: &str = "wasm32v1-none";

/// The key of the toolchain file that names the targets to install beside the host's.
const TARGETS: &str = "targets";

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

#[cfg(test)]
mod tests {
    use super::{targets, unnamed};

    /// The targets are the quoted names in the list of the toolchain's file.
    ///
    /// Scenario: a toolchain's file whose table `[toolchain]` lists the targets
    /// `wasm32v1-none` and `x`; a file whose table lists none; and a file whose
    /// list stands outside the table.
    ///
    /// Expected behavior:
    /// - the first file's targets are `wasm32v1-none` and `x`, in that order;
    /// - the file with no list has no target;
    /// - the file whose list is outside the table has no target.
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

    /// A toolchain's file that does not name the kernel's target is a finding
    /// at its list of targets, else at its table, else at line 1.
    ///
    /// Scenario: four toolchain's files: one that lists `wasm32v1-none`; one
    /// that lists only `x`, at line 3; one with no list, whose table opens at
    /// line 2 under a comment; and an empty file.
    ///
    /// Expected behavior:
    /// - the file that lists `wasm32v1-none` gives no finding;
    /// - the file that lists only `x` gives a finding at line 3;
    /// - the file with no list gives a finding at line 2;
    /// - the empty file gives a finding at line 1.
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
}
