// SPDX-License-Identifier: Apache-2.0
//! Checks 1 to 3: which pull request this is, and whose.
//!
//! `land` merges an open pull request against `main` that a code owner or
//! Dependabot opened. The code owners are read from `.github/CODEOWNERS` of
//! the checkout, which check 0 holds to `main`'s: the tool names no one. A
//! login is compared whole with an owner's name. A change from anyone else
//! is left, as the sixth step of `CONTRIBUTING.md` says of a change from a
//! person outside, and so is a change to the release's signers, as
//! `GOVERNANCE.md` says. A fork is not the test: Dependabot's branch is
//! in the repository, and what counts is who opened the change.
//!
//! A draft is refused, and `land` marks nothing ready: the fifth step of
//! `CONTRIBUTING.md` says how long a pull request is a draft.

use crate::ci::held;
use crate::finding::Finding;
use crate::release::signers::SIGNERS;

use super::github::{Author, Changed, Pull, State};
use super::places::{self, Pages};
use super::{LINT, MAIN, RULE, STEPS, refusal};

/// The login that `gh` gives Dependabot, GitHub's own app.
pub const DEPENDABOT: &str = "app/dependabot";

/// Returns whether `author` is Dependabot: the app, and no account that
/// only bears its name.
#[must_use]
pub fn dependabot(author: &Author) -> bool {
    author.bot && author.login == DEPENDABOT
}

/// Returns the refusal of a pull request that is not open, or not against
/// `main`.
#[must_use]
pub fn open(pull: &Pull, pages: &Pages<'_>) -> Option<Finding> {
    let number = pull.number;
    match &pull.state {
        State::Open => {}
        State::Closed | State::Merged | State::Unknown(_) => {
            return Some(pages.finding(
                LINT,
                &places::AGAINST_MAIN,
                &format!(
                    "The pull request #{number} is `{}`, and only an open one merges",
                    pull.state.said()
                ),
                "Give `land` the number of an open pull request.",
            ));
        }
    }
    (pull.base != MAIN).then(|| {
        pages.finding(
            LINT,
            &places::AGAINST_MAIN,
            &format!(
                "The pull request #{number} is against `{}`, and `land` merges into `{MAIN}` alone",
                pull.base
            ),
            &format!("Open the change against `{MAIN}`."),
        )
    })
}

/// Returns the refusal of a pull request that neither a code owner, by the
/// code-owners file whose text is `owners`, nor Dependabot opened.
#[must_use]
pub fn author(pull: &Pull, owners: &str, pages: &Pages<'_>) -> Option<Finding> {
    let login = &pull.author.login;
    let owner = !pull.author.bot
        && held::owners(owners).iter().any(|owner| {
            owner
                .strip_prefix('@')
                .is_some_and(|name| name.eq_ignore_ascii_case(login))
        });
    (!owner && !dependabot(&pull.author)).then(|| {
        pages.finding(
            LINT,
            &places::FROM_OUTSIDE,
            &format!(
                "The pull request #{} is from `{login}`, who is neither a code owner of `{}` nor Dependabot",
                pull.number,
                held::OWNERS
            ),
            &format!(
                "Leave it: a change from a person outside waits for the maintainer before an agent runs or lands it, as the sixth step of `{STEPS}` says."
            ),
        )
    })
}

/// Returns the refusal of a draft.
#[must_use]
pub fn draft(pull: &Pull, pages: &Pages<'_>) -> Option<Finding> {
    pull.draft.then(|| {
        pages.finding(
            LINT,
            &places::A_DRAFT,
            &format!("The pull request #{} is a draft", pull.number),
            &format!(
                "Mark it ready once it has been read: `gh pr ready {}`.",
                pull.number
            ),
        )
    })
}

/// Returns the refusal of a pull request that changes the release's signers,
/// a file renamed away from that path among them.
#[must_use]
pub fn signers(pull: &Pull, files: &[Changed]) -> Option<Finding> {
    files
        .iter()
        .flat_map(Changed::paths)
        .any(|path| path == SIGNERS)
        .then(|| {
            refusal(
                SIGNERS,
                1,
                &format!(
                    "The pull request #{} changes the release's signers, which wait for the maintainer in person",
                    pull.number
                ),
                &format!("Leave it to the maintainer, as `{RULE}` says under \"Who merges\"."),
            )
        })
}
