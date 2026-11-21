// SPDX-License-Identifier: Apache-2.0
//! A dependency of tests that turns on a feature of a crate the product
//! ships, so that the tests run against a build the product never is: each
//! member under `crates/` has its two builds compared, as `cargo tree`
//! resolves them for the machine it runs on, where its tests run.
//!
//! - **The product build** of a member is what `cargo build -p <member>`
//!   builds: its normal and build dependencies (`-e normal,build`).
//! - **Its build of tests** is what `cargo test -p <member>` builds: the
//!   same with its dev-dependencies (`-e normal,build,dev`).
//!
//! In each, a package's features are what Cargo's resolver unifies for that
//! build. A feature that the build of tests turns on, of a package that the
//! product build holds without it, is a finding: one for each crate that
//! asks and package, naming every such feature. `default` is never named
//! itself, since it only lists other features: those it turns on are named
//! instead. The crate that asks for the feature is read from cargo's tree of
//! features inverted on that package (`-e features -i`), and the finding falls
//! on the member's manifest, on the line of the dependency that leads to it.
//! The members' manifests are read only when there is a finding to place.

use std::collections::{BTreeMap, BTreeSet};

use crate::context::{Context, Package as Crate};
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::map::workspace::Section;
use crate::stage::tool::{CARGO_INSTALL, Tool, cargo};
use crate::stage::{Decision, Kind, Stage};
use crate::stages::dependencies::{Members, changes_declarations};
use crate::system::System;

/// The id of a feature that only the build of tests turns on.
pub const LINT: Staged = Staged::Features;

/// The folder of the members that the product ships.
const SHIPPED: &str = "crates/";

/// A package of a build, by name and version.
type Package = (String, String);

/// The features of each package of one build.
type Resolved = BTreeMap<Package, BTreeSet<String>>;

/// A dependency of tests that turns on a feature of a crate the product
/// ships.
#[derive(Clone, Copy, Debug)]
pub struct Features;

impl Stage for Features {
    fn name(&self) -> &'static str {
        LINT.id()
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        if changes_declarations(context) {
            Decision::Run
        } else {
            Decision::Skip(context.change.untouched("no manifest and not `Cargo.lock`"))
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let mut outcome = Outcome::default();
        let mut found = Vec::new();
        for shipped in context
            .packages
            .iter()
            .filter(|shipped| shipped.manifest.starts_with(SHIPPED))
        {
            match judged(shipped, context, system) {
                Ok(each) => found.extend(each),
                Err(failed) => outcome.absorb(failed),
            }
        }
        if found.is_empty() {
            return outcome;
        }
        let members = match Members::read(context, system) {
            Ok(members) => members,
            Err(failed) => return failed,
        };
        for (shipped, via, message) in found {
            let line = members
                .named(&shipped.name)
                .map_or(1, |member| members.line(member, &via, Section::Tests));
            outcome.findings.push(Finding::new(
                LINT,
                &shipped.manifest,
                line,
                &message,
                &fix(&via),
            ));
        }
        outcome
    }
}

/// The fix of a finding reached through the member's dependency `via`.
fn fix(via: &str) -> String {
    let brings = if via.is_empty() {
        "the dependency of the tests that brings it".to_owned()
    } else {
        format!("`{via}`, the dependency of the tests that brings it")
    };
    format!(
        "Drop {brings}, or replace it with one that does not turn the feature on, or turn the feature on in the product build, where it then belongs. Where the feature changes nothing for code that does not use it, admit the finding to `known.toml` with that reason"
    )
}

