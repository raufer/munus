// SPDX-License-Identifier: Apache-2.0
//! The policy itself, as cargo-deny logs what it made of it. The stage gives
//! cargo-deny `deny.toml` by its path, so that no other file is ever read as
//! the policy; where that file is missing, cargo-deny logs so and holds every
//! crate to its own defaults, and where it does not parse, cargo-deny logs
//! its error and judges nothing. A policy that allows no licence at all, an
//! emptied one among them, refuses every crate, the workspace's own too. Each
//! is one finding at `deny.toml`, under the stage's own id.

use serde_json::Value;
use toml::de::DeTable;

use crate::context::Context;
use crate::finding::Finding;
use crate::map::table::line_of;
use crate::stages::dependencies::deny::{POLICY, UNCODED};
use crate::system::System;

/// What cargo-deny logs, after the policy's path, when the path names no
/// file.
const MISSING: &str = "doesn't exist, falling back to default config";

/// What cargo-deny logs, before the policy's path, when the policy does not
/// parse.
const UNPARSED: &str = "failed to parse config from '";

/// Returns the one finding on the policy that cargo-deny's log on `stderr`
/// gives, if it gives one: a missing policy, or one that does not parse.
#[must_use]
pub fn finding(stderr: &str, context: &Context, system: &dyn System) -> Option<Finding> {
    let logged: Vec<String> = stderr
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|value| value.get("type").and_then(Value::as_str) == Some("log"))
        .filter_map(|value| {
            value
                .pointer("/fields/message")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .collect();
    if logged.iter().any(|message| message.ends_with(MISSING)) {
        return Some(missing());
    }
    let why = logged.iter().find_map(|message| {
        message
            .strip_prefix(UNPARSED)
            .and_then(|rest| rest.split_once("': "))
            .map(|(_, why)| why.to_owned())
    })?;
    let line = system
        .read(&context.root.join(POLICY))
        .ok()
        .and_then(|text| {
            let error = DeTable::parse(&text).err()?;
            let at = error.span()?.start;
            Some(line_of(&text, at))
        })
        .unwrap_or(1);
    Some(Finding::new(
        UNCODED,
        POLICY,
        line,
        &format!("`{POLICY}` does not parse, so cargo-deny judged nothing by it: {why}"),
        &format!(
            "Correct `{POLICY}` at this line, so that cargo-deny reads the workspace's policy"
        ),
    ))
}

/// Returns the one finding of a policy that allows no licence: its
/// `[licenses] allow` is missing or empty. Read only when cargo-deny refused
/// a licence, and none when the policy cannot be read.
#[must_use]
pub fn allows_none(context: &Context, system: &dyn System) -> Option<Finding> {
    let text = system.read(&context.root.join(POLICY)).ok()?;
    let document = DeTable::parse(&text).ok()?;
    let licenses = document.get_ref().get("licenses");
    let allowed = licenses
        .and_then(|licenses| licenses.get_ref().as_table())
        .and_then(|licenses| licenses.get("allow"))
        .and_then(|allow| allow.get_ref().as_array())
        .is_some_and(|allow| !allow.is_empty());
    if allowed {
        return None;
    }
    let line = licenses.map_or(1, |licenses| line_of(&text, licenses.span().start));
    Some(Finding::new(
        UNCODED,
        POLICY,
        line,
        &format!(
            "`{POLICY}` allows no licence, as `[licenses] allow` is missing or empty, so cargo-deny refused every crate, the workspace's own among them"
        ),
        "List in `[licenses] allow` each licence that the crates carry, the workspace's own Apache-2.0 among them",
    ))
}

/// The one finding of a tree with no policy.
fn missing() -> Finding {
    Finding::new(
        UNCODED,
        POLICY,
        1,
        &format!(
            "The root holds no `{POLICY}`, so cargo-deny held every crate to its own defaults, which allow no licence, and the workspace's policy judged nothing"
        ),
        &format!(
            "Restore `{POLICY}` at the root, the one file that `verify` gives cargo-deny as the workspace's dependency policy"
        ),
    )
}
