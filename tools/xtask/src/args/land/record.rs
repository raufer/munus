// SPDX-License-Identifier: Apache-2.0
//! Check 4: a record of acceptance names the head.
//!
//! `docs/review.md` says what a record is, and gives its first line, which
//! is all that `land` reads of one ([`named`]):
//!
//! ```text
//! line   = "Accepted at " commit tail
//! commit = a full id as git prints one, forty hexadecimal characters in
//!          lower case, alone or between two backticks
//! tail   = nothing, or text that opens with no letter and no digit
//! ```
//!
//! So a shorter id names nothing, and neither does a longer run of
//! hexadecimal characters, an id in upper case, nor any line but a
//! comment's first: a comment that opens with an empty line holds no
//! record. The record that counts is a comment whose first line names the
//! head, whole, posted by a member or an owner of the repository and never
//! edited: a comment edited after it was posted may name a commit that
//! nobody accepted, whoever edited it, and a stranger's names nothing. What
//! the line shows is that page's to say.

use crate::changed::full_id;
use crate::finding::Finding;

use super::github::{Association, Comment, Pull};
use super::places::{self, Pages};
use super::{LINT, STANDARD};

/// The words that open a record's first line.
pub const OPENS: &str = "Accepted at ";

/// Returns whether an account that is this to the repository may post a
/// record: a member or an owner, and no one else.
fn posts(association: &Association) -> bool {
    match association {
        Association::Member | Association::Owner => true,
        Association::Collaborator
        | Association::Contributor
        | Association::FirstTimeContributor
        | Association::FirstTimer
        | Association::Mannequin
        | Association::Stranger
        | Association::Unknown(_) => false,
    }
}

/// Returns the commit that `line`, the first line of a comment, names as
/// accepted, or none when it is no record's first line.
#[must_use]
pub fn named(line: &str) -> Option<&str> {
    let rest = line.strip_prefix(OPENS)?;
    let (rest, spanned) = rest
        .strip_prefix('`')
        .map_or((rest, false), |inner| (inner, true));
    let commit = rest.get(..40)?;
    let tail = rest.get(40..)?;
    if !full_id(commit) {
        return None;
    }
    let closed = if spanned {
        tail.starts_with('`')
    } else {
        !tail.starts_with(|next: char| next.is_alphanumeric())
    };
    closed.then_some(commit)
}

/// Returns the commit that the comment's first line names.
fn names(comment: &Comment) -> Option<&str> {
    named(comment.body.lines().next()?.trim_end())
}

/// Returns the refusal of a pull request whose head no record names.
#[must_use]
pub fn check(pull: &Pull, pages: &Pages<'_>) -> Option<Finding> {
    let head = pull.head.as_str();
    let naming: Vec<&Comment> = pull
        .comments
        .iter()
        .filter(|comment| names(comment) == Some(head))
        .collect();
    let posted = |comment: &&Comment| posts(&comment.association);
    if naming
        .iter()
        .any(|comment| posted(comment) && !comment.edited)
    {
        return None;
    }
    let what = if let Some(stranger) = naming.iter().find(|comment| !posted(comment)) {
        format!(
            "The record that names the head `{head}` of the pull request #{} was posted by `{}`, who is no member or owner of the repository",
            pull.number, stranger.author
        )
    } else if !naming.is_empty() {
        format!(
            "The record that names the head `{head}` of the pull request #{} was edited after it was posted, so it does not show what was accepted",
            pull.number
        )
    } else if let Some(other) = pull.comments.iter().rev().find_map(names) {
        format!(
            "No record of acceptance names the head `{head}` of the pull request #{}: the latest record names `{other}`",
            pull.number
        )
    } else {
        format!(
            "No record of acceptance names the head `{head}` of the pull request #{}",
            pull.number
        )
    };
    Some(pages.finding(
        LINT,
        &places::THE_RECORD,
        &what,
        &format!(
            "Read what changed since the commit that was accepted, then post a record for the head as a comment of its own, whose first line is `{OPENS}{head}`, as `{STANDARD}` says."
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::named;

    /// A full id of forty hexadecimal characters.
    const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

    /// A record's first line names a commit by its full id, alone or in a code span, with a free tail.
    ///
    /// Scenario: first lines of comments, each built round one full id of
    /// forty hexadecimal characters. What varies is the line: the id alone;
    /// in a code span; in a code span with words after it; alone with a comma
    /// and words after it; alone with a full stop.
    ///
    /// Expected behavior:
    /// - each line names the id.
    #[test]
    fn a_first_line_names_a_commit_by_its_full_id_alone_or_in_a_code_span() {
        for line in [
            format!("Accepted at {COMMIT}"),
            format!("Accepted at `{COMMIT}`"),
            format!("Accepted at `{COMMIT}`, read by an agent that wrote none of it."),
            format!("Accepted at {COMMIT}, read by an agent."),
            format!("Accepted at {COMMIT}."),
        ] {
            assert_eq!(named(&line), Some(COMMIT), "{line}");
        }
    }

    /// A line that names no full id, or that does not open as a record does, names nothing.
    ///
    /// Scenario: first lines that only resemble a record's. What varies is
    /// the line: an id of seven characters, alone and in a code span; an id
    /// of thirty-nine; a run of forty-one hexadecimal characters; forty
    /// characters of which one is no hexadecimal digit; the id in upper
    /// case, alone and in a code span; an id followed at once by a word; a
    /// code span that never closes; words before `Accepted at`; `accepted at`
    /// in lower case; two spaces before the id; and the empty line.
    ///
    /// Expected behavior:
    /// - no line names a commit.
    #[test]
    fn a_line_with_no_full_id_or_another_opening_names_nothing() {
        let short = COMMIT.get(..7).unwrap_or_default();
        let nearly = COMMIT.get(..39).unwrap_or_default();
        for line in [
            format!("Accepted at {short}"),
            format!("Accepted at `{short}`"),
            format!("Accepted at {nearly}"),
            format!("Accepted at {COMMIT}0"),
            format!("Accepted at {nearly}g"),
            format!("Accepted at {}", COMMIT.to_uppercase()),
            format!("Accepted at `{}`", COMMIT.to_uppercase()),
            format!("Accepted at {COMMIT}read"),
            format!("Accepted at `{COMMIT}"),
            format!("The change is Accepted at {COMMIT}"),
            format!("accepted at {COMMIT}"),
            format!("Accepted at  {COMMIT}"),
            String::new(),
        ] {
            assert_eq!(named(&line), None, "{line}");
        }
    }
}
