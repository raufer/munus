// SPDX-License-Identifier: Apache-2.0
//! Starts that race on one directory keep one token, and a start cut short
//! leaves nothing that the next one reads.

use std::fs;
use std::sync::Barrier;
use std::thread;

use munus_cli::serve::Token;

use super::fresh;
use super::kept::{KEPT, file, mode, state};
use crate::planted::Failed;

/// How many directories the starts race on, one after the other.
const ROUNDS: usize = 40;

/// How many starts race on each directory.
const STARTS: usize = 8;

/// Starts that race on one missing directory keep one token, and none is refused.
///
/// Scenario: forty directories of the test's own that do not exist, each given to eight
/// starts on threads of their own, released together, that keep their token there.
///
/// Expected behavior:
/// - no start is refused;
/// - the eight starts on one directory give one token, the one its file `token` holds, whole;
/// - the directory then holds that file alone, with the mode `0600`, and no draft.
#[test]
fn starts_that_race_on_one_missing_directory_keep_one_token_and_none_is_refused()
-> Result<(), Failed> {
    for round in 0..ROUNDS {
        let directory = fresh(&format!("serve-race-{round}"))?;
        let gate = Barrier::new(STARTS);
        let ended = thread::scope(|scope| {
            let starts: Vec<_> = (0..STARTS)
                .map(|_| {
                    scope.spawn(|| {
                        gate.wait();
                        Token::kept(&directory)
                    })
                })
                .collect();
            starts
                .into_iter()
                .map(thread::ScopedJoinHandle::join)
                .collect::<Vec<_>>()
        });
        let mut tokens = Vec::new();
        for start in ended {
            tokens.push(start.map_err(|_| "a start's thread ended")??);
        }
        let first = tokens.first().ok_or("eight starts")?;
        assert!(tokens.iter().all(|token| token == first), "round {round}");
        assert_eq!(
            state(&directory)?,
            [format!(
                "token file 600 {:?}",
                format!("{}\n", first.as_str())
            )],
            "round {round}"
        );
    }
    Ok(())
}

/// What a start cut short leaves is read by no other start.
///
/// Scenario: two directories of the test's own, of `0700`, each as a start killed before it
/// removed its draft would leave it: in one, no token, and three drafts, one empty, one with
/// the first eight characters of a token and one with a token whole; in the other, a token
/// whole that was linked from a draft still beside it. Each is given to a start.
///
/// Expected behavior:
/// - on the first, the start makes a token of its own, kept whole in `token`, and leaves the
///   three drafts as they were;
/// - on the second, the start gives the token that was linked, and leaves both files as they
///   were.
#[test]
fn what_a_start_cut_short_leaves_is_read_by_no_other_start() -> Result<(), Failed> {
    let drafts = fresh("serve-cut-drafts")?;
    fs::create_dir_all(&drafts)?;
    mode(&drafts, 0o700)?;
    for (name, text) in [
        ("token.draft.0000000000000001", ""),
        ("token.draft.0000000000000002", "dev_0123"),
        ("token.draft.0000000000000003", &format!("{KEPT}\n")),
    ] {
        file(&drafts.join(name), text, 0o600)?;
    }
    let before = state(&drafts)?;
    let made = Token::kept(&drafts)?;
    assert_ne!(made.as_str(), KEPT);
    let mut after = before;
    after.insert(
        0,
        format!("token file 600 {:?}", format!("{}\n", made.as_str())),
    );
    assert_eq!(state(&drafts)?, after);

    let linked = fresh("serve-cut-linked")?;
    fs::create_dir_all(&linked)?;
    mode(&linked, 0o700)?;
    file(
        &linked.join("token.draft.0000000000000001"),
        &format!("{KEPT}\n"),
        0o600,
    )?;
    fs::hard_link(
        linked.join("token.draft.0000000000000001"),
        linked.join("token"),
    )?;
    let before = state(&linked)?;
    assert_eq!(Token::kept(&linked)?.as_str(), KEPT);
    assert_eq!(state(&linked)?, before);
    Ok(())
}
