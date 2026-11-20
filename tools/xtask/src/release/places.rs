// SPDX-License-Identifier: Apache-2.0
//! Every place that a version bump writes, held to the one version: `version`
//! of `[workspace.package]` in the root `Cargo.toml`, in a form all three
//! registries read alike (`X.Y.Z`, or `X.Y.Z-alpha.N`, `-beta.N`, `-rc.N`,
//! never `+build`); the `version` of each entry of `[workspace.dependencies]` there
//! that names a `path`, the requirement that publishing needs of a crate of
//! the workspace; each published crate's `version`, which inherits the
//! workspace's; and the entry of each published crate in `Cargo.lock`, which
//! cargo rewrites. A place that disagrees is a finding at its line, and every
//! fix names all of them, so that a bump is made in one change.

use toml::de::{DeTable, DeValue};

use crate::context::Context;
use crate::finding::Finding;
use crate::map::table::line_of;
use crate::release::LINT;
use crate::release::stated::Stated;
use crate::system::System;

/// What a bump changes, in one change; every finding's fix.
pub const BUMP: &str = "A version bump changes, in one change, `version` of `[workspace.package]` in the root `Cargo.toml`, the `version` of each entry of `[workspace.dependencies]` there that names a `path`, and the published crates' entries in `Cargo.lock`, which `cargo update --workspace` rewrites; every crate inherits it with `version.workspace = true`.";

/// Whether `part` is a number with no leading zero.
fn number(part: &str) -> bool {
    !part.is_empty()
        && part.bytes().all(|byte| byte.is_ascii_digit())
        && (part == "0" || !part.starts_with('0'))
}

/// The version as `PyPI` spells it, when it takes one of the release's forms:
/// `1.2.3` stays, and `1.2.3-alpha.1`, `1.2.3-beta.1`, `1.2.3-rc.1` are
/// `1.2.3a1`, `1.2.3b1`, `1.2.3rc1`; `None` for any other form. The producer
/// spells it the same way.
#[must_use]
pub fn python_spelling(version: &str) -> Option<String> {
    let (release, pre) = match version.split_once('-') {
        Some((release, pre)) => (release, Some(pre)),
        None => (version, None),
    };
    let parts: Vec<&str> = release.split('.').collect();
    if parts.len() != 3 || !parts.iter().all(|part| number(part)) {
        return None;
    }
    let Some(pre) = pre else {
        return Some(release.to_owned());
    };
    let (kind, count) = pre.split_once('.')?;
    let short = match kind {
        "alpha" => "a",
        "beta" => "b",
        "rc" => "rc",
        _ => return None,
    };
    number(count).then(|| format!("{release}{short}{count}"))
}

/// The finding of each place of the version that disagrees with it, or of a
/// version in a form that is not the release's.
#[must_use]
pub fn held(context: &Context, system: &dyn System, stated: &Stated) -> Vec<Finding> {
    let mut found = Vec::new();
    let root = system
        .read(&context.root.join("Cargo.toml"))
        .unwrap_or_default();
    if let Ok(document) = DeTable::parse(&root) {
        let workspace = document
            .get_ref()
            .get("workspace")
            .and_then(|value| value.get_ref().as_table());
        let version = workspace
            .and_then(|table| table.get("package"))
            .and_then(|value| value.get_ref().as_table())
            .and_then(|table| table.get_key_value("version"));
        if python_spelling(&stated.version).is_none() {
            let line = version.map_or(1, |(key, _)| line_of(&root, key.span().start));
            found.push(finding("Cargo.toml", line, &format!("The workspace's version `{}` is not `X.Y.Z` or `X.Y.Z-alpha.N`, `-beta.N`, `-rc.N`, the forms that crates.io, PyPI and npm read and order alike", stated.version)));
        }
        let dependencies = workspace
            .and_then(|table| table.get("dependencies"))
            .and_then(|value| value.get_ref().as_table());
        for (name, entry) in dependencies.into_iter().flatten() {
            let Some(entry) = entry.get_ref().as_table() else {
                continue;
            };
            if entry.get("path").is_none() {
                continue;
            }
            let required = entry.get_key_value("version");
            let text = required
                .and_then(|(_, value)| value.get_ref().as_str())
                .unwrap_or_default();
            if text != stated.version {
                let line = required.map_or_else(
                    || line_of(&root, name.span().start),
                    |(key, _)| line_of(&root, key.span().start),
                );
                found.push(finding("Cargo.toml", line, &format!("The workspace's dependency `{}` requires `{text}`, and the workspace is at `{}`", name.get_ref(), stated.version)));
            }
        }
    }
    found.extend(inherited(context, system));
    found.extend(locked(context, system, stated));
    found
}

