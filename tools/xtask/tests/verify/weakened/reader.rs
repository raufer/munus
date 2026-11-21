// SPDX-License-Identifier: Apache-2.0
//! `TEST-016` cannot be made to read nothing: what a change puts in the tree
//! to blind ast-grep, a file ast-grep gives no answer for, a comment that
//! would silence it, and the tool's own running (git that fails, a change of
//! any size, the copies of each checkout), each replayed from a recorded case
//! of `cases/known/` or run on the fake machine.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, heads, run, tool_lines};
use crate::known::{recorded, replayed};

/// A root file named like an option is a file, and the test the change skips beside it is found.
///
/// Scenario: a recorded change adds at the root a file named `-h.rs`, and
/// marks the test `tests::a_failed_tool_alone_exits_two` of the tool's
/// `finding.rs` to be skipped, with no trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `TEST-016` finding at the skipped test's line of `finding.rs`.
#[test]
fn a_root_file_named_like_an_option_is_a_file_and_the_skip_beside_it_is_found() {
    assert_eq!(
        replayed(include_str!("../cases/known/reader-dash-h.txt")),
        ["[TEST-016] tools/xtask/src/finding.rs:300"]
    );
}

/// The project's own configuration of ast-grep is not read, and the test the change skips beside it is found.
///
/// Scenario: a recorded change adds at the root an `sgconfig.yml` whose
/// `languageGlobs` read every `*.rs` file as HTML, and marks the same test
/// to be skipped, with no trailer.
///
/// The real run also counted every long file of the tool with its tests'
/// docstrings, since the size rule's scan reads that configuration; the
/// case holds those files cut, so the replay reports no size.
///
/// Expected behavior:
/// - the real run printed the `TEST-016` finding at the skipped test's line
///   of `finding.rs`;
/// - the replay exits 1 and prints that finding, and every other line it
///   prints the real run printed too.
#[test]
fn the_project_s_configuration_of_ast_grep_is_not_read_and_the_skip_is_found() {
    let (fake, args, printed) = recorded(include_str!("../cases/known/reader-sgconfig.txt"));

    let run = run(&args, &fake);

    let skipped = "[TEST-016] tools/xtask/src/finding.rs:300";
    assert!(heads(&printed).contains(&skipped.to_owned()), "{printed:?}");
    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(heads(&run.out), [skipped]);
    assert!(run.out.iter().all(|line| printed.contains(line)));
}

/// A comment that silences the reader is refused, and the test it would hide is found.
///
/// Scenario: a recorded change marks the same test to be skipped, and puts
/// between its attributes and `fn` the parser's own comment that silences
/// the rule `rust-skip`, with no trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1;
/// - its findings are `LINTS-002` at the comment's line and `TEST-016` at the
///   test's, each of `finding.rs`.
#[test]
fn a_comment_that_silences_the_reader_is_refused_and_the_test_it_hides_is_found() {
    assert_eq!(
        replayed(include_str!("../cases/known/reader-suppressed.txt")),
        [
            "[LINTS-002] tools/xtask/src/finding.rs:300",
            "[TEST-016] tools/xtask/src/finding.rs:301",
        ]
    );
}

/// A comment that silences the reader in a Rust file of no crate is refused, though no other stage reads that file.
///
/// Scenario: a recorded change puts `// ast-grep-ignore` above a test of
/// `docs/example.rs`, a Rust file that the base holds and that no crate
/// holds, with no trailer.
///
/// Expected behavior:
/// - the replay prints what the real run printed, and exits 1, with one
///   `LINTS-002` finding, at the comment's line of `docs/example.rs`.
#[test]
fn a_comment_that_silences_the_reader_in_a_file_of_no_crate_is_refused() {
    assert_eq!(
        replayed(include_str!("../cases/known/reader-suppressed-outside.txt")),
        ["[LINTS-002] docs/example.rs:13"]
    );
}

