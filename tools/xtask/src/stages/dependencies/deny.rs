// SPDX-License-Identifier: Apache-2.0
//! The dependency policy of `deny.toml`: `cargo deny --offline check licenses
//! bans sources`, at the version pinned in this crate's manifest. It needs no
//! network; the advisories, which do, are CI's.
//!
//! Each of cargo-deny's diagnostics at the level of an error is a finding
//! under cargo-deny's own code, such as `rejected` for a licence the policy
//! does not allow and `source-not-allowed` for a crate from another source.
//! A crate that depends on a supplier and is not its wrapper is `MAP-006`,
//! from cargo-deny's `unmatched-wrapper`, which names that crate; the
//! `banned` beside it says no more, and is left out. An error with no code of
//! cargo-deny's carries the stage's own, `deny`, and so does a tree with no
//! policy, which is one finding rather than one for each crate that
//! cargo-deny's defaults refuse.
//!
//! A finding's words and fix fit what it is about: a crate of the workspace
//! whose own licence the policy does not allow, a third-party crate that
//! depends on a supplier, or any other crate.

use std::collections::{BTreeSet, VecDeque};

use serde_json::Value;

use crate::context::Context;
use crate::finding::{Finding, Outcome};
use crate::map::workspace::Member;
use crate::stage::{Decision, Kind, Stage};
use crate::stages::dependencies::{Members, changes_declarations, section};
use crate::stages::{Tool, cargo};
use crate::system::System;

/// The policy, from the root.
pub const POLICY: &str = "deny.toml";

/// The id of a crate that reaches a supplier other than through its wrapper.
pub const SUPPLIERS: &str = "MAP-006";

/// The id of an error that cargo-deny prints with no code of its own, and of
/// a tree with no policy: the stage's own.
pub const UNCODED: &str = "deny";

/// cargo-deny's code for a direct dependent of a supplier that is not its
/// wrapper.
const UNMATCHED_WRAPPER: &str = "unmatched-wrapper";

/// cargo-deny's codes for a licence that the policy does not allow. The
/// policy leaves out the crates that only tests use, so such a finding is
/// never placed on a test's dependency.
const LICENCES: [&str; 2] = ["rejected", "unlicensed"];

/// What cargo-deny logs when it finds no policy and holds every crate to its
/// own defaults.
const NO_POLICY: &str = "unable to find a config path";

/// The checks that the stage asks for: all but the advisories.
const CHECKS: [&str; 3] = ["licenses", "bans", "sources"];

/// The dependency policy.
#[derive(Clone, Copy, Debug)]
pub struct Deny;

impl Stage for Deny {
    fn name(&self) -> &'static str {
        "deny"
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        if context.change.touches(POLICY) || changes_declarations(context) {
            Decision::Run
        } else {
            Decision::Skip(
                context
                    .change
                    .untouched("no manifest, not `Cargo.lock` and not `deny.toml`"),
            )
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let version = context.pin("cargo-deny").unwrap_or("its pinned version");
        let tool = Tool::new(
            "cargo-deny",
            &format!("Install it with `cargo install --locked cargo-deny --version {version}`."),
        );
        let mut args = vec!["deny", "--offline", "--format", "json", "check"];
        args.extend(CHECKS);
        let invocation = cargo(context, &args);
        let output = match tool.launch(system, &invocation) {
            Ok(output) => output,
            Err(failed) => return failed,
        };
        if unconfigured(&output.stderr) {
            return Outcome::found(vec![no_policy()]);
        }
        let diagnostics = diagnostics(&output.stderr);
        if diagnostics.is_empty() {
            return tool.judge(&invocation, &output, Vec::new());
        }
        let members = match Members::read(context, system) {
            Ok(members) => members,
            Err(failed) => return failed,
        };
        tool.judge(&invocation, &output, findings(&diagnostics, &members))
    }
}

