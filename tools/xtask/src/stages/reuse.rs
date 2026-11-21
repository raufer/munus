// SPDX-License-Identifier: Apache-2.0
//! The licence check: `reuse lint`, at the version pinned in this crate's
//! manifest, run through `uvx` so that nothing is installed.
//!
//! It reads no build folder ([`covered`]). `reuse lint` reads every file
//! that git does not ignore, and every file at all outside git. So where the
//! build folder lies inside the tree and git does not leave it out, the
//! stage names the files itself, those a checkout would hold, and gives them
//! to `reuse lint-file`: in git, what git tracks or would track; outside git,
//! the tree less the build folder. The folders that the stage `site` writes
//! into the tree are left out as git leaves them out of a checkout, so that a
//! run outside git gives a checkout's verdict.

use std::path::Path;

use crate::changed::untracked;
use crate::context::Context;
use crate::doctor::package;
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure, relative};
use crate::stage::tool::{Tool, at_file};
use crate::stage::{Kind, Stage};
use crate::stages::site;
use crate::system::{Invocation, Output, System};

/// The licence check.
#[derive(Clone, Copy, Debug)]
pub struct Reuse;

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
        let mut args = vec!["--from", package.as_str(), "reuse"];
        let covered = covered(context, system);
        match &covered {
            Covered::Whole => args.extend(["lint", "--lines"]),
            Covered::Files(files) if files.is_empty() => return Outcome::default(),
            Covered::Files(files) => {
                args.extend(["lint-file", "--lines"]);
                args.extend(files.iter().map(String::as_str));
            }
        }
        let invocation = Invocation::new("uvx", &args, &context.root);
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

/// Names what `reuse` is given to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Covered {
    /// The whole tree, which `reuse lint` walks itself: the build folder lies
    /// outside the tree, or git leaves it out.
    Whole,
    /// These files, from the root, for `reuse lint-file`: the build folder
    /// lies inside the tree, and nothing else would leave it out.
    Files(Vec<String>),
}

/// Returns what `reuse` is to read so that it reads no build folder: the
/// whole tree when the build folder lies outside it or git ignores it, and
/// else the files a checkout would hold, less the build folder.
#[must_use]
pub fn covered(context: &Context, system: &dyn System) -> Covered {
    let Ok(inside) = context.target.strip_prefix(&context.root) else {
        return Covered::Whole;
    };
    let build = format!("{}/", inside.to_string_lossy().replace('\\', "/"));
    let asked = system.run(&git(context, &["check-ignore", "-q", &build]));
    match asked.ok().and_then(|output| output.code) {
        Some(0) => Covered::Whole,
        Some(1) => Covered::Files(
            tracked(context, system)
                .unwrap_or_else(|| walked(context, system))
                .into_iter()
                .filter(|path| kept(path, &build))
                .collect(),
        ),
        Some(_) | None => Covered::Files(
            walked(context, system)
                .into_iter()
                .filter(|path| kept(path, &build))
                .collect(),
        ),
    }
}

/// Whether a path is one `reuse` reads: under neither the build folder, nor
/// a folder that the stage `site` writes, nor git's own.
fn kept(path: &str, build: &str) -> bool {
    !path.starts_with(build)
        && !site::WRITTEN.iter().any(|folder| path.starts_with(folder))
        && !path.split('/').any(|part| part == ".git")
}

/// Every file that git tracks or would track and that is on disk, from the
/// root; `None` when git cannot say.
fn tracked(context: &Context, system: &dyn System) -> Option<Vec<String>> {
    let listed = |extra: &[&str]| {
        let mut args = vec!["ls-files", "-z"];
        args.extend_from_slice(extra);
        system
            .run(&git(context, &args))
            .ok()
            .filter(Output::succeeded)
            .map(|output| untracked(&output.stdout))
    };
    let all = listed(&["--cached", "--others", "--exclude-standard"])?;
    let deleted = listed(&["--deleted"])?;
    let mut files: Vec<String> = all
        .into_iter()
        .filter(|file| !deleted.iter().any(|gone| gone.path == file.path))
        .map(|file| file.path)
        .collect();
    files.sort();
    files.dedup();
    Some(files)
}

/// Every file under the root, from the root, found by walking it; a folder
/// with nothing in it is listed as itself, which `reuse` reads as no file.
fn walked(context: &Context, system: &dyn System) -> Vec<String> {
    let mut files = Vec::new();
    let mut pending = vec![context.root.clone()];
    while let Some(folder) = pending.pop() {
        for entry in system.list(&folder) {
            let path = relative(&entry.to_string_lossy(), &context.root);
            if path.split('/').any(|part| part == ".git") {
                continue;
            }
            if system.list(&entry).is_empty() {
                files.push(path);
            } else {
                pending.push(entry);
            }
        }
    }
    files.sort();
    files
}

/// Returns an invocation of git at the root.
fn git(context: &Context, args: &[&str]) -> Invocation {
    Invocation::new("git", args, &context.root)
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
                Staged::Reuse,
                &relative(path, root),
                &format!("`reuse lint` reports: {reason}"),
                fix,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{COPYRIGHT_FIX, LICENCE_FIX, findings, kept, package};
    use std::path::Path;

    /// Each line of `reuse lint`'s report is a finding.
    ///
    /// Scenario: what `reuse lint` printed of two files under the root: a
    /// model's source with no licence identifier, and a page with no copyright
    /// notice.
    ///
    /// Expected behavior:
    /// - the findings are, in order, each asserted whole: `[reuse]` at line 1
    ///   of `models/a.py`, saying that `reuse lint` reports no license
    ///   identifier, with the fix of a licence; and `[reuse]` at line 1 of
    ///   `x.md`, saying that it reports no copyright notice, with the fix of a
    ///   copyright;
    /// - the fix of a licence names the SPDX line of `Apache-2.0`.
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

    /// The package that runs `reuse` names its pinned version.
    ///
    /// Scenario: the pin 6.3.0 of `reuse`.
    ///
    /// Expected behavior:
    /// - the package is `reuse[charset-normalizer]==6.3.0`.
    #[test]
    fn the_package_names_the_pinned_version() {
        assert_eq!(package("6.3.0"), "reuse[charset-normalizer]==6.3.0");
    }

    /// A path under the build folder, the site's output or git's own folder is
    /// not read, and any other is.
    ///
    /// Scenario: the build folder `target/`, and paths under it, under the
    /// site's packages and its build cache, and under a folder of git's own;
    /// then a source of the wire, a page whose name begins with `target`, and
    /// the site's manifest.
    ///
    /// Expected behavior:
    /// - none of the first four is read;
    /// - the last three are each read.
    #[test]
    fn a_path_under_the_build_folder_the_site_s_output_or_git_s_own_is_not_read() {
        for path in [
            "target/debug/a.d",
            "site/node_modules/x/index.js",
            "site/.docusaurus/a.json",
            "crates/.git/HEAD",
        ] {
            assert!(!kept(path, "target/"), "{path}");
        }
        for path in ["crates/wire/src/lib.rs", "targets.md", "site/package.json"] {
            assert!(kept(path, "target/"), "{path}");
        }
    }
}
