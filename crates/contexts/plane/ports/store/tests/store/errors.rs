// SPDX-License-Identifier: Apache-2.0
//! The error's codes: one for each member, stable, each a condition's name.

use std::collections::BTreeSet;

use munus_store::kept::export::Kind;
use munus_store::{Cause, Code, Error};

/// Every member with its code, in the order of the sum: the codes a caller and a log rely on.
const CODES: [(Error, &str); 15] = [
    (Error::NotBuilt, "not_built"),
    (Error::Unavailable, "unavailable"),
    (Error::Unreadable, "unreadable"),
    (Error::StaleEra, "stale_era"),
    (Error::EmptyStep, "empty_step"),
    (Error::NotNext, "not_next"),
    (Error::TimeBehind, "time_behind"),
    (Error::IdRecorded, "id_recorded"),
    (Error::MadeTwice, "made_twice"),
    (Error::NotEmpty, "not_empty"),
    (Error::AdvanceBehind, "advance_behind"),
    (Error::TooLarge, "too_large"),
    (Error::OtherFormat(1), "other_format"),
    (Error::Incomplete(Kind::Begun), "incomplete"),
    (
        Error::Unusable(Cause::Full(Code::Sqlite("SQLITE_FULL"))),
        "unusable",
    ),
];

/// Returns the member's place in the order of the sum; it names every member, so that a member
/// added to the sum stops this test's build until the list and the codes say it.
const fn place(member: Error) -> usize {
    match member {
        Error::NotBuilt => 0,
        Error::Unavailable => 1,
        Error::Unreadable => 2,
        Error::StaleEra => 3,
        Error::EmptyStep => 4,
        Error::NotNext => 5,
        Error::TimeBehind => 6,
        Error::IdRecorded => 7,
        Error::MadeTwice => 8,
        Error::NotEmpty => 9,
        Error::AdvanceBehind => 10,
        Error::TooLarge => 11,
        Error::OtherFormat(_) => 12,
        Error::Incomplete(_) => 13,
        Error::Unusable(_) => 14,
    }
}

/// Every member of the error has its own code, which does not change.
///
/// Scenario: the port's one error, each member a condition with a stable code (§13 for
/// `not_built`).
///
/// Expected behavior:
/// - the list of every member is the fifteen members, in the order of the sum, each once, each at
///   its place;
/// - each member's code is the one it has always had.
#[test]
fn every_member_of_the_error_has_its_own_code_which_does_not_change() {
    let members: Vec<Error> = CODES.iter().map(|(member, _)| *member).collect();

    let codes: Vec<(Error, &str)> = Error::ALL
        .iter()
        .map(|member| (*member, member.code()))
        .collect();

    assert_eq!(Error::ALL, members.as_slice());
    assert_eq!(
        Error::ALL
            .iter()
            .map(|member| place(*member))
            .collect::<Vec<_>>(),
        (0..CODES.len()).collect::<Vec<_>>()
    );
    assert_eq!(codes, CODES.to_vec());
}

/// The codes are distinct names in lower snake case, and so are the messages.
///
/// Scenario: every member of the port's error, its code and its message.
///
/// Expected behavior:
/// - no two members share a code, or a message;
/// - each code is lower-case letters joined by single underscores;
/// - each message is a clause that opens in lower case and ends with no full stop.
#[test]
fn the_codes_are_distinct_names_in_lower_snake_case_and_so_are_the_messages() {
    let codes: BTreeSet<&str> = Error::ALL.iter().map(|member| member.code()).collect();
    let messages: BTreeSet<String> = Error::ALL.iter().map(ToString::to_string).collect();

    assert_eq!(
        (codes.len(), messages.len()),
        (Error::ALL.len(), Error::ALL.len())
    );
    for code in &codes {
        assert!(
            code.split('_')
                .all(|word| !word.is_empty()
                    && word.chars().all(|letter| letter.is_ascii_lowercase())),
            "`{code}` is lower-case words joined by single underscores"
        );
    }
    for message in &messages {
        assert!(
            message.starts_with(|letter: char| letter.is_ascii_lowercase())
                && !message.ends_with('.'),
            "`{message}` opens in lower case and ends with no full stop"
        );
    }
}

/// No member of the error displays its code: each displays its message.
///
/// Scenario: every member of the port's error, as it is displayed, beside its code.
///
/// Expected behavior:
/// - no member's display is its code;
/// - every member's display holds a space, as a clause does and a code never does.
#[test]
fn no_member_of_the_error_displays_its_code() {
    let shown: Vec<(String, &str)> = Error::ALL
        .iter()
        .map(|member| (member.to_string(), member.code()))
        .collect();

    assert!(
        shown.iter().all(|(display, code)| display != code),
        "no display is its code: {shown:?}"
    );
    assert!(
        shown.iter().all(|(display, _)| display.contains(' ')),
        "every display holds a space: {shown:?}"
    );
}

/// Each cause of a store that cannot be used has its own word and message, and the error's display
/// names the cause and the database's own code.
///
/// Scenario: every cause, each with a code; the error `unusable` of a full volume named by each
/// kind of code: SQLite's, a SQLSTATE of Postgres, the system's kind, and the driver's own.
///
/// Expected behavior:
/// - the words are the six, in the order of the sum, each lower-case words joined by underscores;
/// - each cause's display is its own, and ends with its code in brackets;
/// - each error displays the store's clause, the cause's message and the code, asserted whole.
#[test]
fn each_cause_has_its_own_word_and_the_error_names_it_with_its_code() {
    let words: Vec<&str> = Cause::ALL.iter().map(|cause| cause.word()).collect();
    let shown: BTreeSet<String> = Cause::ALL.iter().map(ToString::to_string).collect();
    let codes = [
        Code::Sqlite("SQLITE_FULL"),
        Code::Sqlstate(*b"53100"),
        Code::System(std::io::ErrorKind::StorageFull),
        Code::Driver("QueryReturnedNoRows"),
    ];

    let displayed: Vec<String> = (codes.iter())
        .map(|code| Error::Unusable(Cause::Full(*code)).to_string())
        .collect();

    assert_eq!(
        words,
        [
            "full",
            "read_only",
            "corrupt",
            "unopenable",
            "io",
            "unexpected"
        ]
    );
    assert_eq!(shown.len(), Cause::ALL.len());
    assert!(
        (Cause::ALL.iter())
            .all(|cause| cause.to_string().ends_with(&format!("({})", cause.code()))),
        "{shown:?}"
    );
    let full = "the store cannot be used as it stands: the volume that holds it, or this user's \
                quota on it, is full";
    assert_eq!(
        displayed,
        [
            format!("{full} (SQLITE_FULL)"),
            format!("{full} (SQLSTATE 53100)"),
            format!("{full} (the system's `StorageFull`)"),
            format!("{full} (the driver's `QueryReturnedNoRows`)"),
        ]
    );
}
