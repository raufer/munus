// SPDX-License-Identifier: Apache-2.0
//! What leaves a model's test out: an option of its `pyproject.toml` or a
//! `conftest.py`, which is `TEST-016` until a trailer names it, and a suite
//! that skips or deselects a test, which fails its stage by the count of
//! what ran. Each case is a change that real runs judged in a scratch
//! repository, with a fault in the model that the tests left out would have
//! found: `--deselect` added to `addopts`, and a conftest that marks the
//! tests of the synopsis skipped. Before, each run exited 0; each finding
//! here is what the run printed after, and `cases/pytest/conftest-scan.txt`
//! what ast-grep printed for the conftest, cut to the fields `verify` reads.
//!
//! Three more ways kept a test out of the run without skipping or
//! deselecting it, so that pytest's own count saw nothing: a `pytest.ini`
//! beside the project, the caller's `PYTEST_ADDOPTS`, each with
//! `--ignore=tests/test_synopsis.py`, and a conftest's `collect_ignore`
//! admitted by a trailer. Real runs passed each before; now the stage reads
//! the project alone, starts pytest without the variable, and holds every
//! test of the source against the report. `cases/pytest/synopsis-scan.txt` is
//! what ast-grep printed for the synopsis's tests, and
//! `cases/pytest/collect-ignore-scan.txt` for the conftest.

use xtask::finding::Exit;

use crate::fake::{Fake, exits, run, tool_lines};

/// The project of `models/reference` at the base.
const PROJECT: &str = "# SPDX-License-Identifier: Apache-2.0
[project]
name = \"kernel-reference\"
version = \"0.1.0\"
requires-python = \">=3.13\"
dependencies = []

[dependency-groups]
dev = [
    \"pytest>=9.2.0\",
]

[tool.pytest.ini_options]
pythonpath = [\".\"]
testpaths = [\"tests\"]
";

/// The trailer that answers for the option added to `addopts`.
const ADDOPTS_NAMED: &str =
    "Test-Change: models/reference/pyproject.toml::addopts the synopsis is rewritten\n";

/// The tree in git, with `tracked` changed against `main`, and the suite of
/// `models/reference` printing `counted` as its last line.
fn in_git(tracked: &str, counted: &str) -> Fake {
    Fake::clean()
        .answering("uv run --locked pytest", exits(0, counted))
        .in_git(tracked, "")
}

/// The change that adds `--deselect` to `addopts`, beside a fault in the
/// model; `trailers` is what `git log` prints of the branch's.
fn deselecting(trailers: &str) -> Fake {
    let planted = PROJECT.replace(
        "[tool.pytest.ini_options]\n",
        "[tool.pytest.ini_options]\naddopts = \"--deselect tests/test_synopsis.py\"\n",
    );
    in_git(
        "M\0models/reference/kernel/names.py\0M\0models/reference/pyproject.toml\0",
        "449 passed, 4 deselected in 9.97s\n",
    )
    .answering(
        "git ls-tree -z --name-only 0123456789ab -- models/reference/pyproject.toml",
        exits(0, "models/reference/pyproject.toml\0"),
    )
    .answering(
        "git show 0123456789ab:./models/reference/pyproject.toml",
        exits(0, PROJECT),
    )
    .answering("git log", exits(0, trailers))
    .with_file("/r/models/reference/pyproject.toml", &planted)
}

/// The finding of the count for `models/reference`.
fn left_out(skipped: u32, deselected: u32) -> String {
    format!(
        "[pytest] models/reference/pyproject.toml:1: The suite of `models/reference` ran 449 of the 453 test(s) it holds: {skipped} skipped and {deselected} deselected. — fix: Run `uv run pytest -q -rs` in `models/reference` to read which tests it leaves out, and let each run; a test that must go is removed, with a `Test-Change` trailer that names it."
    )
}

const ADDOPTS: &str = "[TEST-016] models/reference/pyproject.toml:14: The change adds `--deselect` to pytest's `addopts`, which leaves tests out of the run, and no commit of the branch carries a `Test-Change` trailer that names it. — fix: Keep every test in the run, or add the trailer `Test-Change: models/reference/pyproject.toml::addopts <reason>` to a commit of the branch.";

#[test]
fn an_option_that_deselects_is_test_016_and_the_suite_that_ran_less_fails_its_stage() {
    let fake = deselecting("");

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, [left_out(0, 4), ADDOPTS.to_owned()]);
}

#[test]
fn a_trailer_that_names_the_option_answers_for_it_and_never_for_the_count() {
    let fake = deselecting(ADDOPTS_NAMED);

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, [left_out(0, 4)]);
}

/// The change that adds a conftest that skips the synopsis's tests, beside a
/// fault in the model; `trailers` is what `git log` prints of the branch's.
fn skipping(trailers: &str) -> Fake {
    in_git(
        "M\0models/reference/kernel/names.py\0A\0models/reference/conftest.py\0",
        "449 passed, 4 skipped in 10.32s\n",
    )
    .answering(
        "conftest-switch",
        exits(0, include_str!("../cases/pytest/conftest-scan.txt")),
    )
    .answering("git log", exits(0, trailers))
}

