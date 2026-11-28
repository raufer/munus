// SPDX-License-Identifier: Apache-2.0
//! Check 4: a record of acceptance names the head, in a comment that a
//! member or an owner posted and nobody edited.
//!
//! The record is the recorded comment of a merged pull request. A comment
//! that was edited after it was posted reads `includesCreatedEdit: true`, as
//! most comments of the repository's pull requests do; here that value is
//! set on the record by hand. A comment from an account that is no member
//! was not there to record: its `authorAssociation` is set by hand.

use xtask::finding::Exit;

use crate::fake::run;
use crate::{HEAD, LAND, Said, Viewed, key, landable, record, refusal};

/// The move that clears every refusal of the record.
fn the_move() -> String {
    format!(
        "Read what changed since the commit that was accepted, then post a record for the head as a comment of its own, whose first line is `Accepted at {HEAD}`, as `docs/review.md` says."
    )
}

/// Returns the machine on which the pull request merges, with these
/// comments in place of its record.
fn commented(comments: Vec<Said>) -> crate::fake::Fake {
    landable().answering(
        key::VIEW,
        Viewed {
            comments,
            ..Viewed::default()
        }
        .printed(),
    )
}

/// Returns a comment of the owner's, never edited, with `body`.
fn said(body: &str) -> Said {
    Said {
        body: body.to_owned(),
        ..record(HEAD)
    }
}

/// A pull request whose head no record names is refused, and the refusal says which commit the latest record names.
///
/// Scenario: the machine on which the pull request merges, with its
/// comments replaced. What varies is the comments: none; one that is no
/// record; and a record of an earlier commit followed by a comment that is
/// no record.
///
/// Expected behavior:
/// - each exits 1 with one finding at `docs/review.md`, with the move that
///   posts a record for the head;
/// - the first two say that no record of acceptance names the head;
/// - the third says so and names the commit that the latest record names;
/// - none is merged.
#[test]
fn a_head_that_no_record_names_is_refused_and_the_latest_record_s_commit_is_said() {
    let earlier = "7777777777777777777777777777777777777777";
    let none = format!("No record of acceptance names the head `{HEAD}` of the pull request #12.");
    let cases = [
        (Vec::new(), none.clone()),
        (vec![said("The second commit reads well.")], none),
        (
            vec![record(earlier), said("A commit was pushed since.")],
            format!(
                "No record of acceptance names the head `{HEAD}` of the pull request #12: the latest record names `{earlier}`."
            ),
        ),
    ];
    for (comments, what) in cases {
        let fake = commented(comments);

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Findings);
        assert_eq!(run.out, [refusal("docs/review.md:1", &what, &the_move())]);
        assert!(!fake.ran(key::MERGE));
    }
}

/// A line that names less than the head's full id, or names it below a comment's first line, is no record of it.
///
/// Scenario: the machine on which the pull request merges, with its record
/// replaced by one comment. What varies is the comment: its first line names
/// the first seven characters of the head, in a code span; its first line
/// names the first thirty-nine; its second line, under a line of thanks, is
/// a record's first line whole; and the same under a first line that is
/// empty, and under one of spaces alone.
///
/// Expected behavior:
/// - each exits 1 with the finding that no record of acceptance names the
///   head;
/// - none is merged.
#[test]
fn a_shorter_id_and_a_line_below_the_first_are_no_record_of_the_head() {
    let short: String = HEAD.chars().take(7).collect();
    let nearly: String = HEAD.chars().take(39).collect();
    for body in [
        format!("Accepted at `{short}`"),
        format!("Accepted at {nearly}"),
        format!("Thanks for the read.\nAccepted at `{HEAD}`"),
        format!("\nAccepted at `{HEAD}`"),
        format!("   \nAccepted at `{HEAD}`"),
    ] {
        let fake = commented(vec![said(&body)]);

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Findings, "{body}");
        assert_eq!(
            run.out,
            [refusal(
                "docs/review.md:1",
                &format!(
                    "No record of acceptance names the head `{HEAD}` of the pull request #12."
                ),
                &the_move()
            )]
        );
        assert!(!fake.ran(key::MERGE), "{body}");
    }
}

