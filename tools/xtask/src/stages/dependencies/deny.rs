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
//! `banned` beside it says no more, and is left out.

use std::collections::{BTreeSet, VecDeque};

use serde_json::Value;

use crate::context::Context;
use crate::finding::{Finding, Outcome};
use crate::stage::{Decision, Kind, Stage};
use crate::stages::dependencies::{Members, changes_declarations, section};
use crate::stages::{Tool, cargo};
use crate::system::System;

/// The policy, from the root.
pub const POLICY: &str = "deny.toml";

/// The id of a crate that reaches a supplier other than through its wrapper.
pub const SUPPLIERS: &str = "MAP-006";

/// cargo-deny's code for a direct dependent of a supplier that is not its
/// wrapper.
const UNMATCHED_WRAPPER: &str = "unmatched-wrapper";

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
            let id = if diagnostic.code == UNMATCHED_WRAPPER {
                SUPPLIERS
            } else {
                diagnostic.code.as_str()
            };
            Finding::new(id, &path, line, &message(diagnostic), &fix(diagnostic))
        })
        .collect()
}

/// Where a diagnostic is mended: the manifest line of the member that
/// declares what it is about, the nearest such member in its graph, or else
/// its first label in `deny.toml`.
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
            let krate = up.get("Krate");
            let up_name = krate
                .and_then(|krate| krate.get("name"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            if named.is_some_and(|named| named != up_name) {
                continue;
            }
            if let Some(member) = members.named(up_name) {
                let kind = krate
                    .and_then(|krate| krate.get("kind"))
                    .and_then(Value::as_str);
                return (
                    member.manifest.clone(),
                    members.line(member, child, section(kind)),
                );
            }
        }
        pending.extend(parents);
    }
    at_policy
}

/// The direct parent that cargo-deny's `unmatched-wrapper` names, from
/// "direct parent 'cli = 0.0.0' of banned crate …".
fn parent_named(message: &str) -> Option<&str> {
    message
        .strip_prefix("direct parent '")?
        .split_once(" = ")
        .map(|(name, _)| name)
}

fn message(diagnostic: &Diagnostic) -> String {
    let details = if diagnostic.labels.is_empty() {
        String::new()
    } else {
        format!(": {}", diagnostic.labels.join("; "))
    };
    match (&diagnostic.krate, diagnostic.code.as_str()) {
        (Some((name, _)), UNMATCHED_WRAPPER) => format!(
            "`{}` depends on the supplier `{name}` directly, and a supplier enters through its one adapter or connector alone. `{POLICY}` gives its reason: {}",
            parent_named(&diagnostic.message).unwrap_or("A crate"),
            diagnostic.reason.as_deref().unwrap_or("none")
        ),
        (Some((name, version)), _) => format!(
            "`{name}` {version} fails `{POLICY}`: {}{details}",
            diagnostic.message
        ),
        (None, _) => format!(
            "The check of `{POLICY}` reports: {}{details}",
            diagnostic.message
        ),
    }
}

fn fix(diagnostic: &Diagnostic) -> String {
    let krate = diagnostic
        .krate
        .as_ref()
        .map_or("the crate", |(name, _)| name.as_str());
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
    use super::{diagnostics, parent_named};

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
}
