// SPDX-License-Identifier: Apache-2.0
//! Every place that a version bump writes, held to the one version: `version`
//! of `[workspace.package]` in the root `Cargo.toml`, which is three plain
//! numbers; the `version` of each entry of `[workspace.dependencies]` there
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

/// Whether `version` is three plain numbers, with no leading zero.
#[must_use]
pub fn plain(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|part| {
            !part.is_empty()
                && part.bytes().all(|byte| byte.is_ascii_digit())
                && (*part == "0" || !part.starts_with('0'))
        })
}

/// The finding of each place of the version that disagrees with it, or of a
/// version that is not three plain numbers.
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
        if !plain(&stated.version) {
            let line = version.map_or(1, |(key, _)| line_of(&root, key.span().start));
            found.push(finding("Cargo.toml", line, &format!("The workspace's version `{}` is not three plain numbers, the only form a release takes: a wheel's name and the registries' order of versions read it so", stated.version)));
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
    use super::plain;

    #[test]
    fn a_version_is_three_plain_numbers() {
        for good in ["0.1.0", "1.0.0", "10.20.30"] {
            assert!(plain(good), "{good}");
        }
        for bad in [
            "0.2.0-alpha.1",
            "1.0",
            "1.0.0.0",
            "01.0.0",
            "1.0.0+build",
            "v1.0.0",
            "",
        ] {
            assert!(!plain(bad), "{bad}");
        }
    }
}