/// Returns whether cargo-deny logged that it found no policy, as it does
/// when the root holds no `deny.toml`.
#[must_use]
pub fn unconfigured(stderr: &str) -> bool {
    stderr
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|value| value.get("type").and_then(Value::as_str) == Some("log"))
        .any(|value| {
            value
                .pointer("/fields/message")
                .and_then(Value::as_str)
                .is_some_and(|message| message.starts_with(NO_POLICY))
        })
}

/// The one finding of a tree with no policy.
fn no_policy() -> Finding {
    Finding::new(
        UNCODED,
        POLICY,
        1,
        &format!(
            "The root holds no `{POLICY}`, so cargo-deny held every crate to its own defaults, which allow no licence, and the workspace's policy judged nothing"
        ),
        &format!(
            "Restore `{POLICY}` at the root, where `cargo deny` reads the workspace's dependency policy"
        ),
    )
}

/// Holds one diagnostic of cargo-deny that the stage reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// cargo-deny's code, such as `rejected`.
    pub code: String,
    /// Its message.
    pub message: String,
    /// The crate it is about, by name and version, when it is about one.
    pub krate: Option<(String, String)>,
    /// What its labels say, each `` `<span>` (<message>) ``.
    pub labels: Vec<String>,
    /// The reason that `deny.toml` gives beside the entry it concerns.
    pub reason: Option<String>,
    /// The line of its first label.
    pub line: u32,
    /// The crate's inclusion graph, as cargo-deny prints it.
    pub graph: Option<Value>,
}

/// Returns the diagnostics that the stage reports, from the lines that
/// `cargo deny --format json` prints on standard error: every error, and each
/// direct dependent of a supplier that is not its wrapper.
#[must_use]
pub fn diagnostics(stderr: &str) -> Vec<Diagnostic> {
    let all: Vec<Diagnostic> = stderr
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|value| value.get("type").and_then(Value::as_str) == Some("diagnostic"))
        .filter_map(|value| value.get("fields").cloned())
        .filter(|fields| {
            let severity = fields.get("severity").and_then(Value::as_str);
            let code = fields.get("code").and_then(Value::as_str);
            severity == Some("error") || code == Some(UNMATCHED_WRAPPER)
        })
        .map(|fields| read(&fields))
        .collect();
    let unmatched: BTreeSet<Option<(String, String)>> = all
        .iter()
        .filter(|diagnostic| diagnostic.code == UNMATCHED_WRAPPER)
        .map(|diagnostic| diagnostic.krate.clone())
        .collect();
    all.into_iter()
        .filter(|diagnostic| diagnostic.code != "banned" || !unmatched.contains(&diagnostic.krate))
        .collect()
}

fn read(fields: &Value) -> Diagnostic {
    let text = |value: &Value, key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let graph = fields
        .get("graphs")
        .and_then(Value::as_array)
        .and_then(|graphs| graphs.first())
        .cloned();
    let krate = graph
        .as_ref()
        .and_then(|graph| graph.get("Krate"))
        .map(|krate| (text(krate, "name"), text(krate, "version")));
    let labels: Vec<&Value> = fields
        .get("labels")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |labels| labels.iter().collect());
    let line = labels
        .first()
        .and_then(|label| label.get("line"))
        .and_then(Value::as_u64)
        .and_then(|line| u32::try_from(line).ok())
        .unwrap_or(1);
    let reason = labels
        .iter()
        .find(|label| text(label, "message") == "reason")
        .map(|label| text(label, "span"));
    Diagnostic {
        code: text(fields, "code"),
        message: text(fields, "message"),
        krate,
        labels: labels
            .iter()
            .filter(|label| !text(label, "message").is_empty())
            .map(|label| format!("`{}` ({})", text(label, "span"), text(label, "message")))
            .collect(),
        line,
        reason,
        graph,
    }
}

/// Returns the finding of each diagnostic, placed where the change would
/// mend it.
#[must_use]
pub fn findings(diagnostics: &[Diagnostic], members: &Members) -> Vec<Finding> {
    diagnostics
        .iter()
        .map(|diagnostic| {
            let (path, line) = place(diagnostic, members);
            let id = match diagnostic.code.as_str() {
                UNMATCHED_WRAPPER => SUPPLIERS,
                "" => UNCODED,
                code => code,
            };
            let about = about(diagnostic, members);
            Finding::new(
                id,
                &path,
                line,
                &message(diagnostic, about),
                &fix(diagnostic, about),
            )
        })
        .collect()
}

