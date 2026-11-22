// SPDX-License-Identifier: Apache-2.0
//! The secrets the stage states, and the tokens minted from them, as data.
//! [`SECRETS`] is the closed table of the places where an expression may
//! reach the context `secrets`: each row a workflow, a job, a step's id, the
//! key of that step, and the one expression that is that key's whole value.
//! [`TOKENS`] is the closed table of the places where a token minted from
//! one may go: each row the step that mints it and its output, reached as
//! the whole value of one key of one step of the same job. Nothing else of
//! the tree reaches a secret or a minted token, and no step mints a token
//! from a stored key but those of [`SECRETS`]. A row is added by the change
//! that needs it, for its own workflow and step, and reviewed as a change to
//! the stage.

use serde_json::Value;

use crate::finding::Finding;
use crate::release::{LINT, parsed};

/// One admitted reach of the context `secrets`.
pub struct Reach {
    /// The workflow, from the root.
    pub workflow: &'static str,
    /// The job.
    pub job: &'static str,
    /// The step's `id`.
    pub step: &'static str,
    /// The key of the step, as a JSON pointer.
    pub key: &'static str,
    /// The expression that is the key's whole value.
    pub expression: &'static str,
}

/// One admitted use of a minted token.
pub struct Use {
    /// The workflow, from the root.
    pub workflow: &'static str,
    /// The job.
    pub job: &'static str,
    /// The step that mints the token, by its `id`.
    pub from: &'static str,
    /// The step that uses it, by its `id`.
    pub to: &'static str,
    /// The key of that step, as a JSON pointer, whose whole value is the
    /// token.
    pub key: &'static str,
    /// The expression that reaches the token.
    pub expression: &'static str,
}

/// The release App's key, reached by the step that mints its token, in the
/// job that makes the release and in the job that rehearses its tag; and the
/// semantic tier's key, perch's, reached by the one step that asks perch.
pub const SECRETS: [Reach; 3] = [
    Reach {
        workflow: ".github/workflows/release.yml",
        job: "publish-github",
        step: "app",
        key: "/with/private-key",
        expression: "${{ secrets.RELEASE_APP_PEM }}",
    },
    Reach {
        workflow: ".github/workflows/release.yml",
        job: "rehearse-tag",
        step: "app",
        key: "/with/private-key",
        expression: "${{ secrets.RELEASE_APP_PEM }}",
    },
    Reach {
        workflow: ".github/workflows/semantic.yml",
        job: "semantic",
        step: "ask",
        key: "/env/PERCH_API_KEY",
        expression: "${{ secrets.PERCH_API_KEY }}",
    },
];

/// The release App's token, handed to the one step of each job that uses it.
pub const TOKENS: [Use; 2] = [
    Use {
        workflow: ".github/workflows/release.yml",
        job: "publish-github",
        from: "app",
        to: "release",
        key: "/env/GH_TOKEN",
        expression: "${{ steps.app.outputs.token }}",
    },
    Use {
        workflow: ".github/workflows/release.yml",
        job: "rehearse-tag",
        from: "app",
        to: "tag",
        key: "/env/GH_TOKEN",
        expression: "${{ steps.app.outputs.token }}",
    },
];

/// The action that mints a token from a stored key, by name.
pub const MINT: &str = "actions/create-github-app-token";

/// Whether a step uses the action that mints a token.
fn mints(step: &Value) -> bool {
    step.get("uses")
        .and_then(Value::as_str)
        .is_some_and(|uses| uses.split_once('@').map_or(uses, |(named, _)| named) == MINT)
}

/// The step of `job` whose `id` is `id`, in a mutable document.
fn step_of<'a>(document: &'a mut Value, job: &str, id: &str) -> Option<&'a mut Value> {
    document
        .pointer_mut(&format!("/jobs/{job}/steps"))
        .and_then(Value::as_array_mut)?
        .iter_mut()
        .find(|step| step.get("id").and_then(Value::as_str) == Some(id))
}

/// The document of the file `path` with each admitted value of [`SECRETS`]
/// and [`TOKENS`] taken out, so that what reaches a secret or a token beside
/// them is all that is left to read.
#[must_use]
pub fn without_admitted(path: &str, document: &Value) -> Value {
    let mut stripped = document.clone();
    let places = SECRETS
        .iter()
        .map(|row| (row.workflow, row.job, row.step, row.key, row.expression))
        .chain(
            TOKENS
                .iter()
                .map(|row| (row.workflow, row.job, row.to, row.key, row.expression)),
        );
    for (workflow, job, step, key, expression) in places {
        if workflow != path {
            continue;
        }
        if let Some(value) =
            step_of(&mut stripped, job, step).and_then(|step| step.pointer_mut(key))
            && value.as_str() == Some(expression)
        {
            *value = Value::Null;
        }
    }
    stripped
}

