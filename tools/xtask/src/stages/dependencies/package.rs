// SPDX-License-Identifier: Apache-2.0
//! The published crates as a registry will take them: a dry run of
//! publishing, `cargo package --offline` on every member that may be
//! published, at once, so that Cargo packages each in the order of their
//! dependencies and builds each from its package against the packages
//! before it, from a registry of its own under the target directory, with
//! no network. A member with `publish = false` is left out.
//!
//! A crate that does not package is a finding under the stage's name,
//! `package`, at its manifest, with Cargo's error. So is a published crate
//! that does not state its description, licence, repository or readme; one
//! whose package, as `cargo package --list` gives it, holds no `LICENSE` or
//! no `NOTICE`; and a member outside `crates/`, a tool, that does not state
//! `publish = false`, since a tool is never published. A lint of cargo's own
//! that stops the packaging is not, since it names a line of the packaged
//! copy of a manifest: the stages that build give it at its line in the tree.

use crate::context::{Context, Package as ContextPackage};
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::r#gen::copies::LICENCE_FILES;
use crate::stage::cargo_lints::cargo_findings;
use crate::stage::tool::{CARGO_INSTALL, Tool, at_file, cargo, rust_decision};
use crate::stage::{Decision, Kind, Stage};
use crate::system::System;

/// The id of every finding of the stage.
pub const LINT: Staged = Staged::Package;

/// The folder of the crates that may be published; a member outside it is a
/// tool.
const CRATES: &str = "crates/";

/// The published crates as a registry will take them.
#[derive(Clone, Copy, Debug)]
pub struct Package;

impl Stage for Package {
    fn name(&self) -> &'static str {
        LINT.id()
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        rust_decision(context)
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let (published, tools): (Vec<&ContextPackage>, Vec<&ContextPackage>) = context
            .packages
            .iter()
            .filter(|member| member.published.is_some())
            .partition(|member| member.manifest.starts_with(CRATES));
        let mut findings: Vec<Finding> =
            tools.iter().map(|member| published_tool(member)).collect();
        if published.is_empty() {
            return Outcome::found(findings);
        }
        findings.extend(published.iter().flat_map(|member| unstated(member)));
        let mut args = vec!["package"];
        for member in &published {
            args.extend(["-p", member.name.as_str()]);
        }
        args.extend(["--offline", "--allow-dirty"]);
        let tool = Tool::new("cargo", CARGO_INSTALL);
        let invocation = cargo(context, &args);
        let output = match tool.launch(system, &invocation) {
            Ok(output) => output,
            Err(failed) => return failed,
        };
        if !output.succeeded() {
            if !cargo_findings(&output.stderr, &context.root).is_empty() {
                // A lint of cargo's own stopped the packaging. It names a line
                // of the packaged copy of the manifest, and the stages that
                // build give it at its line in the tree, so it is theirs.
                return Outcome::found(findings);
            }
            if let Some(failed) = unresolved(&output.stderr, &invocation.shown()) {
                // A crate that the lockfile names is not on the machine,
                // which no change can mend: the stage did not judge.
                let mut outcome = Outcome::found(findings);
                outcome.failures.push(failed);
                return outcome;
            }
            findings.extend(refused(&output.stderr, &published, &invocation.shown()));
            return tool.judge(&invocation, &output, findings);
        }
        for member in &published {
            let listing = cargo(
                context,
                &[
                    "package",
                    "-p",
                    &member.name,
                    "--list",
                    "--offline",
                    "--allow-dirty",
                ],
            );
            match tool.launch(system, &listing) {
                Ok(listed) if listed.succeeded() => {
                    findings.extend(unlicensed(member, &listed.stdout));
                }
                Ok(listed) => return tool.judge(&listing, &listed, findings),
                Err(failed) => return failed,
            }
        }
        Outcome::found(findings)
    }
}

/// The finding of a member outside `crates/` that may be published.
fn published_tool(member: &ContextPackage) -> Finding {
    at_file(
        LINT,
        &member.manifest,
        &format!(
            "`{}` is a member outside `crates/`, and a member outside `crates/` states `publish = false`: a tool is never published",
            member.name
        ),
        &format!(
            "Add `publish = false` to `[package]` of `{}`.",
            member.manifest
        ),
    )
}

/// The finding of each of the licence's files that a published crate's
/// package, as `cargo package --list` printed it in `listed`, does not hold.
#[must_use]
pub fn unlicensed(member: &ContextPackage, listed: &str) -> Vec<Finding> {
    LICENCE_FILES
        .into_iter()
        .filter(|name| !listed.lines().any(|line| line.trim() == *name))
        .map(|name| {
            at_file(
                LINT,
                &member.manifest,
                &format!("The package of `{}` holds no `{name}`, so the licence does not travel with it", member.name),
                &format!("Run `cargo xtask gen`, which copies the root's `{name}` into the crate's folder, and name `{name}` in `include` of `{}`.", member.manifest),
            )
        })
        .collect()
}

