// SPDX-License-Identifier: Apache-2.0
//! What the producer, `packaging/package.py`, writes, judged against what
//! the homes state: the name of every file a release holds carries the
//! workspace's version, a wheel's name the project, an npm package's the
//! scope; and the npm package that chooses a platform's package is in the
//! scope, at the version, and depends on each platform's package at the
//! version, in the scope. Each finding falls on the producer.

use std::ffi::OsStr;
use std::path::Path;

use serde_json::Value;

use crate::finding::Finding;
use crate::release::stated::Stated;
use crate::release::{LINT, PRODUCER};

/// The extension of a file's name.
fn extension(name: &str) -> Option<&str> {
    Path::new(name).extension().and_then(OsStr::to_str)
}

/// The finding of a fault of what the producer wrote.
#[must_use]
pub fn at_producer(message: &str, fix: &str) -> Finding {
    Finding::new(LINT, PRODUCER, 1, message, fix)
}

/// The finding of each name in `listing`, one a line, that does not carry
/// what the homes state.
#[must_use]
pub fn names(listing: &str, stated: &Stated) -> Vec<Finding> {
    let version = &stated.version;
    let wheel = format!("{}-", stated.project.replace('-', "_"));
    let npm = format!("{}-", stated.scope.trim_start_matches('@'));
    let mut findings = Vec::new();
    let names: Vec<&str> = listing
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if names.is_empty() {
        findings.push(at_producer(
            "The producer names no artefact of a release",
            "Run the producer's command `files`, and correct what it prints.",
        ));
    }
    for name in names {
        if !name.contains(&format!("-{version}-")) && !name.contains(&format!("-{version}.")) {
            findings.push(at_producer(
                &format!("The artefact `{name}` does not carry the workspace's version `{version}`"),
                "Take the version from `version` of `[workspace.package]` in the root `Cargo.toml`, as every artefact does.",
            ));
        }
        if extension(name) == Some("whl") && !name.starts_with(&wheel) {
            findings.push(at_producer(
                &format!("The wheel `{name}` is not of the project `{}` that `packaging/release.toml` states", stated.project),
                "Name each wheel from `pypi-project` of `packaging/release.toml`.",
            ));
        }
        if extension(name) == Some("tgz") && !name.starts_with(&npm) {
            findings.push(at_producer(
                &format!("The npm package `{name}` is not in the scope `{}` that `packaging/release.toml` states", stated.scope),
                "Name each npm package from `npm-scope` of `packaging/release.toml`.",
            ));
        }
    }
    findings
}

/// The finding of each way the manifest of the package that chooses, its
/// `package.json` as `text`, departs from the scope and the version.
#[must_use]
pub fn chooser(text: &str, stated: &Stated) -> Vec<Finding> {
    let Ok(manifest) = serde_json::from_str::<Value>(text) else {
        return vec![at_producer(
            "The `package.json` of the npm package that chooses is not JSON",
            "Write it with `json.dumps`, as the producer does.",
        )];
    };
    let in_scope = |name: &str| name.starts_with(&format!("{}/", stated.scope));
    let name = manifest
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mut faults = Vec::new();
    if !in_scope(name) {
        faults.push(format!(
            "is named `{name}`, outside the scope `{}`",
            stated.scope
        ));
    }
    let version = manifest
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if version != stated.version {
        faults.push(format!("is at `{version}`"));
    }
    let files = manifest.get("files").and_then(Value::as_array);
    if !files.is_some_and(|files| files.iter().any(|file| file.as_str() == Some("NOTICE"))) {
        faults.push(
            "names no `NOTICE` in `files`, so the licence's notice does not travel with it"
                .to_owned(),
        );
    }
    let optional = manifest
        .get("optionalDependencies")
        .and_then(Value::as_object);
    if optional.is_none_or(serde_json::Map::is_empty) {
        faults.push("depends on no platform's package".to_owned());
    }
    for (dependency, wanted) in optional.into_iter().flatten() {
        let wanted = wanted.as_str().unwrap_or_default();
        if !in_scope(dependency) || wanted != stated.version {
            faults.push(format!("depends on `{dependency}` at `{wanted}`"));
        }
    }
    faults
        .into_iter()
        .map(|fault| {
            at_producer(
                &format!("The npm package that chooses {fault}, and the release is at `{}` in the scope `{}`", stated.version, stated.scope),
                "Write its name, its version and each optional dependency from `packaging/release.toml` and the workspace's version, and `NOTICE` in its `files`, as the producer's command `chooser` does.",
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{chooser, names};
    use crate::release::stated::Stated;

    fn stated() -> Stated {
        Stated {
            version: "0.1.0".to_owned(),
            scope: "@munus".to_owned(),
            project: "munus".to_owned(),
        }
    }

    #[test]
    fn a_name_without_the_version_or_outside_the_homes_is_a_finding() {
        let listing = "munus-0.1.0-x86_64-apple-darwin.tar.gz\nmunus-wire-0.1.0.crate\nmunus-0.0.9-py3-none-macosx_11_0_arm64.whl\nother-darwin-arm64-0.1.0.tgz\nmunus_x-0.1.0-py3-none-any.whl\n";

        let found: Vec<String> = names(listing, &stated())
            .iter()
            .map(|f| f.message.clone())
            .collect();

        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found[0].starts_with(
            "The artefact `munus-0.0.9-py3-none-macosx_11_0_arm64.whl` does not carry"
        ));
        assert!(found[1].starts_with(
            "The npm package `other-darwin-arm64-0.1.0.tgz` is not in the scope `@munus`"
        ));
        assert!(found[2].starts_with(
            "The wheel `munus_x-0.1.0-py3-none-any.whl` is not of the project `munus`"
        ));
        assert_eq!(names("", &stated()).len(), 1);
    }

    #[test]
    fn the_package_that_chooses_is_in_the_scope_at_the_version() {
        let good = r#"{"name":"@munus/munus","version":"0.1.0","files":["NOTICE"],"optionalDependencies":{"@munus/linux-x64":"0.1.0"}}"#;
        let bad = r#"{"name":"@other/munus","version":"0.1.0","files":["NOTICE"],"optionalDependencies":{"@munus/linux-x64":"0.0.9"}}"#;

        assert_eq!(chooser(good, &stated()), Vec::new());
        let found: Vec<String> = chooser(bad, &stated())
            .iter()
            .map(|f| f.message.clone())
            .collect();
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].starts_with("The npm package that chooses is named `@other/munus`"));
        assert!(
            found[1].starts_with(
                "The npm package that chooses depends on `@munus/linux-x64` at `0.0.9`"
            )
        );
        let bare: Vec<String> = chooser(r#"{"name":"@munus/munus","version":"0.1.0"}"#, &stated())
            .iter()
            .map(|f| f.message.clone())
            .collect();
        assert_eq!(bare.len(), 2, "{bare:?}");
        assert!(bare[0].contains("names no `NOTICE` in `files`"));
        assert!(bare[1].contains("depends on no platform's package"));
    }
}
