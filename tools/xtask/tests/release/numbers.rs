// SPDX-License-Identifier: Apache-2.0
//! The release's two numbers: the program's version, which the program and
//! each stable crate carry, and the internal crates' one `0.0.N`. Each case
//! plants one fault beside the tree's clean run.

use xtask::changed::{self, Base};
use xtask::context::Context;
use xtask::release::Release;
use xtask::stage::Stage;

use crate::fake::{
    Fake, RELEASE_HOME, ROOT_MANIFEST, exits, metadata, release_internal, release_listing,
    release_version,
};
use crate::{found, heads, line_of, release_internal_after, release_next_minor, tree};

/// The fake's workspace with two published crates, `munus-wire` (stable) and
/// `munus-cli` (internal), beside `xtask`.
fn with_two_crates() -> String {
    let crate_json = |name: &str, manifest: &str| {
        format!(
            r#"{{"name":"{name}","manifest_path":"/r/{manifest}","publish":null,"description":"A crate.","license":"Apache-2.0","repository":"https://example.invalid/munus","readme":"README.md","dependencies":[],"targets":[{{"name":"x","kind":["lib"]}}]}},"#
        )
    };
    metadata("0.13.6").replace(
        r#"{"packages":["#,
        &format!(
            r#"{{"packages":[{}{}"#,
            crate_json("munus-wire", "crates/wire/Cargo.toml"),
            crate_json("munus-cli", "crates/cli/cli/Cargo.toml")
        ),
    )
}

/// The tree with both crates' manifests: the wire inheriting the program's
/// version, the command tree stating `cli`.
fn two_crates(cli: &str) -> Fake {
    tree()
        .answering("cargo metadata", exits(0, &with_two_crates()))
        .with_file(
            "/r/crates/wire/Cargo.toml",
            "[package]\nname = \"munus-wire\"\nversion.workspace = true\n",
        )
        .with_file(
            "/r/crates/cli/cli/Cargo.toml",
            &format!("[package]\nname = \"munus-cli\"\nversion = \"{cli}\"\n"),
        )
}

/// The stage passes a stable crate and an internal one, each at its number.
///
/// Scenario: a workspace with two published crates: `munus-wire`, stable, which
/// inherits the program's version, and `munus-cli`, internal, at the internal
/// crates' number.
///
/// Expected behavior:
/// - the stage runs with no tool failure and gives no finding.
#[test]
fn a_stable_and_an_internal_crate_each_at_their_number_are_clean() {
    assert_eq!(
        found(&two_crates(&release_internal())),
        Vec::<String>::new()
    );
}

/// The stage finds a published crate in neither list, and a tool in one.
///
/// Scenario: the two crates with `packaging/release.toml` listing another crate
/// in the place of `munus-wire`; and, apart, with the tool `xtask` listed among
/// the internal crates.
///
/// Expected behavior:
/// - the stage runs with no tool failure each time;
/// - the crate in neither list gives one finding, at
///   `crates/wire/Cargo.toml:1`, whose message holds
///   ``is in neither `stable-crates` nor `internal-crates` ``;
/// - the listed tool gives one finding, at `packaging/release.toml:1`, whose
///   message holds ``lists `xtask`, a member outside `crates/` ``.
#[test]
fn a_published_crate_in_neither_list_and_a_tool_in_one_are_findings() {
    let neither = RELEASE_HOME.1.replace("\"munus-wire\"", "\"munus-other\"");
    let tool = RELEASE_HOME
        .1
        .replace("\"munus-kernel\"", "\"munus-kernel\", \"xtask\"");

    let first = found(&two_crates(&release_internal()).with_file(RELEASE_HOME.0, &neither));
    let second = found(&two_crates(&release_internal()).with_file(RELEASE_HOME.0, &tool));

    assert_eq!(heads(&first), ["[release] crates/wire/Cargo.toml:1"]);
    assert!(first[0].contains("is in neither `stable-crates` nor `internal-crates`"));
    assert_eq!(heads(&second), ["[release] packaging/release.toml:1"]);
    assert!(second[0].contains("lists `xtask`, a member outside `crates/`"));
}