/// What one member's tests alone turn on: for each such feature, the crate
/// it is found for, the dependency of the member that leads to it, and what
/// happened.
fn judged<'c>(
    member: &'c Crate,
    context: &Context,
    system: &dyn System,
) -> Result<Vec<(&'c Crate, String, String)>, Outcome> {
    let features = ["-f", "{p} {f}", "--prefix", "none"];
    let product = resolved(&tree(
        context,
        system,
        member,
        &["-e", "normal,build"],
        &features,
    )?);
    let tests = resolved(&tree(
        context,
        system,
        member,
        &["-e", "normal,build,dev"],
        &features,
    )?);
    let mut findings = Vec::new();
    for ((name, version), added) in test_only(&product, &tests) {
        let spec = format!("{name}@{version}");
        let inverted = tree(
            context,
            system,
            member,
            &["-e", "features,normal,build,dev", "-i", &spec],
            &["-f", "{p}", "--prefix", "depth"],
        )?;
        let graph = Inverted::read(&inverted);
        let mut asked: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        for feature in added {
            let askers = graph.askers(&name, &feature, &member.name);
            let via = askers
                .first()
                .map_or("", |(_, via)| via.as_str())
                .to_owned();
            asked
                .entry((named(&askers), via))
                .or_default()
                .push(feature);
        }
        // The features come from a sorted set, so they are named sorted.
        for ((named, via), features) in asked {
            let which = match features.as_slice() {
                [one] => format!("the feature `{one}`"),
                _ => format!("the features {}", joined(&features)),
            };
            findings.push((
                member,
                via,
                format!(
                    "{named} turns on {which} of `{name}` {version} in the build of the tests of `{}`, and the product build holds `{name}` without it, so the tests run against a build that is never shipped",
                    member.name
                ),
            ));
        }
    }
    Ok(findings)
}

/// The crates that ask for a feature, as a sentence names them: each with the
/// dependency of the member it is reached through.
fn named(askers: &[(String, String)]) -> String {
    if askers.is_empty() {
        return "A dependency of the tests".to_owned();
    }
    askers
        .iter()
        .map(|(asker, through)| {
            if through.is_empty() || through == asker {
                format!("`{asker}`")
            } else {
                format!("`{asker}`, which the tests reach through `{through}`,")
            }
        })
        .collect::<Vec<_>>()
        .join(" and ")
}