const CONFTEST: &str = "[TEST-016] models/reference/conftest.py:4: The change adds `pytest_collection_modifyitems` to a `conftest.py`, which can skip or deselect a test, and no commit of the branch carries a `Test-Change` trailer that names it. — fix: Keep every test in the run, or add the trailer `Test-Change: models/reference/conftest.py::pytest_collection_modifyitems <reason>` to a commit of the branch.";

#[test]
fn a_conftest_that_skips_is_test_016_and_the_suite_that_ran_less_fails_its_stage() {
    let fake = skipping("");

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, [CONFTEST.to_owned(), left_out(4, 0)]);
}

#[test]
fn a_trailer_that_names_the_conftest_s_hook_answers_for_it() {
    let fake = skipping(
        "Test-Change: models/reference/conftest.py::pytest_collection_modifyitems the synopsis is rewritten\n",
    );

    let run = run("verify --base main", &fake);

    assert_eq!(run.out, [left_out(4, 0)]);
}

#[test]
fn a_suite_that_runs_every_test_it_holds_passes_and_one_that_prints_no_count_fails() {
    let every = in_git(
        "M\0models/reference/kernel/names.py\0",
        "453 passed in 14.47s\n",
    );
    let silent = in_git("M\0models/reference/kernel/names.py\0", "");

    let passed = run("verify --base main", &every);
    let unknown = run("verify --base main", &silent);

    assert_eq!(
        (passed.exit, passed.out),
        (Exit::Clean, Vec::<String>::new())
    );
    assert_eq!(unknown.exit, Exit::ToolFailed);
    assert!(
        unknown.err.iter().any(|line| line.starts_with(
            "tool `uv` failed: `uv run pytest` printed no line of counts, so what the suite of `models/reference` ran is unknown."
        )),
        "{:?}",
        unknown.err
    );
}

/// The synopsis's four tests, each with its line.
const SYNOPSIS: [(u32, &str); 4] = [
    (
        29,
        "test_a_kind_that_requires_a_synopsis_refuses_a_send_without_one_and_shows_the_form",
    ),
    (35, "test_admission_checks_the_shape_and_never_the_meaning"),
    (
        45,
        "test_a_send_may_carry_the_first_line_alone_and_a_plain_send_needs_none",
    ),
    (54, "test_no_rule_reads_a_synopsis_and_the_task_holds_none"),
];

/// The finding for a test of the synopsis that the run did not run.
fn unrun(line: u32, test: &str) -> String {
    format!(
        "[pytest] models/reference/tests/test_synopsis.py:{line}: The suite of `models/reference` holds the test `{test}`, and the run did not run it. — fix: Run `uv run pytest tests/test_synopsis.py::{test}` in `models/reference` to read what keeps it out, and let it run; a test that must go is removed, with a `Test-Change` trailer that names it."
    )
}

/// The change that adds a conftest whose `collect_ignore` leaves the
/// synopsis's file uncollected, beside a fault in the model; the report holds
/// none of its tests, and pytest counts nothing left out.
fn ignoring(trailers: &str) -> Fake {
    in_git(
        "M\0models/reference/kernel/names.py\0A\0models/reference/conftest.py\0",
        "449 passed in 22.24s\n",
    )
    .answering(
        "conftest-switch",
        exits(0, include_str!("../cases/pytest/collect-ignore-scan.txt")),
    )
    .answering(
        "id: rust-test",
        exits(0, include_str!("../cases/pytest/synopsis-scan.txt")),
    )
    .answering("git log", exits(0, trailers))
    .with_file("/r/models/reference/pyproject.toml", PROJECT)
    .with_file("/r/models/reference/tests/test_synopsis.py", "")
    .with_file("/r/models/reference/tests/__pycache__/test_synopsis.py", "")
    .with_file("/r/models/reference/tests/.hidden/test_hidden.py", "")
    .with_file("/r/models/reference/variants/test_variant.py", "")
}

#[test]
fn a_test_of_the_source_that_the_run_did_not_run_is_found_though_a_trailer_admits_what_kept_it_out()
{
    let fake = ignoring(
        "Test-Change: models/reference/conftest.py::collect_ignore the synopsis is rewritten\n",
    );

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, SYNOPSIS.map(|(line, test)| unrun(line, test)));
    // The source read is each test file under `testpaths`, and no other.
    let read = fake.lines("id: rust-test");
    assert!(
        read.len() == 1
            && read
                .iter()
                .all(|line| line.ends_with("--json=stream models/reference/tests/test_synopsis.py")),
        "{read:?}"
    );
}

#[test]
fn without_its_trailer_the_conftest_is_test_016_too() {
    let fake = ignoring("");

    let run = run("verify --base main", &fake);

    assert_eq!(
        run.out.first().map(String::as_str),
        Some(
            "[TEST-016] models/reference/conftest.py:2: The change adds `collect_ignore` to a `conftest.py`, which can skip or deselect a test, and no commit of the branch carries a `Test-Change` trailer that names it. — fix: Keep every test in the run, or add the trailer `Test-Change: models/reference/conftest.py::collect_ignore <reason>` to a commit of the branch."
        )
    );
    assert_eq!(run.out.len(), 5);
}