/// A line that names the head in upper case is no record of it.
///
/// Scenario: a pull request whose head's id holds letters, on the machine
/// on which a pull request merges; its one comment's first line is a
/// record's, with that id written in upper case.
///
/// Expected behavior:
/// - `land` exits 1 with the finding that no record of acceptance names the
///   head, and names no commit as the latest record's, since the line is no
///   record's first line;
/// - nothing is merged.
#[test]
fn a_line_that_names_the_head_in_upper_case_is_no_record_of_it() {
    let head = "abcdef0123456789abcdef0123456789abcdef01";
    let viewed = Viewed {
        head,
        comments: vec![said(&format!("Accepted at `{}`", head.to_uppercase()))],
        ..Viewed::default()
    };
    let fake = landable().answering(key::VIEW, viewed.printed());

    let run = run(LAND, &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [refusal(
            "docs/review.md:1",
            &format!("No record of acceptance names the head `{head}` of the pull request #12."),
            &format!(
                "Read what changed since the commit that was accepted, then post a record for the head as a comment of its own, whose first line is `Accepted at {head}`, as `docs/review.md` says."
            )
        )]
    );
    assert!(!fake.ran(key::MERGE));
}

/// A record that was edited after it was posted is refused, whoever posted it.
///
/// Scenario: the machine on which the pull request merges, but the comment
/// whose first line names the head was edited after it was posted. What
/// varies is what its author is to the repository: a member, and an owner.
///
/// Expected behavior:
/// - each exits 1 with one finding at `docs/review.md` that says the record
///   was edited after it was posted and so does not show what was accepted;
/// - neither is merged.
#[test]
fn a_record_that_was_edited_after_it_was_posted_is_refused_whoever_posted_it() {
    for association in ["MEMBER", "OWNER"] {
        let fake = commented(vec![Said {
            association,
            edited: true,
            ..record(HEAD)
        }]);

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Findings, "{association}");
        assert_eq!(
            run.out,
            [refusal(
                "docs/review.md:1",
                &format!(
                    "The record that names the head `{HEAD}` of the pull request #12 was edited after it was posted, so it does not show what was accepted."
                ),
                &the_move()
            )]
        );
        assert!(!fake.ran(key::MERGE), "{association}");
    }
}

/// A record from an account that is no member or owner of the repository is refused.
///
/// Scenario: the machine on which the pull request merges, with its record
/// replaced by the same line from another account. What varies is what that
/// account is to the repository: nothing (`NONE`), someone who once
/// contributed (`CONTRIBUTOR`), someone invited to work on it
/// (`COLLABORATOR`), and `TRIAGE`, a text GitHub does not give today.
///
/// Expected behavior:
/// - each exits 1 with one finding at `docs/review.md` that names the
///   account and says it is no member or owner of the repository;
/// - none is merged.
#[test]
fn a_record_from_an_account_that_is_no_member_or_owner_is_refused() {
    for association in ["NONE", "CONTRIBUTOR", "COLLABORATOR", "TRIAGE"] {
        let fake = commented(vec![Said {
            login: "stranger",
            association,
            ..record(HEAD)
        }]);

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Findings, "{association}");
        assert_eq!(
            run.out,
            [refusal(
                "docs/review.md:1",
                &format!(
                    "The record that names the head `{HEAD}` of the pull request #12 was posted by `stranger`, who is no member or owner of the repository."
                ),
                &the_move()
            )]
        );
        assert!(!fake.ran(key::MERGE), "{association}");
    }
}

/// A record names the head alone or in a code span, from a member or an owner, among other comments.
///
/// Scenario: the machine on which the pull request merges, with its
/// comments replaced. What varies is the record: the head's full id alone on
/// the first line, posted by an owner of the repository; and the id in a
/// code span with words after it, posted by a member, after a record of an
/// earlier commit and a stranger's comment that names the head.
///
/// Expected behavior:
/// - each exits 0;
/// - each asks GitHub for the merge.
#[test]
fn a_record_names_the_head_alone_or_in_a_code_span_from_a_member_or_an_owner() {
    let bare = Said {
        association: "OWNER",
        ..said(&format!("Accepted at {HEAD}"))
    };
    let stranger = Said {
        login: "stranger",
        association: "NONE",
        ..record(HEAD)
    };
    let earlier = record("7777777777777777777777777777777777777777");
    for comments in [vec![bare], vec![earlier, stranger, record(HEAD)]] {
        let fake = commented(comments);

        let run = run(LAND, &fake);

        assert_eq!(run.exit, Exit::Clean);
        assert!(fake.ran(key::MERGE));
    }
}
