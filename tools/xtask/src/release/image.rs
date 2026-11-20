// SPDX-License-Identifier: Apache-2.0
//! The image that `PyPI`'s publishing action pulls, by the tag of the
//! action's pinned commit, is checked by its digest (`package.py
//! image-digest`): in `publish-pypi`, in the step right before the action, a
//! check made seconds before the action pulls the same tag, which narrows
//! the window to those seconds and does not close it; and in `prove-musl`,
//! a job of every dry run that holds no credential, so that a record gone
//! stale is found before a release, never during one. The stage holds both
//! steps, each naming the action's own image and the same digest, which the
//! record `held.yml` holds under `images`.

use serde_json::Value;

use crate::finding::Finding;
use crate::release::{LINT, WORKFLOW, parsed};

/// The check of the image, as a step runs it.
pub const IMAGE_CHECK: &str = "packaging/package.py image-digest";

/// `PyPI`'s publishing action.
const ACTION: &str = "pypa/gh-action-pypi-publish@";

/// Where the action's image lives; its tag is the action's commit.
const REGISTRY: &str = "ghcr.io/pypa/gh-action-pypi-publish:";

/// The image and digest a step's environment names.
fn named(step: &Value) -> Option<(&str, &str)> {
    Some((
        step.pointer("/env/IMAGE")?.as_str()?,
        step.pointer("/env/IMAGE_DIGEST")?.as_str()?,
    ))
}

/// The finding of each rule of the image check that the workflow's `text`
/// breaks.
#[must_use]
pub fn image(text: &str) -> Vec<Finding> {
    let Ok(document) = parsed::document(text) else {
        return Vec::new();
    };
    let jobs = parsed::jobs(&document);
    let job = |name: &str| jobs.iter().find(|(id, _)| *id == name).map(|(_, job)| *job);
    let (Some(publish), Some(prove)) = (job("publish-pypi"), job("prove-musl")) else {
        return Vec::new();
    };
    let at = |name: &str, what: &str, fix: &str| {
        Finding::new(
            LINT,
            WORKFLOW,
            parsed::line_of_job(text, name),
            &format!("The job `{name}` {what}"),
            fix,
        )
    };
    let steps = parsed::steps(publish);
    let action = steps.iter().position(|step| {
        step.get("uses")
            .and_then(Value::as_str)
            .is_some_and(|uses| uses.starts_with(ACTION))
    });
    let commit = action
        .and_then(|index| steps.get(index))
        .and_then(|step| step.get("uses"))
        .and_then(Value::as_str)
        .and_then(|uses| uses.strip_prefix(ACTION))
        .unwrap_or_default();
    let wanted = format!("{REGISTRY}{commit}");
    let checked = action
        .and_then(|index| index.checked_sub(1))
        .and_then(|before| steps.get(before))
        .filter(|step| {
            parsed::executed(step)
                .iter()
                .any(|line| line.contains(IMAGE_CHECK))
        })
        .and_then(named);
    let fix = format!(
        "Run `python3 -I {IMAGE_CHECK}` with `IMAGE: {wanted}` and `IMAGE_DIGEST` the recorded digest, in the step right before the action."
    );
    let mut found = Vec::new();
    match checked {
        Some((image, digest)) if image == wanted && digest.starts_with("sha256:") => {
            let same = parsed::steps(prove).iter().any(|step| {
                parsed::executed(step)
                    .iter()
                    .any(|line| line.contains(IMAGE_CHECK))
                    && named(step) == Some((image, digest))
            });
            if !same {
                found.push(at("prove-musl", "does not check the PyPI action's image as `publish-pypi` does, so a stale digest would be found only during a release", "Run the same step, with the same `IMAGE` and `IMAGE_DIGEST`, in `prove-musl`."));
            }
        }
        _ => found.push(at(
            "publish-pypi",
            "does not check the action's image by its digest in the step right before the action",
            &fix,
        )),
    }
    found
}

#[cfg(test)]
mod tests {
    use super::image;

    const JOBS: &str = "jobs:\n  prove-musl:\n    steps:\n      - name: check\n        env:\n          IMAGE: ghcr.io/pypa/gh-action-pypi-publish:abc\n          IMAGE_DIGEST: sha256:aa\n        run: python3 -I packaging/package.py image-digest\n  publish-pypi:\n    steps:\n      - run: python3 -I packaging/approval.py gate --sums sums/SHA256SUMS\n      - name: check\n        env:\n          IMAGE: ghcr.io/pypa/gh-action-pypi-publish:abc\n          IMAGE_DIGEST: sha256:aa\n        run: python3 -I packaging/package.py image-digest\n      - uses: pypa/gh-action-pypi-publish@abc # v1\n";

    fn said(text: &str) -> Vec<String> {
        image(text)
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    /// The rule on the action's image finds a workflow that does not check it
    /// right before the action, or in a dry run as there.
    ///
    /// Scenario: a workflow whose `prove-musl` checks the image of `PyPI`'s
    /// publishing action by its digest, and whose `publish-pypi` checks the
    /// signed approval, then the image, then uses the action at the image's
    /// tag; and four copies of it: the check before the action replaced by
    /// `true`; the action at another commit than the image's tag; `prove-musl`
    /// holding another digest; and another step between the check and the
    /// action.
    ///
    /// Expected behavior:
    /// - the workflow is read as one YAML document, and gives no finding;
    /// - with the check replaced, the first finding's message holds
    ///   `` `publish-pypi` does not check the action's image``;
    /// - with the action at another commit, the first finding's message holds
    ///   `` `publish-pypi` does not check``;
    /// - with another digest, the first finding's message holds
    ///   `` `prove-musl` does not check the PyPI action's image as `publish-pypi` does``;
    /// - with a step between the check and the action, the first finding's
    ///   message holds `` `publish-pypi` does not check``.
    #[test]
    fn the_action_s_image_is_checked_before_it_and_in_a_dry_run() {
        assert!(super::parsed::document(JOBS).is_ok());
        assert_eq!(said(JOBS), Vec::<String>::new());
        let gone = said(&JOBS.replacen(
            "        run: python3 -I packaging/package.py image-digest\n      - uses",
            "        run: true\n      - uses",
            1,
        ));
        assert!(
            gone[0].contains("`publish-pypi` does not check the action's image"),
            "{gone:?}"
        );
        let other = said(&JOBS.replace(
            "pypa/gh-action-pypi-publish@abc",
            "pypa/gh-action-pypi-publish@def",
        ));
        assert!(
            other[0].contains("`publish-pypi` does not check"),
            "{other:?}"
        );
        let stale = said(&JOBS.replacen("IMAGE_DIGEST: sha256:aa", "IMAGE_DIGEST: sha256:bb", 1));
        assert!(
            stale[0].contains(
                "`prove-musl` does not check the PyPI action's image as `publish-pypi` does"
            ),
            "{stale:?}"
        );
        let early = said(&JOBS.replace(
            "        run: python3 -I packaging/package.py image-digest\n      - uses",
            "        run: python3 -I packaging/package.py image-digest\n      - run: other\n      - uses",
        ));
        assert!(
            early[0].contains("`publish-pypi` does not check"),
            "{early:?}"
        );
    }
}
