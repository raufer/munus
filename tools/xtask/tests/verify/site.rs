// SPDX-License-Identifier: Apache-2.0
//! The portal's build as a stage of `verify`: which changes run it, each fault
//! that it prints with a case that must fail and the controls that pass, and
//! the pins of Node and pnpm in `site/package.json`, which `doctor` checks.
//! Each case under `cases/site/` was recorded on a scratch git repository, a
//! copy of the tree with one planted fault, run through `cargo xtask verify`;
//! it is read and replayed as the known findings' cases are.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, SITE_MANIFEST, exits, heads, run, tool_lines};
use crate::known::{NONE, recorded, replayed};

#[test]
fn a_change_under_docs_runs_the_site_and_no_rust_stage() {
    let fake = Fake::clean().in_git("M\0docs/spec/kernel.md\0", "");

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines("pnpm"),
        [
            "pnpm install --frozen-lockfile --prefer-offline",
            "pnpm run build /r/target/xtask/site",
        ]
    );
    assert!(!fake.ran("cargo fmt") && !fake.ran("cargo clippy") && !fake.ran("nextest run"));
    assert!(
        run.err
            .iter()
            .any(|line| line.starts_with("note: `site` ran in "))
    );
}

#[test]
fn a_change_to_the_lockfile_audits_nothing_and_the_note_says_the_audit_is_ci_s() {
    let fake = Fake::clean().in_git("M\0site/pnpm-lock.yaml\0", "");

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(!fake.ran("audit"));
    assert!(
        run.err.iter().any(|line| line.starts_with("note: `site` ran in ")
            && line.ends_with("It audits no package of `site/pnpm-lock.yaml` against the advisories, which needs the network: the job `advisories` of `.github/workflows/ci.yml` does.")),
        "{:?}",
        run.err
    );
}

#[test]
fn a_change_under_site_runs_the_site() {
    let fake = Fake::clean().in_git("M\0site/sidebars.js\0", "");

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(fake.ran("pnpm run build") && !fake.ran("cargo clippy"));
}

#[test]
fn a_change_elsewhere_does_not_run_the_site_and_its_note_says_why() {
    let fake = Fake::clean().in_git("M\0tools/xtask/src/stages/format.rs\0", "");

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(!fake.ran("pnpm"));
    assert!(
        run.err.contains(
            &"note: `site` did not run. The change touches nothing under `docs/` or `site/`."
                .to_owned()
        )
    );
}

#[test]
fn a_missing_pnpm_is_a_failed_tool_with_the_pin_s_fix() {
    let fake = Fake::clean().answering("pnpm install", Answer::Missing);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `pnpm` failed: The program `pnpm` was not found on `PATH`. — fix: Install the Node and pnpm that `site/package.json`'s `engines` names; `cargo xtask doctor` shows the versions."
        ]
    );
}

#[test]
fn a_missing_node_is_a_failed_tool_with_the_pin_s_fix() {
    // What pnpm 10.15.1, a script of Node's, answered with no Node on `PATH`.
    let without_node = Answer::Exits(
        127,
        String::new(),
        "env: node: No such file or directory\n".to_owned(),
    );
    let fake = Fake::clean().answering("pnpm install", without_node);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `pnpm` failed: `pnpm install` ended with code 127. It printed: env: node: No such file or directory. — fix: Install the Node and pnpm that `site/package.json`'s `engines` names; `cargo xtask doctor` shows the versions."
        ]
    );
    assert!(!fake.ran("pnpm run build"));
}

#[test]
fn a_build_that_fails_with_no_fault_it_can_read_is_a_failed_tool() {
    let broken = Answer::Exits(
        1,
        String::new(),
        "[ERROR] Error: Cannot find module './for-agents.js'\n".to_owned(),
    );
    let fake = Fake::clean().answering("pnpm run build", broken);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    let lines = tool_lines(&run.err);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with(
        "tool `docusaurus` failed: `pnpm run build /r/target/xtask/site` ended with code 1 and reported no finding. It printed: [ERROR] Error: Cannot find module './for-agents.js'."
    ));
}