/// The stage finds internal crates at two numbers, at a number not `0.0.N`, or
/// inheriting the program's version.
///
/// Scenario: the two crates with the manifest of `munus-cli` one internal
/// number ahead, while the root manifest requires `munus-cli`, `munus-kernel`
/// and `munus-store` at the tree's internal number and the producer names the
/// crate's package and its bill at that number; with the manifest of
/// `munus-cli` at the program's version; and with both crates inheriting the
/// program's version. Below, `<N>` stands for the tree's internal version,
/// `0.0.N` whole, and `<N + 1>` for the next of it.
///
/// Expected behavior:
/// - the stage runs with no tool failure each time;
/// - one number ahead gives five findings; the first three are at the lines
///   of the root `Cargo.toml` that open with `cli = `, with `kernel = ` and
///   with `store = `, in that order, and the first holds
///   `` `Cargo.toml` states `munus-cli` at `<N>`, and the internal crates are at `<N + 1>` ``;
/// - at the program's version, some finding holds
///   ``The internal crates are at `<the program's version>`, and an internal crate's version is `0.0.N` ``;
/// - inheriting gives one finding, at line 3 of the manifest of `munus-cli`,
///   whose message holds
///   ``The internal crate `munus-cli` inherits the program's version``;
/// - the first finding of one number ahead, and that of inheriting, both hold
///   `in each internal crate's manifest`.
#[test]
fn internal_crates_at_two_numbers_at_a_number_not_zero_zero_n_or_inheriting_are_findings() {
    let other = release_internal_after(1);
    let two = found(&two_crates(&other));
    let not_internal = found(&two_crates(&release_version()));
    let inheriting = found(
        &tree()
            .answering("cargo metadata", exits(0, &with_two_crates()))
            .with_file(
                "/r/crates/cli/cli/Cargo.toml",
                "[package]\nname = \"munus-cli\"\nversion.workspace = true\n",
            )
            .with_file(
                "/r/crates/wire/Cargo.toml",
                "[package]\nname = \"munus-wire\"\nversion.workspace = true\n",
            ),
    );

    // The first place of an internal crate's version, its manifest, says
    // `0.0.(N + 1)`: the root manifest's requirements of the internal crates
    // disagree, and so do the names the producer gives the crate's package and
    // bill.
    assert_eq!(
        heads(&two)[..3],
        [
            format!(
                "[release] Cargo.toml:{}",
                line_of(ROOT_MANIFEST.1, "cli = ")
            ),
            format!(
                "[release] Cargo.toml:{}",
                line_of(ROOT_MANIFEST.1, "kernel = ")
            ),
            format!(
                "[release] Cargo.toml:{}",
                line_of(ROOT_MANIFEST.1, "store = ")
            ),
        ]
    );
    assert_eq!(two.len(), 5, "{two:?}");
    assert!(two[0].contains(&format!(
        "`Cargo.toml` states `munus-cli` at `{}`, and the internal crates are at `{other}`",
        release_internal()
    )));
    assert!(
        not_internal.iter().any(|line| line.contains(&format!(
            "The internal crates are at `{}`, and an internal crate's version is `0.0.N`",
            release_version()
        ))),
        "{not_internal:?}"
    );
    assert_eq!(
        heads(&inheriting),
        ["[release] crates/cli/cli/Cargo.toml:3"]
    );
    assert!(
        inheriting[0].contains("The internal crate `munus-cli` inherits the program's version")
    );
    assert!(
        [&two[0], &inheriting[0]]
            .iter()
            .all(|line| line.contains("in each internal crate's manifest"))
    );
}

/// The stage's findings on `fake`, measured against a base whose root
/// manifest is `base`.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, which fails the test that calls it"
)]
fn against(fake: Fake, base: &str) -> Vec<String> {
    let fake = fake
        .in_git("M\0Cargo.toml\0", "")
        .answering("git ls-tree", exits(0, "Cargo.toml\0"))
        .answering("git show", exits(0, base));
    let mut context = Context::load(&fake).expect("the fake answers cargo metadata");
    context.change =
        changed::read(&fake, &context.root, &Base::Default).expect("the fake answers git");
    let mut outcome = Release.run(&context, &fake);
    outcome.settle();
    outcome.findings.iter().map(ToString::to_string).collect()
}

