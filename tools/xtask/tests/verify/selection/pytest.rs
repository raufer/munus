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

use xtask::finding::Exit;

use crate::fake::{Fake, exits, run};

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