/// Features named as a sentence names them: `a`, `b` and `c`.
fn joined(features: &[String]) -> String {
    let quoted: Vec<String> = features
        .iter()
        .map(|feature| format!("`{feature}`"))
        .collect();
    match quoted.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

/// Runs `cargo tree` on `member`, with `edges` choosing what it follows and
/// `shape` what it prints, and returns what it printed.
fn tree(
    context: &Context,
    system: &dyn System,
    member: &Crate,
    edges: &[&str],
    shape: &[&str],
) -> Result<String, Outcome> {
    let mut args = vec!["tree", "-p", member.name.as_str()];
    args.extend_from_slice(edges);
    args.extend_from_slice(shape);
    let invocation = cargo(context, &args);
    let output = Tool::new("cargo", CARGO_INSTALL).launch(system, &invocation)?;
    if output.succeeded() {
        return Ok(output.stdout);
    }
    Err(Outcome::failed(ToolFailure::new(
        "cargo",
        &format!("`{}` failed: {}", invocation.short(), output.last_words()),
        &format!(
            "Run `{}` alone, and correct the manifest that it names.",
            invocation.shown()
        ),
    )))
}

/// Returns each package's features from what `cargo tree -f '{p} {f}'
/// --prefix none` printed: a package, a space, its features joined by commas.
/// A package printed twice, built for the host and for the target, holds the
/// features of both.
#[must_use]
pub fn resolved(printed: &str) -> Resolved {
    let mut packages = Resolved::new();
    for line in printed.lines() {
        let line = line.trim_end_matches(" (*)");
        let Some((package, features)) = line.rsplit_once(' ') else {
            continue;
        };
        let mut words = package.split(' ');
        let (Some(name), Some(version)) = (words.next(), words.next()) else {
            continue;
        };
        let version = version.trim_start_matches('v').to_owned();
        packages
            .entry((name.to_owned(), version))
            .or_default()
            .extend(
                features
                    .split(',')
                    .filter(|feature| !feature.is_empty())
                    .map(str::to_owned),
            );
    }
    packages
}

/// Returns each package of the product build whose build of tests turns on
/// features it lacks, with those features, `default` left out.
#[must_use]
pub fn test_only(product: &Resolved, tests: &Resolved) -> Vec<(Package, Vec<String>)> {
    product
        .iter()
        .filter_map(|(package, shipped)| {
            let added: Vec<String> = tests
                .get(package)?
                .difference(shipped)
                .filter(|feature| feature.as_str() != "default")
                .cloned()
                .collect();
            (!added.is_empty()).then(|| (package.clone(), added))
        })
        .collect()
}

/// Holds cargo's tree of features inverted on one package, as `--prefix
/// depth` prints it: each line a depth and a node, below each node what
/// turns it on; a node printed before is marked `(*)` and not opened again.
pub struct Inverted {
    lines: Vec<(usize, String)>,
    opened: BTreeMap<String, usize>,
}

impl Inverted {
    /// Reads the tree from what cargo printed.
    #[must_use]
    pub fn read(printed: &str) -> Self {
        let mut lines = Vec::new();
        let mut opened = BTreeMap::new();
        for line in printed.lines() {
            let digits = line.chars().take_while(char::is_ascii_digit).count();
            let Ok(depth) = line.get(..digits).unwrap_or_default().parse::<usize>() else {
                continue;
            };
            let node = line.get(digits..).unwrap_or_default();
            let (node, again) = node
                .strip_suffix(" (*)")
                .map_or((node, false), |node| (node, true));
            if !again {
                opened.entry(node.to_owned()).or_insert(lines.len());
            }
            lines.push((depth, node.to_owned()));
        }
        Self { lines, opened }
    }

    /// Returns what turns `node` on: the nodes one level below where it is
    /// opened.
    fn below(&self, node: &str) -> Vec<&str> {
        let Some(&at) = self.opened.get(node) else {
            return Vec::new();
        };
        let depth = self.lines.get(at).map_or(0, |(depth, _)| *depth);
        self.lines
            .iter()
            .skip(at + 1)
            .take_while(|(below, _)| *below > depth)
            .filter(|(below, _)| *below == depth + 1)
            .map(|(_, node)| node.as_str())
            .collect()
    }

    /// Returns each crate that asks for `feature` of `package`, with the
    /// dependency of `member` that leads to it, sorted. A feature of the
    /// package that turns this one on is followed to what asks for it.
    #[must_use]
    pub fn askers(&self, package: &str, feature: &str, member: &str) -> Vec<(String, String)> {
        let mut found = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut pending = vec![format!("{package} feature \"{feature}\"")];
        while let Some(node) = pending.pop() {
            if !seen.insert(node.clone()) {
                continue;
            }
            for up in self.below(&node) {
                if crate_of(up) == package {
                    pending.push(up.to_owned());
                } else {
                    let via = self.via(up, member).unwrap_or_default();
                    found.insert((crate_of(up).to_owned(), via));
                }
            }
        }
        found.into_iter().collect()
    }

    /// Returns the dependency of `member` through which `node` is reached:
    /// the first node on the way up whose dependents include `member`.
    fn via(&self, node: &str, member: &str) -> Option<String> {
        let mut seen = BTreeSet::new();
        let mut pending = vec![node.to_owned()];
        while let Some(node) = pending.pop() {
            if crate_of(&node) == member || !seen.insert(node.clone()) {
                continue;
            }
            let below = self.below(&node);
            if below.iter().any(|up| is_package(up, member)) {
                return Some(crate_of(&node).to_owned());
            }
            pending.extend(below.iter().rev().map(|up| (*up).to_owned()));
        }
        None
    }
}

/// The crate a node names: its first word.
fn crate_of(node: &str) -> &str {
    node.split(' ').next().unwrap_or_default()
}

/// Whether a node is the package `name` itself, not one of its features.
fn is_package(node: &str, name: &str) -> bool {
    crate_of(node) == name && !node.contains(" feature \"")
}

#[cfg(test)]
mod tests {
    use super::{Inverted, resolved, test_only};

    /// What `cargo tree -f '{p} {f}' --prefix none` printed of a product
    /// build and of a build of tests, cut to two packages.
    const PRODUCT: &str = "cli v0.0.0 (/r/crates/cli/cli) \nserde_json v1.0.154 alloc,float_roundtrip,std\nserde_json v1.0.154 alloc,float_roundtrip,std (*)\n";
    const TESTS: &str = "cli v0.0.0 (/r/crates/cli/cli) \njsonschema-value v0.60.2 arbitrary-precision,default\nserde_json v1.0.154 alloc,arbitrary_precision,default,float_roundtrip,std\n";

    /// What `cargo tree -e features,normal,build,dev -i serde_json@1.0.154
    /// --prefix depth -f '{p}'` printed for the same, cut.
    const INVERTED: &str = "0serde_json v1.0.154\n1serde_json feature \"arbitrary_precision\"\n2jsonschema-value feature \"arbitrary-precision\"\n3cli v0.0.0 (/r/crates/cli/cli) (*)\n1serde_json feature \"default\"\n2jsonschema-value v0.60.2\n3cli v0.0.0 (/r/crates/cli/cli)\n1serde_json feature \"std\"\n2cli v0.0.0 (/r/crates/cli/cli) (*)\n2serde_json feature \"default\" (*)\n";

    /// A feature that only the build of tests turns on is found, and `default`
    /// is not named.
    ///
    /// Scenario: what `cargo tree` printed of the features of a product build
    /// of `cli`, where `serde_json` has `alloc`, `float_roundtrip` and `std`,
    /// printed twice; and of a build of its tests, where `jsonschema-value`
    /// turns on `arbitrary_precision` and `default` of `serde_json` too.
    ///
    /// Expected behavior:
    /// - the one package found is `serde_json` 1.0.154, with
    ///   `arbitrary_precision` alone.
    #[test]
    fn a_feature_only_the_tests_turn_on_is_found_and_default_is_not_named() {
        let found = test_only(&resolved(PRODUCT), &resolved(TESTS));

        assert_eq!(
            found,
            [(
                ("serde_json".to_owned(), "1.0.154".to_owned()),
                vec!["arbitrary_precision".to_owned()]
            )]
        );
    }

    /// The crate that asks for a feature is read with the dependency of the
    /// member that leads to it.
    ///
    /// Scenario: the graph of features of `serde_json` inverted as `cargo tree`
    /// printed it: `arbitrary_precision` asked for by a feature of
    /// `jsonschema-value`, which `cli` depends on; `default` asked for by
    /// `jsonschema-value`; and `std` asked for by `cli` and by the feature
    /// `default`.
    ///
    /// Expected behavior:
    /// - `arbitrary_precision` is asked for by `jsonschema-value`, through the
    ///   dependency `jsonschema-value`, and no other;
    /// - `std` is asked for by `cli` itself, through no dependency, and by
    ///   `jsonschema-value`, through the dependency `jsonschema-value`, in that
    ///   order.
    #[test]
    fn the_crate_that_asks_is_read_with_the_dependency_that_leads_to_it() {
        let graph = Inverted::read(INVERTED);

        assert_eq!(
            graph.askers("serde_json", "arbitrary_precision", "cli"),
            [("jsonschema-value".to_owned(), "jsonschema-value".to_owned())]
        );
        assert_eq!(
            graph.askers("serde_json", "std", "cli"),
            [
                ("cli".to_owned(), String::new()),
                ("jsonschema-value".to_owned(), "jsonschema-value".to_owned())
            ]
        );
    }
}