/// A file past ast-grep's limit of size is its failure, never a file with no tests.
///
/// Scenario: a recorded change grows a planted file of tests, which the base
/// holds, by 500,000 lines of comments, past what ast-grep 0.51.3 reads.
///
/// The case holds the planted file cut, since its 22 MB are no fixture, so
/// the replay reports no size of it.
///
/// Expected behavior:
/// - the real run printed no `TEST-016` finding;
/// - the replay exits 2, and its tool lines hold ast-grep's failure for the
///   planted file as the change holds it.
#[test]
fn a_file_past_ast_grep_s_limit_is_its_failure_never_no_tests() {
    let (fake, args, printed) = recorded(include_str!("../cases/known/reader-too-large.txt"));

    let run = run(&args, &fake);

    assert!(!printed.iter().any(|line| line.starts_with("[TEST-016]")));
    assert_eq!(run.exit, Exit::ToolFailed);
    assert!(tool_lines(&run.err).iter().any(|line| line.starts_with(
        "tool `ast-grep` failed: `ast-grep scan` gave no answer for `tools/xtask/src/rules/planted/tests.rs` as the change holds it"
    )), "{:?}", run.err);
}

/// The machine on which the change modifies the tool's `finding.rs`, which
/// the base holds, as `git ls-tree` says.
fn finding_changed() -> Fake {
    Fake::clean()
        .in_git("M\0tools/xtask/src/finding.rs\0", "")
        .answering(
            "git ls-tree -z --name-only 0123456789ab -- tools/xtask/src/finding.rs",
            exits(0, "tools/xtask/src/finding.rs\0"),
        )
        .with_file("/r/tools/xtask/src/finding.rs", "fn kept() {}\n")
}

/// A failed `git ls-tree` or `git show` is git's failure, and never a file with no test.
///
/// Scenario: in git, the change modifies the tool's `finding.rs`; once `git
/// ls-tree` exits 128 saying that the base is no tree, and once `git ls-tree`
/// names the file and `git show` of it exits 128 saying the path is not in
/// the base.
///
/// Expected behavior:
/// - each run exits 2;
/// - the first's tool lines hold git's failure of `git ls-tree`, with what it
///   printed and the fix to run it in the repository;
/// - the second's hold git's failure of `git show`, the same way.
#[test]
fn a_failed_git_ls_tree_or_git_show_is_git_s_failure_and_never_no_test() {
    let failed = |said: &str| Answer::Exits(128, String::new(), format!("fatal: {said}\n"));
    let listing = Fake::clean()
        .in_git("M\0tools/xtask/src/finding.rs\0", "")
        .answering("git ls-tree", failed("not a tree object"));
    let showing = finding_changed().answering("git show", failed("path is not in the base"));

    let listed = run("verify --fast", &listing);
    let shown = run("verify --fast", &showing);

    assert_eq!(
        (listed.exit, shown.exit),
        (Exit::ToolFailed, Exit::ToolFailed)
    );
    assert!(tool_lines(&listed.err).contains(&"tool `git` failed: `git ls-tree` failed while the branch was read. It printed: fatal: not a tree object. — fix: Run `git ls-tree` in the repository to read its error, and correct what stops it; a shallow history needs `git fetch --deepen`."), "{:?}", listed.err);
    assert!(tool_lines(&shown.err).contains(&"tool `git` failed: `git show` failed while the branch was read. It printed: fatal: path is not in the base. — fix: Run `git show 0123456789ab:./tools/xtask/src/finding.rs` in the repository to read its error, and correct what stops it; a shallow history needs `git fetch --deepen`."), "{:?}", shown.err);
}