/// The finding of each step of `files` that mints a token from a stored key
/// and that [`SECRETS`] does not name, and of each reach of a minted token
/// beside the places of [`TOKENS`].
#[must_use]
pub fn minted(files: &[(String, String)]) -> Vec<Finding> {
    let mut found = Vec::new();
    for (path, text) in files {
        let Ok(document) = parsed::document(text) else {
            continue;
        };
        let stripped = without_admitted(path, &document);
        for (name, job) in parsed::jobs(&stripped) {
            let line = parsed::line_of_job(text, name);
            let minting: Vec<&str> = parsed::steps(job)
                .iter()
                .filter(|step| mints(step))
                .map(|step| step.get("id").and_then(Value::as_str).unwrap_or_default())
                .collect();
            for id in &minting {
                let stated = SECRETS
                    .iter()
                    .any(|row| row.workflow == path && row.job == name && row.step == *id);
                if !stated {
                    found.push(Finding::new(
                        LINT,
                        path,
                        line,
                        &format!("The job `{name}` of `{path}` mints a token with `{MINT}` in the step `{id}`, which `SECRETS` of `tools/xtask/src/release/guarded/minted.rs` does not name, and no step mints a token but those it names"),
                        "Take the step out; a token the release needs is stated, with the key it reaches, as a row of `SECRETS` and of `TOKENS`.",
                    ));
                }
            }
            if minting.is_empty() {
                continue;
            }
            let mut expressions: Vec<&str> = super::reach::values(job)
                .into_iter()
                .flat_map(parsed::spans)
                .collect();
            expressions.extend(
                parsed::conditions(job)
                    .into_iter()
                    .flat_map(parsed::condition),
            );
            let reached = expressions.iter().find(|expression| {
                parsed::heads(expression).into_iter().any(|(head, rest)| {
                    head.eq_ignore_ascii_case("steps")
                        && super::reach::member(rest).is_none_or(|id| {
                            minting
                                .iter()
                                .any(|minted| minted.eq_ignore_ascii_case(&id))
                        })
                })
            });
            if let Some(expression) = reached {
                found.push(Finding::new(
                    LINT,
                    path,
                    line,
                    &format!("The job `{name}` of `{path}` reaches a minted token in `{}`, beside the places that `TOKENS` of `tools/xtask/src/release/guarded/minted.rs` states, and a token goes nowhere else: not to a `run`, an output, another step's input or an artefact", expression.trim()),
                    "Hand the token to the one step that uses it, as the whole value of the key `TOKENS` names.",
                ));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::minted;

    /// The case's job that makes the release: the mint, and the step that
    /// uses the token.
    const RELEASE: &str = "jobs:\n  publish-github:\n    steps:\n      - id: app\n        uses: actions/create-github-app-token@abc\n        with:\n          private-key: ${{ secrets.RELEASE_APP_PEM }}\n      - id: release\n        env:\n          GH_TOKEN: ${{ steps.app.outputs.token }}\n          TAG: v1\n        run: gh release create \"$TAG\"\n";

    /// The messages of the findings of `text` as the release's workflow, or
    /// at `path`.
    fn said(path: &str, text: &str) -> Vec<String> {
        minted(&[(path.to_owned(), text.to_owned())])
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    /// Only the steps `SECRETS` names mint a token, and the token goes only
    /// where `TOKENS` states.
    ///
    /// Scenario: the release's job that mints the App's token and hands it to
    /// the step that makes the release; then, each apart: the token printed
    /// in that step's `run`; written to the job's outputs; handed to another
    /// step's input; read through `toJSON(steps)`; a second step minting a
    /// token; the mint alone in another workflow; and the token handed on
    /// with text around it.
    ///
    /// Expected behavior:
    /// - the job gives no finding;
    /// - each change gives exactly one finding, whose message opens as the
    ///   one beside it in the table.
    #[test]
    fn only_the_stated_steps_mint_and_the_token_goes_only_where_stated() {
        let release = ".github/workflows/release.yml";
        assert_eq!(said(release, RELEASE), Vec::<String>::new());
        let reaches =
            "The job `publish-github` of `.github/workflows/release.yml` reaches a minted token in";
        let cases = [
            (release, RELEASE.replace("run: gh release create \"$TAG\"", "run: echo ${{ steps.app.outputs.token }}"), reaches),
            (release, RELEASE.replace("  publish-github:\n", "  publish-github:\n    outputs:\n      token: ${{ steps.app.outputs.token }}\n"), reaches),
            (release, format!("{RELEASE}      - uses: actions/checkout@abc\n        with:\n          token: ${{{{ steps.app.outputs.token }}}}\n"), reaches),
            (release, RELEASE.replace("          TAG: v1\n", "          TAG: ${{ toJSON(steps) }}\n"), reaches),
            (release, format!("{RELEASE}      - id: again\n        uses: actions/create-github-app-token@abc\n"), "The job `publish-github` of `.github/workflows/release.yml` mints a token with `actions/create-github-app-token` in the step `again`"),
            (".github/workflows/extra.yml", RELEASE.split("      - id: release\n").next().unwrap_or_default().to_owned(), "The job `publish-github` of `.github/workflows/extra.yml` mints a token with `actions/create-github-app-token` in the step `app`"),
            (release, RELEASE.replace("GH_TOKEN: ${{ steps.app.outputs.token }}", "GH_TOKEN: x${{ steps.app.outputs.token }}"), reaches),
        ];
        for (path, text, words) in cases {
            let found = said(path, &text);
            assert_eq!(found.len(), 1, "{words}: {found:?}");
            assert!(found[0].starts_with(words), "{words}: {found:?}");
        }
    }
}