/// Two lines of what `reuse lint --lines` printed outside a git repository
/// after a run of the site had left its packages and its generator's files.
const WRITTEN: &str = "/r/site/node_modules/.bin/docusaurus: no license identifier\n/r/site/.docusaurus/@easyops-cn/docusaurus-search-local/default/generated.js: no license identifier\n";

#[test]
fn outside_git_the_licence_check_leaves_out_what_the_site_wrote() {
    let fake = Fake::clean().answering("reuse lint", exits(1, WRITTEN));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(tool_lines(&run.err), Vec::<&str>::new());
}

#[test]
fn outside_git_the_licence_check_still_finds_a_file_of_the_site_s_own() {
    let ours = format!("{WRITTEN}/r/site/planted.js: no license identifier\n");
    let fake = Fake::clean().answering("reuse lint", exits(1, &ours));

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(heads(&run.out), ["[reuse] site/planted.js:1"]);
}

#[test]
fn a_broken_link_is_found_at_its_document_and_line() {
    assert_eq!(
        replayed(include_str!("cases/site/link.txt")),
        ["[docusaurus] docs/guides/planted.md:3"]
    );
}

#[test]
fn a_broken_anchor_is_found_at_the_line_that_links_to_it() {
    assert_eq!(
        replayed(include_str!("cases/site/anchor.txt")),
        ["[docusaurus] docs/guides/planted.md:3"]
    );
}

#[test]
fn a_warning_is_a_finding_beside_what_it_warns_of() {
    assert_eq!(
        replayed(include_str!("cases/site/warning.txt")),
        [
            "[docusaurus] docs/guides/planted.md:3",
            "[docusaurus] site/docusaurus.config.js:1",
        ]
    );
}

#[test]
fn a_page_with_no_markdown_is_found_at_its_source() {
    assert_eq!(
        replayed(include_str!("cases/site/no-markdown.txt")),
        [
            "[docusaurus] docs/spec/kernel.md:1",
            "[docusaurus] site/for-agents.js:1",
        ]
    );
}

#[test]
fn a_markdown_that_is_not_its_source_is_found_at_the_source() {
    assert_eq!(
        replayed(include_str!("cases/site/md-differs.txt")),
        ["[docusaurus] docs/spec/kernel.md:1"]
    );
}

#[test]
fn a_link_in_served_markdown_that_leads_nowhere_is_found_at_its_line() {
    assert_eq!(
        replayed(include_str!("cases/site/link-from-root.txt")),
        ["[docusaurus] docs/guides/planted.md:3"]
    );
}

#[test]
fn a_page_in_no_sidebar_is_found_at_the_sidebar() {
    assert_eq!(
        replayed(include_str!("cases/site/unlisted.txt")),
        ["[docusaurus] site/sidebars.js:1"]
    );
}

#[test]
fn llms_txt_linking_the_html_page_is_found_at_the_plugin() {
    assert_eq!(
        replayed(include_str!("cases/site/llms-link.txt")),
        [
            "[docusaurus] site/for-agents.js:1",
            "[docusaurus] site/for-agents.js:1",
        ]
    );
}

#[test]
fn llms_full_txt_that_drops_a_title_is_found_at_the_source() {
    assert_eq!(
        replayed(include_str!("cases/site/llms-full.txt")),
        ["[docusaurus] docs/spec/kernel.md:1"]
    );
}

#[test]
fn a_page_served_away_from_its_source_is_found_at_the_source() {
    assert_eq!(
        replayed(include_str!("cases/site/folder-page-lost.txt")),
        ["[docusaurus] docs/guides/index.md:1"]
    );
    assert_eq!(
        replayed(include_str!("cases/site/readme.txt")),
        ["[docusaurus] docs/guides/README.md:1"]
    );
}

#[test]
fn a_slug_that_moves_a_page_is_found_at_its_line_and_so_are_the_links_it_breaks() {
    assert_eq!(
        replayed(include_str!("cases/site/slug.txt")),
        [
            "[docusaurus] docs/guides/planted.md:2",
            "[docusaurus] docs/guides/planted.md:7",
        ]
    );
}

