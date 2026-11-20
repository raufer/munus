// SPDX-License-Identifier: Apache-2.0
//! A crate of the workspace depended on by version is judged as the crate it
//! is, and only such a crate: never a tool, which is not published, and never
//! the crate that declares it, whose own release is another crate. The case
//! that must fail is `cases/map/map-005-version.txt`; these hold the two
//! limits, on descriptions written by hand in the shape of the recorded ones.

use crate::fake::{Fake, exits, heads, metadata, run};

/// The fake's description of the workspace with `munus-wire` beside `xtask`,
/// `munus-wire` declaring `dependency` by version and no path.
fn wire_depending_on(dependency: &str) -> String {
    metadata("0.13.6").replace(
        r#"{"packages":["#,
        &format!(
            r#"{{"packages":[{{"name":"munus-wire","manifest_path":"/r/crates/wire/Cargo.toml","dependencies":[{{"name":"{dependency}","kind":null,"rename":null}}],"targets":[{{"name":"munus_wire","kind":["lib"]}}]}},"#
        ),
    )
}

/// The map's findings of a run where `munus-wire` declares `dependency`.
fn map_findings(dependency: &str) -> Vec<String> {
    let fake = Fake::clean()
        .answering("cargo metadata", exits(0, &wire_depending_on(dependency)))
        .with_file(
            "/r/crates/wire/Cargo.toml",
            &format!(
                "[package]\nname = \"munus-wire\"\n\n[dependencies]\n{dependency} = \"0.1.0\"\n"
            ),
        )
        .in_git("M\0crates/wire/Cargo.toml\0", "");

    let run = run("verify --fast", &fake);

    heads(&run.out)
        .into_iter()
        .filter(|head| head.starts_with("[MAP-"))
        .collect()
}

/// A crate depended on by version and named like a tool is not the tool.
///
/// Scenario: in git, a change to the manifest of `wire`, in which `munus-wire`
/// declares `xtask = "0.1.0"`, by version and with no path, beside the tool
/// `xtask` of the workspace.
///
/// Expected behavior:
/// - the map gives no finding.
#[test]
fn a_crate_by_version_named_like_a_tool_is_not_the_tool() {
    assert_eq!(map_findings("xtask"), Vec::<String>::new());
}

/// A crate depended on by version and named like its own dependent is another release of it.
///
/// Scenario: in git, a change to the manifest of `wire`, in which `munus-wire`
/// declares `munus-wire = "0.1.0"`, by version and with no path.
///
/// Expected behavior:
/// - the map gives no finding.
#[test]
fn a_crate_by_version_named_like_its_own_dependent_is_another_release_of_it() {
    assert_eq!(map_findings("munus-wire"), Vec::<String>::new());
}