/// The finding of each thing a registry asks that a published crate does not
/// state.
fn unstated(member: &ContextPackage) -> Vec<Finding> {
    member
        .published
        .iter()
        .flatten()
        .map(|key| {
            at_file(
                LINT,
                &member.manifest,
                &format!("The published crate `{}` states no `{key}`, which a registry shows of it", member.name),
                &format!("Give `{key}` in `[package]` of `{}`; a key the workspace states is inherited with `{key}.workspace = true`.", member.manifest),
            )
        })
        .collect()
}

/// What Cargo says when it resolves offline and lacks a crate: its note under
/// a requirement that nothing on the machine meets, and its refusal to
/// download.
const OFFLINE: [&str; 2] = ["note: offline mode", "--offline was specified"];

/// Returns Cargo's failure where a run of `command` did not package because
/// it could not resolve the workspace's dependencies offline: a crate that
/// `Cargo.lock` names is not on the machine, which is a failed tool and
/// never a finding of the change. `None` for any other refusal.
#[must_use]
pub fn unresolved(stderr: &str, command: &str) -> Option<ToolFailure> {
    let offline = stderr
        .lines()
        .any(|line| OFFLINE.iter().any(|said| line.contains(said)));
    if !offline {
        return None;
    }
    let error = stderr
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("error"))
        .unwrap_or_default();
    Some(ToolFailure::new(
        "cargo",
        &format!(
            "`cargo package` could not resolve the workspace's dependencies offline, so a crate that `Cargo.lock` names is not on this machine. It printed: {error}"
        ),
        &format!("Run `cargo fetch --locked` with the network, then `{command}` again"),
    ))
}

/// Returns the finding of a run of `command` that did not package: Cargo's
/// first error, with the cause it gives, at the manifest of the crate that
/// the error names, else of the crate it was packaging or verifying when it
/// stopped.
#[must_use]
pub fn refused(stderr: &str, published: &[&ContextPackage], command: &str) -> Vec<Finding> {
    let lines: Vec<&str> = stderr.lines().map(str::trim).collect();
    let Some(at) = lines.iter().position(|line| line.starts_with("error")) else {
        return Vec::new();
    };
    let error = lines.get(at).copied().unwrap_or_default();
    let cause: Vec<&str> = lines
        .iter()
        .skip(at + 1)
        .skip_while(|line| line.is_empty() || **line == "Caused by:")
        .take_while(|line| !line.is_empty() && !line.starts_with("Note:"))
        .copied()
        .collect();
    let last = lines.iter().take(at).rev().find_map(|line| {
        let rest = line
            .strip_prefix("Verifying ")
            .or_else(|| line.strip_prefix("Packaging "))?;
        rest.split(' ').next()
    });
    let named = published
        .iter()
        .find(|member| error.contains(&format!("{}`", member.manifest)))
        .or_else(|| last.and_then(|name| published.iter().find(|member| member.name == name)))
        .copied();
    let said = error.trim_start_matches("error:").trim();
    let message = if cause.is_empty() {
        said.to_owned()
    } else {
        format!("{said}: {}", cause.join(" "))
    };
    vec![at_file(
        LINT,
        named.map_or("Cargo.toml", |member| member.manifest.as_str()),
        &format!(
            "`cargo package` refused `{}`: {message}",
            named.map_or("the workspace", |member| member.name.as_str())
        ),
        &format!("Run `{command}` to read Cargo's whole message, and correct what it names."),
    )]
}

#[cfg(test)]
mod tests {
    use super::{published_tool, refused, unlicensed, unresolved, unstated};
    use crate::context::Package;

    fn wire(missing: &[&'static str]) -> Package {
        Package {
            name: "munus-wire".to_owned(),
            manifest: "crates/wire/Cargo.toml".to_owned(),
            published: Some(missing.to_vec()),
        }
    }

    /// A crate that may be published and states no `readme` is a finding at its
    /// manifest.
    ///
    /// Scenario: the crate `munus-wire`, which may be published, and lacks only
    /// `readme` of what a registry shows.
    ///
    /// Expected behavior:
    /// - it gives one finding;
    /// - the finding opens with
    ///   ``[package] crates/wire/Cargo.toml:1: The published crate `munus-wire` states no `readme` ``.
    #[test]
    fn a_published_crate_that_states_no_readme_is_a_finding_at_its_manifest() {
        let lines: Vec<String> = unstated(&wire(&["readme"]))
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with("[package] crates/wire/Cargo.toml:1: The published crate `munus-wire` states no `readme`"));
    }

