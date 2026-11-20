// SPDX-License-Identifier: Apache-2.0
//! `doctor --release`: the tools that only the release runs, each at its pin
//! in `[package.metadata.pins]`, checked where the release runs and nowhere
//! else.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, MANIFEST, exits, manifest, metadata, run};

/// The release's tools and their pins, as the fake's manifest pins them.
const PINS: [(&str, &str); 6] = [
    ("cargo-cyclonedx", "0.5.10"),
    ("cargo-about", "0.9.3"),
    ("twine", "7.0.0"),
    ("check-wheel-contents", "0.6.3"),
    ("wheel", "0.48.0"),
    ("pypi-attestations", "0.0.31"),
];

/// The fake machine with the release's tools pinned, and each reporting its
/// pin but `cargo-cyclonedx`, which reports `found`.
fn with_release_tools(found: &str) -> Fake {
    let listed: Vec<String> = PINS
        .iter()
        .map(|(tool, pin)| format!(r#""{tool}":"{pin}""#))
        .collect();
    let lines = PINS
        .iter()
        .map(|(tool, pin)| format!("{tool} = \"{pin}\""))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    Fake::clean()
        .answering(
            "cargo metadata",
            exits(
                0,
                &metadata("0.13.6").replace(
                    r#""jscpd":"5.4.3""#,
                    &format!(r#""jscpd":"5.4.3",{}"#, listed.join(",")),
                ),
            ),
        )
        .with_file(MANIFEST, &format!("{}{lines}", manifest("0.13.6")))
        .answering(
            "cyclonedx --version",
            exits(0, &format!("cargo-cyclonedx {found}\n")),
        )
        .answering("about --version", exits(0, "cargo-about 0.9.3\n"))
        .answering(
            "twine --version",
            exits(0, "twine version 7.0.0 (readme-renderer: 46.0)\n"),
        )
        .answering(
            "check-wheel-contents --version",
            exits(0, "check-wheel-contents 0.6.3\n"),
        )
        .answering("wheel version", exits(0, "wheel 0.48.0\n"))
        .answering(
            "pypi-attestations --version",
            exits(0, "pypi-attestations 0.0.31\n"),
        )
}

#[test]
fn doctor_release_checks_the_release_s_tools_alone() {
    let fake = with_release_tools("0.5.10");

    let checked = run("doctor --release", &fake);

    assert_eq!(checked.exit, Exit::Clean, "{:?}", checked.out);
    assert!(fake.ran("cargo cyclonedx --version"));
    assert!(fake.ran("cargo about --version"));
    assert!(fake.ran("uvx --from twine==7.0.0 twine --version"));
    assert!(fake.ran("uvx --from check-wheel-contents==0.6.3 check-wheel-contents --version"));
    assert!(fake.ran("uvx --from wheel==0.48.0 wheel version"));
    assert!(fake.ran("uvx --from pypi-attestations==0.0.31 pypi-attestations --version"));
    assert!(!fake.ran("nextest --version") && !fake.ran("rustc --version"));
    let fake = with_release_tools("0.5.10");
    assert_eq!(run("doctor", &fake).exit, Exit::Clean);
    assert!(!fake.ran("cyclonedx --version") && !fake.ran("twine"));
}

#[test]
fn doctor_release_finds_the_release_s_tool_at_another_version_at_its_pin() {
    let checked = run("doctor --release", &with_release_tools("0.5.9"));

    assert_eq!(checked.exit, Exit::Findings);
    assert_eq!(
        checked.out,
        [
            "[PIN-001] tools/xtask/Cargo.toml:14: `cargo cyclonedx --version` reports 0.5.9, and the pin is 0.5.10. — fix: Install it with `cargo install --locked cargo-cyclonedx --version 0.5.10`. Or set the pin to 0.5.9 in the change that moves the tool to it."
        ]
    );
}

#[test]
fn doctor_release_finds_the_release_s_tools_unpinned_and_fails_when_one_is_missing() {
    let unpinned = run("doctor --release", &Fake::clean());

    assert_eq!(unpinned.exit, Exit::Findings);
    assert_eq!(unpinned.out.len(), 6, "{:?}", unpinned.out);
    for tool in ["cargo-cyclonedx", "cargo-about"] {
        assert!(
            unpinned
                .out
                .iter()
                .any(|line| line.contains(&format!("The tool `{tool}` has no pin."))),
            "{:?}",
            unpinned.out
        );
    }
    let missing = run(
        "doctor --release",
        &with_release_tools("0.5.10").answering(
            "cyclonedx --version",
            Answer::Exits(
                101,
                String::new(),
                "error: no such command: `cyclonedx`\n".to_owned(),
            ),
        ),
    );
    assert_eq!(missing.exit, Exit::ToolFailed);
}