/// Names what a diagnostic is about, which decides its words and its fix.
#[derive(Clone, Copy, Debug)]
enum About<'m> {
    /// A crate of the workspace, by the licence its own manifest states.
    Member(&'m Member),
    /// A third-party crate that depends on a supplier, and so is a second
    /// way to it beside the supplier's wrapper.
    ThirdParty(&'m str),
    /// Any other crate, or the policy itself.
    Other,
}

fn about<'m>(diagnostic: &'m Diagnostic, members: &'m Members) -> About<'m> {
    if diagnostic.code == UNMATCHED_WRAPPER {
        return match parent_named(&diagnostic.message) {
            Some(parent) if members.named(parent).is_none() => About::ThirdParty(parent),
            Some(_) | None => About::Other,
        };
    }
    let member = diagnostic
        .krate
        .as_ref()
        .and_then(|(name, _)| members.named(name));
    match member {
        Some(member) if LICENCES.contains(&diagnostic.code.as_str()) => About::Member(member),
        Some(_) | None => About::Other,
    }
}

/// Where a diagnostic is mended: the manifest line of the member that
/// declares what it is about, the nearest such member in its graph, or else
/// its first label in `deny.toml`. A licence is traced neither onto a test's
/// dependency nor through one, since the policy does not hold what only
/// tests use.
fn place(diagnostic: &Diagnostic, members: &Members) -> (String, u32) {
    let at_policy = (POLICY.to_owned(), diagnostic.line);
    let (Some((name, _)), Some(graph)) = (&diagnostic.krate, &diagnostic.graph) else {
        return at_policy;
    };
    if let Some(member) = members.named(name) {
        return (member.manifest.clone(), diagnostic.line);
    }
    let named = (diagnostic.code == UNMATCHED_WRAPPER)
        .then(|| parent_named(&diagnostic.message))
        .flatten();
    let untraced =
        |up: &Value| LICENCES.contains(&diagnostic.code.as_str()) && kind_of(up) == Some("dev");
    let mut pending = VecDeque::from([graph]);
    while let Some(node) = pending.pop_front() {
        let child = node
            .get("Krate")
            .and_then(|krate| krate.get("name"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let parents = node
            .get("parents")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        for up in parents {
            let up_name = up
                .get("Krate")
                .and_then(|krate| krate.get("name"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            if named.is_some_and(|named| named != up_name) || untraced(up) {
                continue;
            }
            if let Some(member) = members.named(up_name) {
                return (
                    member.manifest.clone(),
                    members.line(member, child, section(kind_of(up))),
                );
            }
        }
        pending.extend(parents.iter().filter(|up| !untraced(up)));
    }
    at_policy
}

/// The kind of the dependency that reaches a crate from a parent of its
/// graph: `dev`, `build`, or none.
fn kind_of(up: &Value) -> Option<&str> {
    up.get("Krate")
        .and_then(|krate| krate.get("kind"))
        .and_then(Value::as_str)
}

/// The direct parent that cargo-deny's `unmatched-wrapper` names, from
/// "direct parent 'cli = 0.0.0' of banned crate …".
fn parent_named(message: &str) -> Option<&str> {
    message
        .strip_prefix("direct parent '")?
        .split_once(" = ")
        .map(|(name, _)| name)
}

fn message(diagnostic: &Diagnostic, about: About<'_>) -> String {
    let details = if diagnostic.labels.is_empty() {
        String::new()
    } else {
        format!(": {}", diagnostic.labels.join("; "))
    };
    let reason = diagnostic.reason.as_deref().unwrap_or("none");
    match (about, &diagnostic.krate, diagnostic.code.as_str()) {
        (About::Member(member), _, _) => format!(
            "`{}`, a crate of this workspace, fails `{POLICY}` by the licence that its own manifest states: {}{details}",
            member.word, diagnostic.message
        ),
        (About::ThirdParty(parent), Some((name, _)), _) => format!(
            "`{parent}`, a third-party crate, depends on the supplier `{name}` directly, so it is a second way to the supplier beside the wrapper that `{POLICY}` names. `{POLICY}` gives its reason: {reason}"
        ),
        (About::Other, Some((name, _)), UNMATCHED_WRAPPER) => format!(
            "`{}` depends on the supplier `{name}` directly, and a supplier enters through its one adapter or connector alone. `{POLICY}` gives its reason: {reason}",
            parent_named(&diagnostic.message).unwrap_or("A crate"),
        ),
        (About::Other, Some((name, version)), _) => format!(
            "`{name}` {version} fails `{POLICY}`: {}{details}",
            diagnostic.message
        ),
        (About::ThirdParty(_) | About::Other, None, _) => format!(
            "The check of `{POLICY}` reports: {}{details}",
            diagnostic.message
        ),
    }
}

fn fix(diagnostic: &Diagnostic, about: About<'_>) -> String {
    let krate = diagnostic
        .krate
        .as_ref()
        .map_or("the crate", |(name, _)| name.as_str());
    match about {
        About::Member(member) => {
            return format!(
                "Set `license.workspace = true` in `{}`, so that `{}` carries the workspace's licence, which `{POLICY}` allows",
                member.manifest, member.word
            );
        }
        About::ThirdParty(parent) => {
            return format!(
                "Add `{parent}` to the `wrappers` of `{krate}` in `{POLICY}`, and give `{parent}` a line of its own in `[bans] deny` with those same wrappers, so that it too is reached through them alone; or depend on `{parent}` nowhere"
            );
        }
        About::Other => {}
    }
    match diagnostic.code.as_str() {
        UNMATCHED_WRAPPER => format!(
            "Remove this dependency, and reach `{krate}` through its one adapter or connector, the wrapper that `{POLICY}` names for it."
        ),
        "rejected" | "unlicensed" => format!(
            "Depend on a crate whose licence `{POLICY}` allows. A licence enters `[licenses] allow` only when it is permissive, in the change that brings in a crate that carries it."
        ),
        "source-not-allowed" | "git-source-underspecified" => format!(
            "Depend on `{krate}` from the crates.io registry, the one source that `{POLICY}` allows."
        ),
        "license-not-encountered" => format!(
            "Remove the licence from `[licenses] allow` in `{POLICY}`, since no crate carries it."
        ),
        _ => "Run `cargo deny --offline check licenses bans sources` to read its whole report, and follow its advice.".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{diagnostics, findings, parent_named, unconfigured};
    use crate::map::workspace::{Dependency, Member, Section};
    use crate::stages::dependencies::Members;

    /// What cargo-deny 0.21.0 printed for `cli` depending on `rusqlite`,
    /// which `wire` alone may wrap, and a licence allowed that no crate
    /// carries; cut to one graph each.
    const PRINTED: &str = concat!(
        r#"{"fields":{"code":"unmatched-wrapper","graphs":[{"Krate":{"name":"rusqlite","version":"0.43.0"},"parents":[{"Krate":{"kind":"dev","name":"cli","version":"0.0.0"}}]}],"labels":[{"column":20,"line":16,"message":"banned here","span":"rusqlite"}],"message":"direct parent 'cli = 0.0.0' of banned crate 'rusqlite = 0.43.0' was not marked as a wrapper","severity":"warning"},"type":"diagnostic"}"#,
        "\n",
        r#"{"fields":{"code":"banned","graphs":[{"Krate":{"name":"rusqlite","version":"0.43.0"}}],"labels":[],"message":"crate 'rusqlite = 0.43.0' is explicitly banned","severity":"error"},"type":"diagnostic"}"#,
        "\n",
        r#"{"fields":{"code":"license-not-encountered","graphs":[],"labels":[{"column":47,"line":5,"message":"unmatched license allowance","span":"MIT-0"}],"message":"license was not encountered","severity":"error"},"type":"diagnostic"}"#,
        "\n",
        r#"{"fields":{"code":"duplicate","graphs":[],"labels":[],"message":"found 2 duplicate entries","severity":"warning"},"type":"diagnostic"}"#,
        "\n",
        r#"{"fields":{"bans":{"errors":1}},"type":"summary"}"#,
        "\n"
    );

    #[test]
    fn errors_and_unmatched_wrappers_are_kept_and_the_banned_beside_them_is_not() {
        let kept = diagnostics(PRINTED);

        let codes: Vec<&str> = kept.iter().map(|found| found.code.as_str()).collect();
        assert_eq!(codes, ["unmatched-wrapper", "license-not-encountered"]);
        assert_eq!(kept[1].labels, ["`MIT-0` (unmatched license allowance)"]);
        assert_eq!(kept[1].line, 5);
        assert_eq!(
            kept[0].krate,
            Some(("rusqlite".to_owned(), "0.43.0".to_owned()))
        );
    }

    #[test]
    fn the_unmatched_parent_is_read_from_the_message() {
        assert_eq!(
            parent_named("direct parent 'cli = 0.0.0' of banned crate 'rusqlite = 0.43.0'"),
            Some("cli")
        );
        assert_eq!(parent_named("crate 'rusqlite' is banned"), None);
    }

    /// A member `host` that depends on `tool`, as its manifest declares it.
    fn members() -> Members {
        let member = |name: &str, dependencies: Vec<Dependency>| Member {
            name: name.to_owned(),
            word: name.to_owned(),
            folder: format!("crates/{name}"),
            manifest: format!("crates/{name}/Cargo.toml"),
            dependencies,
            examples_and_benches: Vec::new(),
        };
        let tool = Dependency {
            name: "tool".to_owned(),
            key: "tool".to_owned(),
            section: Section::Normal,
            folder: Some("crates/tool".to_owned()),
            target: None,
        };
        Members {
            members: vec![member("host", vec![tool]), member("tool", Vec::new())],
            texts: BTreeMap::from([
                (
                    "crates/host/Cargo.toml".to_owned(),
                    "[package]\nname = \"host\"\n\n[dependencies]\ntool = { path = \"../tool\" }\n"
                        .to_owned(),
                ),
                (
                    "crates/tool/Cargo.toml".to_owned(),
                    "[package]\n".to_owned(),
                ),
            ]),
        }
    }

    #[test]
    fn a_licence_is_traced_neither_onto_nor_through_a_test_s_dependency() {
        // `bad` is reached from `tool` through `helper`, which `tool` uses
        // in its tests alone; `host` depends on `tool`, whose tests' crates
        // it never builds.
        let printed = r#"{"fields":{"code":"rejected","graphs":[{"Krate":{"name":"bad","version":"1.0.0"},"parents":[{"Krate":{"name":"helper","version":"1.0.0"},"parents":[{"Krate":{"kind":"dev","name":"tool","version":"0.1.0"},"parents":[{"Krate":{"name":"host","version":"0.1.0"}}]}]}]}],"labels":[{"column":1,"line":7,"message":"rejected: license is not explicitly allowed","span":"MPL-2.0"}],"message":"failed to satisfy license requirements","severity":"error"},"type":"diagnostic"}"#;

        let found = findings(&diagnostics(printed), &members());

        assert_eq!(
            found
                .iter()
                .map(|finding| (finding.path.as_str(), finding.line))
                .collect::<Vec<_>>(),
            [("deny.toml", 7)]
        );
    }

    #[test]
    fn a_tree_with_no_policy_is_read_from_cargo_deny_s_log_and_nothing_else() {
        let logged = r#"{"fields":{"level":"WARN","message":"unable to find a config path, falling back to default config","timestamp":"2026-11-20T16:00:55.252574Z"},"type":"log"}"#;

        assert!(unconfigured(logged));
        assert!(!unconfigured(PRINTED));
        assert!(!unconfigured(
            &logged.replace(r#""type":"log""#, r#""type":"summary""#)
        ));
    }
}