#[test]
fn a_lockfile_that_does_not_match_is_a_finding() {
    assert_eq!(
        replayed(include_str!("cases/site/lockfile.txt")),
        ["[pnpm] site/pnpm-lock.yaml:1"]
    );
}

#[test]
fn a_page_with_good_links_a_folder_s_page_and_a_name_with_a_space_pass() {
    for case in [
        include_str!("cases/site/docs-page.txt"),
        include_str!("cases/site/folder-page.txt"),
        include_str!("cases/site/space-in-name.txt"),
    ] {
        assert_eq!(replayed(case), NONE);
    }
}

#[test]
fn a_node_outside_the_pin_stops_the_install_and_is_a_failed_tool() {
    let (fake, args, printed) = recorded(include_str!("cases/site/engine.txt"));

    let run = run(&args, &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(printed, Vec::<String>::new());
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `pnpm` failed: `pnpm install` ended with code 1. It printed: ERR_PNPM_UNSUPPORTED_ENGINE Unsupported environment (bad pnpm and/or Node.js version). — fix: Install the Node and pnpm that `site/package.json`'s `engines` names; `cargo xtask doctor` shows the versions."
        ]
    );
}

#[test]
fn doctor_finds_a_node_outside_the_range_at_its_pin() {
    let fake = Fake::clean().answering("node --version", exits(0, "v27.0.1\n"));

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] site/package.json:8: `node --version` reports 27.0.1, and the pin is >=26.0.0 <27. — fix: Install a Node that `>=26.0.0 <27` admits, and put it on `PATH`. Or set `engines.node` in `site/package.json` to a range that admits 27.0.1 in the change that moves the tool to it."
        ]
    );
}

#[test]
fn doctor_finds_another_pnpm_at_its_pin() {
    let fake = Fake::clean().answering("pnpm --version", exits(0, "10.16.0\n"));

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] site/package.json:9: `pnpm --version` reports 10.16.0, and the pin is 10.15.1. — fix: Install pnpm 10.15.1, and put it on `PATH`. Or set `engines.pnpm` and `packageManager` to 10.16.0 in the change that moves the tool to it."
        ]
    );
}

#[test]
fn doctor_finds_a_package_manager_that_names_another_pnpm() {
    let manifest = SITE_MANIFEST.1.replace(
        "\"packageManager\": \"pnpm@10.15.1\"",
        "\"packageManager\": \"pnpm@10.16.0\"",
    );
    let fake = Fake::clean().with_file(SITE_MANIFEST.0, &manifest);

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] site/package.json:6: `packageManager` is `pnpm@10.16.0`, and `engines.pnpm` pins 10.15.1. — fix: Set `packageManager` to `pnpm@10.15.1`, so that both name one version."
        ]
    );
}

#[test]
fn doctor_finds_a_node_range_it_cannot_read() {
    let manifest = SITE_MANIFEST
        .1
        .replace("\"node\": \">=26.0.0 <27\"", "\"node\": \"^26.0.0\"");
    let fake = Fake::clean().with_file(SITE_MANIFEST.0, &manifest);

    let run = run("doctor", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[PIN-001] site/package.json:8: The pin of `node` cannot be read: `^26.0.0` is not of the form `>=X.Y.Z <N`. — fix: Write the pin as `>=X.Y.Z <N`, the form that `doctor` reads."
        ]
    );
}

#[test]
fn doctor_exits_two_when_node_or_pnpm_is_missing() {
    for (program, line) in [
        (
            "node --version",
            "tool `node` failed: The program `node` was not found on `PATH`. — fix: Install a Node that `>=26.0.0 <27` admits, and put it on `PATH`.",
        ),
        (
            "pnpm --version",
            "tool `pnpm` failed: The program `pnpm` was not found on `PATH`. — fix: Install pnpm 10.15.1, and put it on `PATH`.",
        ),
    ] {
        let fake = Fake::clean().answering(program, Answer::Missing);

        let run = run("doctor", &fake);

        assert_eq!(run.exit, Exit::ToolFailed);
        assert_eq!(tool_lines(&run.err), [line]);
    }
}