/// The stage passes a bump that moves both numbers, the internal one by one,
/// and finds each other bump.
///
/// Scenario: the root manifest, with each quoted version in it equal to the
/// program's moved to one number and each equal to the internal crates' moved
/// to another, measured against a base that holds the tree's own; the
/// producer's files and manifests with every mention of both moved too. The
/// bumps: the program to the next minor and the internal crates by one; the
/// program alone; the internal crates alone; and the program with the internal
/// crates by two. Below, `<now>` and `<next>` stand for the program's whole
/// version before and after, `<N>` for the internal crates' whole version,
/// `0.0.N`, and `<N + 1>` for the next of it.
///
/// Expected behavior:
/// - both bumped gives no finding;
/// - the program alone gives one finding, at the line of `Cargo.toml` that
///   opens with `version = `, whose message holds
///   ``from `<now>` to `<next>` and the internal crates' from `<N>` to `<N>` ``;
/// - the internal crates alone give a first finding that holds
///   `a release moves both`;
/// - the internal crates by two give a first finding that holds
///   ``and a release moves them by one, to `<N + 1>` ``.
#[test]
fn a_bump_moves_both_numbers_the_internal_one_by_one() {
    let (now, n) = (release_version(), release_internal());
    let (next_n, next) = (release_internal_after(1), release_next_minor(""));
    let bumped = |program: &str, internal: &str| {
        ROOT_MANIFEST
            .1
            .replace(&format!("\"{now}\""), &format!("\"{program}\""))
            .replace(&format!("\"{n}\""), &format!("\"{internal}\""))
    };
    let at = |program: &str, internal: &str| {
        tree()
            .with_file(ROOT_MANIFEST.0, &bumped(program, internal))
            .answering(
                "package.py files",
                exits(
                    0,
                    &release_listing()
                        .replace(&now, program)
                        .replace(&n, internal),
                ),
            )
            .answering(
                "package.py manifests",
                exits(0, &crate::fake::release_manifests().replace(&now, program)),
            )
    };

    assert_eq!(
        against(at(&next, &next_n), ROOT_MANIFEST.1),
        Vec::<String>::new()
    );
    let program_alone = against(at(&next, &n), ROOT_MANIFEST.1);
    assert_eq!(
        heads(&program_alone),
        [format!(
            "[release] Cargo.toml:{}",
            line_of(ROOT_MANIFEST.1, "version = ")
        )]
    );
    assert!(program_alone[0].contains(&format!(
        "from `{now}` to `{next}` and the internal crates' from `{n}` to `{n}`"
    )));
    let internal_alone = against(at(&now, &next_n), ROOT_MANIFEST.1);
    assert!(
        internal_alone[0].contains("a release moves both"),
        "{internal_alone:?}"
    );
    let by_two = against(at(&next, &release_internal_after(2)), ROOT_MANIFEST.1);
    assert!(
        by_two[0].contains(&format!("and a release moves them by one, to `{next_n}`")),
        "{by_two:?}"
    );
}

/// The stage finds an artefact other than an internal crate's at the internal
/// number, and an internal crate's artefact away from it.
///
/// Scenario: the producer lists the `darwin-arm64` npm package at the internal
/// crates' number; and, apart, the package of the internal crate `munus-cli`
/// and its bill, whose names hold the package's, at the program's version.
/// Below, `<N>` stands for the internal crates' whole version, `0.0.N`, and
/// `<version>` for the program's.
///
/// Expected behavior:
/// - the stage runs with no tool failure each time;
/// - the npm package gives one finding, at `packaging/package.py:1`, whose
///   message holds ``carries the internal crates' version `<N>` ``;
/// - the crate gives two findings, both at `packaging/package.py:1`, and some
///   finding holds
///   `` `munus-cli-<version>.crate` does not carry the internal crates' version `<N>` ``.
#[test]
fn no_artefact_but_an_internal_crate_s_carries_the_internal_number() {
    let (now, n) = (release_version(), release_internal());
    let npm = release_listing().replace(
        &format!("munus-darwin-arm64-{now}.tgz"),
        &format!("munus-darwin-arm64-{n}.tgz"),
    );
    let internal = release_listing().replace(
        &format!("munus-cli-{n}.crate"),
        &format!("munus-cli-{now}.crate"),
    );

    let first = found(&tree().answering("package.py files", exits(0, &npm)));
    let second = found(&tree().answering("package.py files", exits(0, &internal)));

    assert_eq!(heads(&first), ["[release] packaging/package.py:1"]);
    assert!(first[0].contains(&format!("carries the internal crates' version `{n}`")));
    // The package and its bill, each.
    assert_eq!(heads(&second), ["[release] packaging/package.py:1"; 2]);
    assert!(second.iter().any(|line| line.contains(&format!(
        "`munus-cli-{now}.crate` does not carry the internal crates' version `{n}`"
    ))));
}

/// The tree's own files that a bump writes, as they stand: each published
/// crate's manifest, and the lockfile.
const PUBLISHED: [(&str, &str, &str); 6] = [
    (
        "munus",
        "crates/hosts/munus/Cargo.toml",
        include_str!("../../../../crates/hosts/munus/Cargo.toml"),
    ),
    (
        "munus-wire",
        "crates/wire/Cargo.toml",
        include_str!("../../../../crates/wire/Cargo.toml"),
    ),
    (
        "munus-cli",
        "crates/cli/cli/Cargo.toml",
        include_str!("../../../../crates/cli/cli/Cargo.toml"),
    ),
    (
        "munus-kernel",
        "crates/contexts/plane/domain/kernel/Cargo.toml",
        include_str!("../../../../crates/contexts/plane/domain/kernel/Cargo.toml"),
    ),
    (
        "munus-store",
        "crates/contexts/plane/ports/store/Cargo.toml",
        include_str!("../../../../crates/contexts/plane/ports/store/Cargo.toml"),
    ),
    (
        "munus-store-suite",
        "crates/contexts/plane/ports/store-suite/Cargo.toml",
        include_str!("../../../../crates/contexts/plane/ports/store-suite/Cargo.toml"),
    ),
];
const LOCKFILE: &str = include_str!("../../../../Cargo.lock");