    /// A refusal of `cargo package` falls on the crate that cargo names, or
    /// else on the one it was verifying.
    ///
    /// Scenario: the crate `munus-wire`; once, cargo packages and verifies it
    /// and then cannot read a schema; once, cargo packages `munus-cli` and then
    /// cannot verify the manifest of `munus-wire`, because a dependency does
    /// not specify a version.
    ///
    /// Expected behavior:
    /// - the first refusal gives one finding, on the manifest of `munus-wire`,
    ///   whose message says that `cargo package` refused `munus-wire` because
    ///   it could not read the file;
    /// - the second refusal's finding is on the manifest of `munus-wire`, and
    ///   its message ends with
    ///   ``dependency `gitdep` does not specify a version.``.
    #[test]
    fn a_refusal_falls_on_the_crate_cargo_names_or_was_verifying() {
        let member = wire(&[]);
        let crates = [&member];
        let stderr = "   Packaging munus-wire v0.1.0 (/r/crates/wire)\n   Verifying munus-wire v0.1.0 (/r/crates/wire)\nerror: couldn't read `src/../schemas/output.v1.json`: No such file or directory\n";
        let named = "   Packaging munus-cli v0.1.0 (/r/crates/cli/cli)\nerror: failed to verify manifest at `/r/crates/wire/Cargo.toml`\n\nCaused by:\n  all dependencies must have a version requirement specified when packaging.\n  dependency `gitdep` does not specify a version\n  Note: The packaged dependency will use the version from crates.io,\n";

        let found = refused(
            stderr,
            &crates,
            "cargo package -p munus-wire --offline --allow-dirty",
        );

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, "crates/wire/Cargo.toml");
        assert!(
            found[0]
                .message
                .contains("`cargo package` refused `munus-wire`: couldn't read")
        );
        let found = refused(named, &crates, "cargo package");
        assert_eq!(found[0].path, "crates/wire/Cargo.toml");
        assert!(
            found[0]
                .message
                .ends_with("dependency `gitdep` does not specify a version.")
        );
    }

    /// A package without the licence's files is a finding for each file it
    /// lacks.
    ///
    /// Scenario: the package of `munus-wire` listed with `LICENSE` and no
    /// `NOTICE`; and listed with both.
    ///
    /// Expected behavior:
    /// - the first gives one finding, which opens with
    ///   ``The package of `munus-wire` holds no `NOTICE` ``;
    /// - the second gives none.
    #[test]
    fn a_package_without_the_licence_s_files_is_a_finding_for_each() {
        let listed = "Cargo.toml\nLICENSE\nREADME.md\nsrc/lib.rs\n";

        let found = unlicensed(&wire(&[]), listed);

        assert_eq!(found.len(), 1);
        assert!(
            found[0]
                .message
                .starts_with("The package of `munus-wire` holds no `NOTICE`")
        );
        assert_eq!(unlicensed(&wire(&[]), "LICENSE\nNOTICE\n"), Vec::new());
    }

    /// A tool that may be published is told to say that it is not.
    ///
    /// Scenario: the member `xtask`, outside `crates/`, whose manifest states
    /// no `publish = false`.
    ///
    /// Expected behavior:
    /// - the finding, up to its fix, is
    ///   ``[package] tools/xtask/Cargo.toml:1: `xtask` is a member outside `crates/`, and a member outside `crates/` states `publish = false`: a tool is never published.``.
    #[test]
    fn a_tool_that_may_be_published_is_told_to_say_it_is_not() {
        let tool = Package {
            name: "xtask".to_owned(),
            manifest: "tools/xtask/Cargo.toml".to_owned(),
            published: Some(Vec::new()),
        };

        assert_eq!(
            published_tool(&tool).to_string().split(" — fix: ").next(),
            Some(
                "[package] tools/xtask/Cargo.toml:1: `xtask` is a member outside `crates/`, and a member outside `crates/` states `publish = false`: a tool is never published."
            )
        );
    }

    /// A dry run that Cargo could not resolve offline is Cargo's failure, and
    /// a refusal of the change's own is not.
    ///
    /// Scenario: what Cargo printed, in a run of the tree with its home
    /// empty, when `cargo package --offline` found no crate `serde_json` on
    /// the machine; and what it prints of a manifest that names a file its
    /// crate does not hold, with no word of the network.
    ///
    /// Expected behavior:
    /// - the first is a failure of `cargo`, whole: it says that a crate of
    ///   `Cargo.lock` is not on the machine, with Cargo's first line, and its
    ///   fix is `cargo fetch --locked`, then the command again;
    /// - the second is no such failure.
    #[test]
    fn a_dry_run_that_cargo_could_not_resolve_offline_is_cargo_s_failure() {
        let absent = "error: no matching package named `serde_json` found\nlocation searched: crates.io index\nrequired by package `munus v0.1.0 (/r/crates/hosts/munus)`\nnote: offline mode (via `--offline`) can sometimes cause surprising resolution failures\nhelp: if this error is too confusing you may wish to retry without `--offline`\n";
        let own = "   Packaging munus-wire v0.1.0 (/r/crates/wire)\nerror: readme `README.md` does not appear to exist (relative to `/r/crates/wire`).\n";

        let failed = unresolved(
            absent,
            "cargo package -p munus-wire --offline --allow-dirty",
        );

        assert_eq!(
            failed.map(|failed| (failed.tool, failed.message, failed.fix)),
            Some((
                "cargo".to_owned(),
                "`cargo package` could not resolve the workspace's dependencies offline, so a crate that `Cargo.lock` names is not on this machine. It printed: error: no matching package named `serde_json` found.".to_owned(),
                "Run `cargo fetch --locked` with the network, then `cargo package -p munus-wire --offline --allow-dirty` again.".to_owned(),
            ))
        );
        assert_eq!(unresolved(own, "cargo package"), None);
    }
}
