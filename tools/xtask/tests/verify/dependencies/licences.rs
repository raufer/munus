// SPDX-License-Identifier: Apache-2.0
//! The licence stage reads no build folder, in git or outside it: `reuse
//! lint` walks the whole tree itself only where the build folder lies outside
//! it or git leaves it out, and is otherwise given the files a checkout would
//! hold, less the build folder.

use xtask::finding::Exit;

use crate::fake::{Fake, NOT_A_REPOSITORY, exits, metadata, run};

/// The start of the licence stage's command line, either form.
const REUSE: &str = "uvx --from reuse[charset-normalizer]==6.3.0 reuse";

#[test]
fn outside_git_the_files_of_the_tree_are_named_and_none_under_the_build_folder() {
    let fake = Fake::clean().answering(
        "git check-ignore",
        crate::fake::Answer::Exits(128, String::new(), NOT_A_REPOSITORY.to_owned()),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines("git check-ignore"),
        ["git check-ignore -q target/"]
    );
    let linted = fake.lines(REUSE);
    assert_eq!(linted.len(), 1);
    let named: Vec<&str> = linted[0]
        .strip_prefix(&format!("{REUSE} lint-file --lines "))
        .unwrap_or_default()
        .split(' ')
        .collect();
    assert!(named.contains(&"tools/xtask/Cargo.toml"), "{named:?}");
    assert!(named.contains(&"crates/map.toml"), "{named:?}");
    assert!(
        named.iter().all(|path| !path.starts_with("target/")),
        "{named:?}"
    );
}

#[test]
fn in_git_a_build_folder_git_does_not_ignore_is_left_out_with_what_is_deleted() {
    let fake = Fake::clean()
        .in_git("M\0README.md\0", "")
        .answering("git check-ignore", exits(1, ""))
        .answering(
            "git ls-files -z --cached --others --exclude-standard",
            exits(
                0,
                "Cargo.toml\0target/debug/a.d\0crates/gone.rs\0README.md\0site/node_modules/x.js\0",
            ),
        )
        .answering("git ls-files -z --deleted", exits(0, "crates/gone.rs\0"));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines(REUSE),
        [format!("{REUSE} lint-file --lines Cargo.toml README.md")]
    );
}

#[test]
fn in_git_a_build_folder_git_ignores_leaves_the_whole_tree_to_reuse_lint() {
    let fake = Fake::clean()
        .in_git("M\0README.md\0", "")
        .answering("git check-ignore", exits(0, ""));

    run("verify --fast", &fake);

    assert_eq!(fake.lines(REUSE), [format!("{REUSE} lint --lines")]);
    assert!(!fake.ran("git ls-files -z --cached"));
}

#[test]
fn a_build_folder_outside_the_tree_asks_git_nothing_and_leaves_the_whole_tree_to_reuse_lint() {
    let fake = Fake::clean().answering(
        "cargo metadata",
        exits(
            0,
            &metadata("0.13.6").replace("\"/r/target\"", "\"/elsewhere/target\""),
        ),
    );

    run("verify --fast", &fake);

    assert_eq!(fake.lines(REUSE), [format!("{REUSE} lint --lines")]);
    assert!(!fake.ran("git check-ignore"));
}