/// The finding for a file that configures pytest beside the project.
fn beside(name: &str, line: u32) -> String {
    format!(
        "[pytest] models/reference/{name}:{line}: `{name}` configures pytest beside `pyproject.toml`, which is the one configuration `verify` gives it, so a run by hand here judges by other rules. — fix: Remove it, and set pytest's options in `[tool.pytest.ini_options]` of `pyproject.toml`, where `TEST-016` reads them."
    )
}

#[test]
fn pytest_reads_the_project_alone_and_a_file_beside_it_that_configures_pytest_is_refused() {
    let fake = in_git("A\0models/reference/pytest.ini\0", "453 passed in 20.0s\n")
        .with_file(
            "/r/models/reference/pytest.ini",
            "[pytest]\naddopts = --ignore=tests/test_synopsis.py\n",
        )
        .with_file(
            "/r/models/reference/tox.ini",
            "[tox]\nenv_list = py\n\n[pytest]\naddopts = -k x\n",
        )
        .with_file("/r/models/reference/setup.cfg", "[metadata]\nname = m\n");

    let run = run("verify --base main", &fake);

    assert_eq!(run.out, [beside("pytest.ini", 1), beside("tox.ini", 4)]);
    assert!(
        fake.lines("uv run --locked pytest")
            .iter()
            .all(|line| line.ends_with(" -c pyproject.toml --rootdir .")),
        "{:?}",
        fake.lines("uv run")
    );
}

#[test]
fn pytest_starts_without_the_caller_s_options_and_plugins() {
    let fake = in_git(
        "M\0models/reference/kernel/names.py\0",
        "453 passed in 20.0s\n",
    )
    .with_var("PYTEST_ADDOPTS", "--ignore=tests/test_synopsis.py")
    .with_var("PYTEST_PLUGINS", "planted")
    .with_var("HOME", "/home");

    run("verify --base main", &fake);

    assert_eq!(
        fake.found("uv run --locked pytest", "PYTEST_ADDOPTS"),
        [None]
    );
    assert_eq!(
        fake.found("uv run --locked pytest", "PYTEST_PLUGINS"),
        [None]
    );
    assert_eq!(
        fake.found("uv run --locked pytest", "HOME"),
        [Some("/home".to_owned())]
    );
}

#[test]
fn a_passing_run_that_wrote_no_report_is_a_failed_tool() {
    let mut fake = in_git(
        "M\0models/reference/kernel/names.py\0",
        "453 passed in 20.0s\n",
    );
    fake.files
        .retain(|(path, _)| !path.ends_with("models-reference.xml"));

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert!(
        tool_lines(&run.err).iter().any(|line| line.starts_with(
            "tool `uv` failed: `uv run pytest` wrote no report, so what the suite of `models/reference` ran is unknown."
        )),
        "{:?}",
        run.err
    );
}

/// The change that adds a conftest marking the synopsis's tests expected to
/// fail, admitted by a trailer, beside a fault in the model. The real run
/// passed: three of the tests passed though expected to fail, one failed as
/// expected, and pytest counted all as run. `cases/pytest/xfail-report.xml`
/// is the synopsis's part of the report it wrote.
fn expecting_failure() -> Fake {
    in_git(
        "M\0models/reference/kernel/names.py\0A\0models/reference/conftest.py\0",
        "449 passed, 1 xfailed, 3 xpassed in 15.57s\n",
    )
    .answering(
        "conftest-switch",
        exits(0, include_str!("../cases/pytest/conftest-scan.txt")),
    )
    .answering(
        "id: rust-test",
        exits(0, include_str!("../cases/pytest/synopsis-scan.txt")),
    )
    .answering(
        "git log",
        exits(
            0,
            "Test-Change: models/reference/conftest.py::pytest_collection_modifyitems the synopsis is rewritten\n",
        ),
    )
    .with_file("/r/models/reference/pyproject.toml", PROJECT)
    .with_file("/r/models/reference/tests/test_synopsis.py", "")
    .with_file(
        "/r/target/xtask/pytest/models-reference.xml",
        include_str!("../cases/pytest/xfail-report.xml"),
    )
}

#[test]
fn a_test_expected_to_fail_is_no_run_though_a_trailer_admits_what_marked_it() {
    let fake = expecting_failure();

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings, "{:?}", tool_lines(&run.err));
    assert_eq!(
        run.out,
        [
            "[pytest] models/reference/pyproject.toml:1: The suite of `models/reference` holds 3 test(s) that passed though expected to fail, so the run holds no result of them. — fix: Run `uv run pytest -q -rX` in `models/reference` to read which, and remove what marks them expected to fail.",
            "[pytest] models/reference/tests/test_synopsis.py:54: The test `test_no_rule_reads_a_synopsis_and_the_task_holds_none` is expected to fail, so the run holds no result of it. — fix: Remove what marks it expected to fail, and let it pass or fail; a test that must go is removed, with a `Test-Change` trailer that names it.",
        ]
    );
}
