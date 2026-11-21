// SPDX-License-Identifier: Apache-2.0
//! The sums are written once. `digests` writes `SHA256SUMS` in its required
//! line and its stated steps (`stated.yml`), and uploads them as the artefact
//! `digests`, which every publishing job downloads. So no other job of the
//! release's workflow uploads an artefact under that name, and no upload of
//! an artefact carries `overwrite`, by which a later job would put other
//! sums in their place.

use serde_json::Value;

use crate::finding::Finding;
use crate::release::{LINT, WORKFLOW, parsed};

/// The job that writes the sums, and the artefact it uploads them as.
const DIGESTS: &str = "digests";

/// The action that uploads an artefact.
const UPLOAD: &str = "actions/upload-artifact@";

/// The finding of each upload of an artefact in the workflow's `text` that
/// could put other sums in the place of the ones `digests` wrote.
#[must_use]
pub fn sums(text: &str) -> Vec<Finding> {
    let Ok(document) = parsed::document(text) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (name, job) in parsed::jobs(&document) {
        for step in parsed::steps(job) {
            let uploads = step
                .get("uses")
                .and_then(Value::as_str)
                .is_some_and(|uses| uses.starts_with(UPLOAD));
            if !uploads {
                continue;
            }
            let line = parsed::line_of_job(text, name);
            if name != DIGESTS
                && step.pointer("/with/name").and_then(Value::as_str) == Some(DIGESTS)
            {
                found.push(Finding::new(
                    LINT,
                    WORKFLOW,
                    line,
                    &format!("The job `{name}` uploads an artefact named `{DIGESTS}`, and only the job `{DIGESTS}` does, so that the sums every publishing job checks are the ones it wrote"),
                    &format!("Give the artefact another name, or take the upload out of `{name}`."),
                ));
            }
            if step.pointer("/with/overwrite").is_some() {
                found.push(Finding::new(
                    LINT,
                    WORKFLOW,
                    line,
                    &format!("The job `{name}` uploads an artefact with `overwrite`, and no upload of the release's workflow replaces another, so that no job puts other sums in the place of the ones `{DIGESTS}` wrote"),
                    "Take `overwrite` off the upload.",
                ));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::sums;

    /// The case's workflow: `digests` uploads the sums, and `build` uploads an
    /// artefact of its own.
    const JOBS: &str = "jobs:\n  digests:\n    steps:\n      - uses: actions/upload-artifact@abc\n        with:\n          name: digests\n          path: SHA256SUMS\n  build:\n    steps:\n      - uses: actions/upload-artifact@abc\n        with:\n          name: platform-x\n          path: out\n";

    /// The messages of the findings of `text`.
    fn said(text: &str) -> Vec<String> {
        sums(text)
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    /// Only `digests` uploads the sums, and no upload replaces another.
    ///
    /// Scenario: a workflow whose `digests` uploads the artefact `digests` and
    /// whose `build` uploads its own; then `build` uploading under the name
    /// `digests`; and, apart, `build`'s upload given `overwrite: true`.
    ///
    /// Expected behavior:
    /// - the workflow gives no finding;
    /// - the second `digests` gives one finding, whole:
    ///   ``The job `build` uploads an artefact named `digests`, …``;
    /// - the `overwrite` gives one finding, whole:
    ///   ``The job `build` uploads an artefact with `overwrite`, …``.
    #[test]
    fn only_digests_uploads_the_sums_and_no_upload_replaces_another() {
        assert_eq!(said(JOBS), Vec::<String>::new());
        assert_eq!(
            said(&JOBS.replace("name: platform-x", "name: digests")),
            [
                "The job `build` uploads an artefact named `digests`, and only the job `digests` does, so that the sums every publishing job checks are the ones it wrote."
            ]
        );
        assert_eq!(
            said(&JOBS.replace(
                "          path: out\n",
                "          path: out\n          overwrite: true\n"
            )),
            [
                "The job `build` uploads an artefact with `overwrite`, and no upload of the release's workflow replaces another, so that no job puts other sums in the place of the ones `digests` wrote."
            ]
        );
    }
}
