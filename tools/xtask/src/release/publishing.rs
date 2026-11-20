// SPDX-License-Identifier: Apache-2.0
//! What the publishing jobs hold besides the gate, each on the workflow's
//! job. `prove` checks the wheel against the one list of what a wheel may
//! hold and `PyPI`'s tag rule (`package.py check-wheel`), and `publish-pypi`
//! does again before it uploads; `publish-pypi` uploads with `PyPI`'s own
//! publishing action and leaves its attestations on; `publish-npm` hands npm
//! the packages in the producer's order (`package.py npm-order`), every
//! platform's first and the package that chooses last; and `publish-github`
//! waits on the three registries, so that the release on GitHub comes last.
//! A dry run publishes nothing: each publishing job runs only when `publish`
//! is ticked, which [`super::shape`] holds, so it makes no attestation.

use crate::finding::Finding;
use crate::release::shape::{Job, jobs};
use crate::release::{LINT, WORKFLOW};

/// The producer's check of a wheel, as a step runs it.
const CHECK_WHEEL: &str = "packaging/package.py check-wheel";

/// The producer's order of npm's packages, as a step runs it.
const NPM_ORDER: &str = "packaging/package.py npm-order";

/// `PyPI`'s own publishing action, which attests each file it uploads.
const PYPI_ACTION: &str = "uses: pypa/gh-action-pypi-publish@";

/// The jobs that publish to a registry, which the release on GitHub follows.
const REGISTRIES: [&str; 3] = ["publish-crates", "publish-pypi", "publish-npm"];

/// The finding of each publishing rule that the workflow's `text` breaks.
/// A text with no jobs, as when the workflow cannot be read, holds no rule
/// here, as it holds none of the gate's.
#[must_use]
pub fn publishing(text: &str) -> Vec<Finding> {
    let all = jobs(text);
    if all.is_empty() {
        return Vec::new();
    }
    let job = |name: &str| all.iter().find(|job| job.name == name);
    let mut found = Vec::new();
    let mut need =
        |name: &str, what: &str, fix: &str, holds: &dyn Fn(&Job<'_>) -> bool| match job(name) {
            Some(job) if holds(job) => {}
            Some(job) => found.push(at(job.line, &format!("The job `{name}` {what}"), fix)),
            None => found.push(at(
                1,
                &format!("The workflow has no job `{name}`, which {what}"),
                fix,
            )),
        };
    need(
        "prove",
        "does not check the wheel against the one list of what it may hold",
        &format!("Run `python3 -I {CHECK_WHEEL} \"artefacts/$WHEEL\"` before the validators."),
        &|job| has(job, CHECK_WHEEL),
    );
    need(
        "publish-pypi",
        "does not check each wheel against the list and PyPI's tag rule before it uploads",
        &format!("Run `python3 -I {CHECK_WHEEL} wheels/*.whl` in a step before the upload."),
        &|job| before(job, CHECK_WHEEL, PYPI_ACTION),
    );
    need(
        "publish-pypi",
        "does not upload with PyPI's own publishing action, attestations on",
        "Upload with `pypa/gh-action-pypi-publish`, pinned by its commit, and set no `attestations: false`.",
        &|job| has(job, PYPI_ACTION) && !job.lines.iter().any(|line| attestations_off(line)),
    );
    need(
        "publish-npm",
        "does not hand npm the packages in the producer's order, the platforms' first and the package that chooses last",
        &format!("Read the order from `python3 -I {NPM_ORDER} --within artefacts`."),
        &|job| has(job, NPM_ORDER),
    );
    need(
        "publish-github",
        "does not wait on every registry, and the release on GitHub comes last",
        &format!("Give the job `needs:` with {}.", REGISTRIES.join(", ")),
        &|job| {
            job.lines
                .iter()
                .find_map(|line| line.trim().strip_prefix("needs: "))
                .is_some_and(|needs| REGISTRIES.iter().all(|registry| needs.contains(registry)))
        },
    );
    found
}

/// Whether a line of the job holds `text`.
fn has(job: &Job<'_>, text: &str) -> bool {
    job.lines.iter().any(|line| line.contains(text))
}

/// Whether the job's first line holding `first` comes before its first line
/// holding `then`, and both are there.
fn before(job: &Job<'_>, first: &str, then: &str) -> bool {
    let at = |text: &str| job.lines.iter().position(|line| line.contains(text));
    matches!((at(first), at(then)), (Some(a), Some(b)) if a < b)
}

/// Whether a line turns the action's attestations off.
fn attestations_off(line: &str) -> bool {
    line.trim()
        .strip_prefix("attestations:")
        .is_some_and(|value| {
            value
                .trim()
                .trim_matches(['"', '\''])
                .eq_ignore_ascii_case("false")
        })
}

fn at(line: u32, message: &str, fix: &str) -> Finding {
    Finding::new(LINT, WORKFLOW, line, message, fix)
}

#[cfg(test)]
mod tests {
    use super::publishing;

    const JOBS: &str = "jobs:\n  prove:\n    steps:\n      - run: python3 -I packaging/package.py check-wheel \"artefacts/$WHEEL\"\n  publish-pypi:\n    steps:\n      - run: python3 -I packaging/package.py check-wheel wheels/*.whl\n      - uses: pypa/gh-action-pypi-publish@abc # v1\n        with:\n          packages-dir: wheels/\n  publish-npm:\n    steps:\n      - run: order=$(python3 -I packaging/package.py npm-order --within artefacts)\n  publish-github:\n    needs: [plan, publish-crates, publish-pypi, publish-npm]\n";

    fn said(text: &str) -> Vec<String> {
        publishing(text)
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    #[test]
    fn the_order_the_checks_before_upload_and_the_attestations_hold() {
        assert_eq!(said(JOBS), Vec::<String>::new());
        let off = said(&JOBS.replace(
            "packages-dir: wheels/",
            "packages-dir: wheels/\n          attestations: 'false'",
        ));
        assert!(off[0].contains("attestations on"), "{off:?}");
        let late = said(&JOBS.replace(
            "      - run: python3 -I packaging/package.py check-wheel wheels/*.whl\n      - uses: pypa/gh-action-pypi-publish@abc # v1\n",
            "      - uses: pypa/gh-action-pypi-publish@abc # v1\n      - run: python3 -I packaging/package.py check-wheel wheels/*.whl\n",
        ));
        assert!(late[0].contains("before it uploads"), "{late:?}");
        let unordered = said(&JOBS.replace("package.py npm-order --within", "x"));
        assert!(unordered[0].contains("in the producer's order"));
        let early = said(&JOBS.replace(", publish-npm]", "]"));
        assert!(early[0].contains("comes last"));
        let unchecked = said(&JOBS.replace(" check-wheel \"artefacts", " other \"artefacts"));
        assert!(unchecked[0].contains("The job `prove` does not check the wheel"));
        let gone = said(&JOBS.replace("  publish-npm:", "  publish-npm-later:"));
        assert!(gone[0].contains("has no job `publish-npm`"));
    }
}