/// The stage passes a correct bump of the tree's own files, in every place.
///
/// Scenario: the tree's own root manifest, the manifests of its six published
/// crates and its lockfile, each bumped: the program and the stable crates
/// `munus` and `munus-wire` to the next minor, and the internal crates
/// `munus-cli`, `munus-kernel`, `munus-store` and `munus-store-suite` by one.
/// The root manifest moves the workspace's version and its requirements by
/// path of `munus-wire`, `munus-cli`, `munus-kernel` and `munus-store`; each
/// crate's manifest moves every
/// `version = ` that holds its number; the lockfile moves each crate's entry.
/// The producer's files and manifests move every mention of both numbers. All
/// of it is measured against a base whose root manifest is the tree's own.
///
/// Expected behavior:
/// - the bumped root manifest differs from the tree's;
/// - the bumped lockfile differs from the tree's;
/// - the stage gives no finding.
#[test]
fn a_correct_bump_of_the_tree_s_own_files_in_every_place_passes() {
    let (now, n) = (release_version(), release_internal());
    let (next, next_n) = (release_next_minor(""), release_internal_after(1));
    let internal = |name: &str| {
        [
            "munus-cli",
            "munus-kernel",
            "munus-store",
            "munus-store-suite",
        ]
        .contains(&name)
    };
    // The root manifest: the program's version, and each path dependency's.
    let root = ROOT_MANIFEST
        .1
        .replace(
            &format!("[workspace.package]\nversion = \"{now}\""),
            &format!("[workspace.package]\nversion = \"{next}\""),
        )
        .replace(
            &format!("path = \"crates/wire\", version = \"{now}\""),
            &format!("path = \"crates/wire\", version = \"{next}\""),
        )
        .replace(
            &format!("path = \"crates/cli/cli\", version = \"{n}\""),
            &format!("path = \"crates/cli/cli\", version = \"{next_n}\""),
        )
        .replace(
            &format!("path = \"crates/contexts/plane/domain/kernel\", version = \"{n}\""),
            &format!("path = \"crates/contexts/plane/domain/kernel\", version = \"{next_n}\""),
        )
        .replace(
            &format!("path = \"crates/contexts/plane/ports/store\", version = \"{n}\""),
            &format!("path = \"crates/contexts/plane/ports/store\", version = \"{next_n}\""),
        );
    let mut lock = LOCKFILE.to_owned();
    let mut fake = tree();
    let mut packages = Vec::new();
    for (name, path, text) in PUBLISHED {
        let (was, is) = if internal(name) {
            (n.as_str(), next_n.as_str())
        } else {
            (now.as_str(), next.as_str())
        };
        lock = lock.replace(
            &format!("name = \"{name}\"\nversion = \"{was}\""),
            &format!("name = \"{name}\"\nversion = \"{is}\""),
        );
        fake = fake.with_file(
            &format!("/r/{path}"),
            &text.replace(
                &format!("version = \"{was}\""),
                &format!("version = \"{is}\""),
            ),
        );
        packages.push(format!(
            r#"{{"name":"{name}","manifest_path":"/r/{path}","publish":null,"description":"A crate.","license":"Apache-2.0","repository":"https://example.invalid/munus","readme":"README.md","dependencies":[],"targets":[{{"name":"x","kind":["lib"]}}]}},"#
        ));
    }
    let listed = metadata("0.13.6").replace(
        r#"{"packages":["#,
        &format!(r#"{{"packages":[{}"#, packages.concat()),
    );
    let bumped = fake
        .with_file(ROOT_MANIFEST.0, &root)
        .with_file("/r/Cargo.lock", &lock)
        .answering("cargo metadata", exits(0, &listed))
        .answering(
            "package.py files",
            exits(
                0,
                &release_listing().replace(&now, &next).replace(&n, &next_n),
            ),
        )
        .answering(
            "package.py manifests",
            exits(0, &crate::fake::release_manifests().replace(&now, &next)),
        );

    assert_ne!(root, ROOT_MANIFEST.1);
    assert_ne!(lock, LOCKFILE);
    assert_eq!(against(bumped, ROOT_MANIFEST.1), Vec::<String>::new());
}
