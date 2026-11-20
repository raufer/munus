// SPDX-License-Identifier: Apache-2.0
//! What a finding of the policy says and what its fix asks, fitted to what
//! it is about: a crate of the workspace whose own licence the policy does
//! not allow, a third-party crate that depends on a supplier, or any other
//! crate.

use crate::map::workspace::Member;
use crate::stages::dependencies::Members;
use crate::stages::dependencies::deny::{
    Diagnostic, LICENCES, POLICY, UNMATCHED_WRAPPER, parent_named,
};

/// Names what a diagnostic is about, which decides its words and its fix.
#[derive(Clone, Copy, Debug)]
pub enum About<'m> {
    /// A crate of the workspace, by the licence its own manifest states.
    Member(&'m Member),
    /// A third-party crate that depends on a supplier, and so is a second
    /// way to it beside the supplier's wrapper.
    ThirdParty(&'m str),
    /// Any other crate, or the policy itself.
    Other,
}

pub fn about<'m>(diagnostic: &'m Diagnostic, members: &'m Members) -> About<'m> {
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

pub fn message(diagnostic: &Diagnostic, about: About<'_>) -> String {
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

pub fn fix(diagnostic: &Diagnostic, about: About<'_>) -> String {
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