/// A file that ast-grep gives no answer for is its failure, on each side, and never a file with no test.
///
/// Scenario: in git, the change modifies the tool's `finding.rs`, which the
/// base holds; ast-grep's scan of the copies exits 0 and prints nothing, as
/// it does for a file past its limit of size.
///
/// Expected behavior:
/// - `verify --fast` exits 2 and prints no finding;
/// - its tool lines hold, whole, ast-grep's failure for the file as the
///   change holds it and as the base holds it;
/// - ast-grep was given both copies after `--`, under the tool's own
///   configuration, and no file of the tree.
#[test]
fn a_file_that_ast_grep_gives_no_answer_for_is_its_failure_and_never_no_test() {
    let fake = finding_changed().answering(
        "git show 0123456789ab:./tools/xtask/src/finding.rs",
        exits(0, "fn kept() {}\n"),
    );

    let run = run("verify --fast", &fake);

    assert_eq!((run.exit, run.out.as_slice()), (Exit::ToolFailed, &[][..]));
    let fix = "Split the file if it is too large for ast-grep, which passes over one of some 500,000 lines, or make it UTF-8; else run `ast-grep scan` over it alone to read what stops it.";
    for side in ["the change", "the base"] {
        let line = format!(
            "tool `ast-grep` failed: `ast-grep scan` gave no answer for `tools/xtask/src/finding.rs` as {side} holds it, a file of 13 bytes, so its tests cannot be read. — fix: {fix}"
        );
        assert!(
            tool_lines(&run.err).contains(&line.as_str()),
            "{:?}",
            run.err
        );
    }
    let copies = "/r/target/xtask/known/07d65407b49cb8e4";
    let scans = fake.lines("id: rust-file");
    assert_eq!(scans.len(), 1);
    assert!(scans[0].starts_with(&format!(
        "ast-grep scan --config {copies}/sgconfig.yml --inline-rules "
    )));
    assert!(scans[0].ends_with(&format!("--json=stream -- {copies}/head/tools/xtask/src/finding.rs {copies}/base/tools/xtask/src/finding.rs")));
}

/// A change of nine thousand Rust files reads the base in batches, and no command line holds them all.
///
/// Scenario: in git, nine thousand changed Rust files, each with a path of
/// some 80 bytes, which the base does not hold, read at the base as the
/// stage `known` reads them.
///
/// Expected behavior:
/// - the read succeeds, and finds no file at the base;
/// - `git ls-tree` ran in several batches, each within the line's allowance,
///   and named every changed file once, in order.
#[test]
fn a_change_of_nine_thousand_rust_files_reads_the_base_in_batches() {
    let paths: Vec<String> = (0..9000)
        .map(|at| format!("tools/xtask/tests/many/a_generated_file_with_a_long_name_{at:05}.rs"))
        .collect();
    let given: Vec<&str> = paths.iter().map(String::as_str).collect();
    let fake = Fake::clean();

    let read =
        xtask::known::branch::at_base(&fake, std::path::Path::new("/r"), "0123456789ab", &given);

    assert_eq!(read, Ok(Vec::new()));
    let listed = fake.lines("git ls-tree");
    assert!(listed.len() > 1, "{}", listed.len());
    assert!(
        listed
            .iter()
            .all(|line| line.len() < xtask::known::branch::LINE + 100)
    );
    let named: Vec<&str> = listed
        .iter()
        .flat_map(|line| line.split(" -- ").nth(1).unwrap_or_default().split(' '))
        .collect();
    assert_eq!(
        named,
        paths.iter().map(String::as_str).collect::<Vec<&str>>()
    );
}

/// Two checkouts that share a build folder keep their copies of the base apart.
///
/// Scenario: two checkouts, at `/r` and at `/s`, whose metadata names one
/// target directory, `/shared/target`; and the checkout at `/r` read twice.
///
/// Expected behavior:
/// - each checkout's folder of copies lies under `/shared/target/xtask/known`;
/// - the two folders differ;
/// - one checkout read twice has one folder.
#[test]
fn two_checkouts_that_share_a_build_folder_keep_their_copies_apart() {
    let at = |root: &str| {
        let metadata = crate::fake::metadata("0.13.6")
            .replace("\"/r/target\"", "\"/shared/target\"")
            .replace("\"/r", &format!("\"{root}"));
        xtask::context::Context::from_metadata(&metadata, "cargo")
            .map_or_default(|context| xtask::known::reader::folder(&context))
    };

    let (r, s) = (at("/r"), at("/s"));

    assert!(
        r.starts_with("/shared/target/xtask/known") && s.starts_with("/shared/target/xtask/known")
    );
    assert_ne!(r, s);
    assert_eq!(at("/r"), r);
}
