// SPDX-License-Identifier: Apache-2.0
//! The licence check: `reuse lint`, at the version pinned in this crate's
//! manifest, run through `uvx` so that nothing is installed. The folders that
//! the stage `site` writes into the tree are left out, as git leaves them out
//! of a checkout, so that a run outside git gives a checkout's verdict.

use std::path::Path;

use crate::context::Context;
use crate::finding::{Finding, Outcome, ToolFailure, relative};
use crate::stage::{Kind, Stage};
use crate::stages::{Tool, at_file, site};
use crate::system::{Invocation, System};

/// The licence check.
#[derive(Clone, Copy, Debug)]
pub struct Reuse;

/// Returns the package that `uvx` runs `reuse` from, at `version`. The extra
/// spares the tool the system library `libmagic`, which it asks for otherwise.
#[must_use]
pub fn package(version: &str) -> String {
    format!("reuse[charset-normalizer]=={version}")
}

impl Stage for Reuse {
    fn name(&self) -> &'static str {
        "reuse"
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let Some(version) = context.pin("reuse") else {
            return Outcome::failed(ToolFailure::new(
                "reuse",
                "The tool `reuse` has no pin, so its version is unknown.",
                &format!(
                    "Add `reuse = \"<version>\"` under `[package.metadata.pins]` in `{}`.",
                    context.manifest()
                ),
            ));
        };
        let uv = context.pin("uv").unwrap_or("its pinned version");
        let starter = Tool::new(
            "uv",
            &format!("Install `uv` {uv}, which brings `uvx`, and put it on `PATH`."),
        );
        let package = package(version);
        let invocation = Invocation::new(
            "uvx",
            &["--from", &package, "reuse", "lint", "--lines"],
            &context.root,
        );
        let output = match starter.launch(system, &invocation) {
            Ok(output) => output,
            Err(failed) => return failed,
        };
        let all = findings(&output.stdout, &context.root);
        let reported = all.len();
        let ours: Vec<Finding> = all.into_iter().filter(|found| !written(found)).collect();
        if ours.is_empty() && reported > 0 {
            return Outcome::default();
        }
        Tool::new("reuse", "").judge(&invocation, &output, ours)
    }
}

/// Whether a finding is about a file that the stage `site` wrote into the
/// tree, which is none of ours: git's ignore rules keep it out of `reuse lint`
/// in a checkout, and nothing does outside one.
fn written(found: &Finding) -> bool {
    site::WRITTEN
        .iter()
        .any(|folder| found.path.starts_with(folder))
}

/// The fix for a file with no licence. The tag is written in two parts, as
/// `reuse` reads the whole tag anywhere in a file as that file's own licence.
const LICENCE_FIX: &str = concat!(
    "Put `SPDX-",
    "License-Identifier: Apache-2.0` in a comment on the file's first line, or license the file in `REUSE.toml`."
);

/// The fix for a file with no copyright, its tag split for the same reason.
const COPYRIGHT_FIX: &str = concat!(
    "Cover the file in `REUSE.toml`, which gives every path its `SPDX-",
    "FileCopyrightText`."
);

/// Returns a finding for each line of `reuse lint --lines`: `path: reason`.
#[must_use]
pub fn findings(stdout: &str, root: &Path) -> Vec<Finding> {
    stdout
        .lines()
        .filter_map(|line| line.split_once(": "))
        .map(|(path, reason)| {
            let fix = if reason.contains("license") {
                LICENCE_FIX
            } else if reason.contains("copyright") {
                COPYRIGHT_FIX
            } else {
                "Run `reuse lint` to read its whole report, and follow its advice."
            };
            at_file(
                "reuse",
                &relative(path, root),
                &format!("`reuse lint` reports: {reason}"),
                fix,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{COPYRIGHT_FIX, LICENCE_FIX, findings, package};
    use std::path::Path;

    #[test]
    fn each_line_of_the_report_is_a_finding() {
        let stdout = "/r/models/a.py: no license identifier\n/r/x.md: no copyright notice\n";

        let lines: Vec<String> = findings(stdout, Path::new("/r"))
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            lines,
            [
                format!(
                    "[reuse] models/a.py:1: `reuse lint` reports: no license identifier. — fix: {LICENCE_FIX}"
                ),
                format!(
                    "[reuse] x.md:1: `reuse lint` reports: no copyright notice. — fix: {COPYRIGHT_FIX}"
                ),
            ]
        );
        assert!(LICENCE_FIX.contains(concat!("`SPDX-", "License-Identifier: Apache-2.0`")));
    }

    #[test]
    fn the_package_names_the_pinned_version() {
        assert_eq!(package("6.3.0"), "reuse[charset-normalizer]==6.3.0");
    }
}