fn finding(path: &str, line: u32, message: &str) -> Finding {
    Finding::new(LINT, path, line, message, BUMP)
}

/// The finding of each published crate whose manifest states a version of
/// its own, at that line, instead of `version.workspace = true`.
fn inherited(context: &Context, system: &dyn System) -> Vec<Finding> {
    context
        .packages
        .iter()
        .filter(|member| member.published.is_some())
        .filter_map(|member| {
            let text = system.read(&context.root.join(&member.manifest)).ok()?;
            let document = DeTable::parse(&text).ok()?;
            let package = document.get_ref().get("package")?.get_ref().as_table()?;
            let (key, value) = package.get_key_value("version")?;
            let inherits = value
                .get_ref()
                .as_table()
                .and_then(|table| table.get("workspace"))
                .is_some_and(|workspace| matches!(workspace.get_ref(), DeValue::Boolean(true)));
            (!inherits).then(|| {
                finding(
                    &member.manifest,
                    line_of(&text, key.span().start),
                    &format!("The published crate `{}` states a version of its own, and every artefact of a release takes the workspace's one version", member.name),
                )
            })
        })
        .collect()
}

/// The finding of each published crate whose entry in `Cargo.lock` is at
/// another version.
fn locked(context: &Context, system: &dyn System, stated: &Stated) -> Vec<Finding> {
    let Ok(text) = system.read(&context.root.join("Cargo.lock")) else {
        return Vec::new();
    };
    let Ok(document) = DeTable::parse(&text) else {
        return Vec::new();
    };
    let published: Vec<&str> = context
        .packages
        .iter()
        .filter(|member| member.published.is_some())
        .map(|member| member.name.as_str())
        .collect();
    let Some(DeValue::Array(packages)) = document
        .get_ref()
        .get("package")
        .map(toml::Spanned::get_ref)
    else {
        return Vec::new();
    };
    packages
        .iter()
        .filter_map(|package| package.get_ref().as_table())
        .filter(|package| package.get("source").is_none())
        .filter_map(|package| {
            let name = package.get("name")?.get_ref().as_str()?;
            let (key, version) = package.get_key_value("version")?;
            let version = version.get_ref().as_str()?;
            (published.contains(&name) && version != stated.version).then(|| {
                finding(
                    "Cargo.lock",
                    line_of(&text, key.span().start),
                    &format!("`Cargo.lock` holds the published crate `{name}` at `{version}`, and the workspace is at `{}`", stated.version),
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::python_spelling;

    #[test]
    fn a_version_takes_the_release_s_forms_and_pypi_spells_a_pre_release_its_way() {
        for (version, spelt) in [
            ("0.1.0", "0.1.0"),
            ("10.20.30", "10.20.30"),
            ("1.2.3-alpha.1", "1.2.3a1"),
            ("1.2.3-beta.0", "1.2.3b0"),
            ("1.2.3-rc.10", "1.2.3rc10"),
        ] {
            assert_eq!(
                python_spelling(version).as_deref(),
                Some(spelt),
                "{version}"
            );
        }
        for bad in [
            "1.0",
            "1.0.0.0",
            "01.0.0",
            "1.0.0+build",
            "1.0.0-alpha",
            "1.0.0-alpha.01",
            "1.0.0-pre.1",
            "1.0.0-rc.1+build",
            "v1.0.0",
            "",
        ] {
            assert_eq!(python_spelling(bad), None, "{bad}");
        }
    }
}
