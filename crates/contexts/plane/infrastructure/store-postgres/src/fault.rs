// SPDX-License-Identifier: Apache-2.0
//! What a failure of Postgres answers (P33): a value read that does not hold what the store writes
//! is [`Error::Unreadable`]; a failure the server gives a SQLSTATE for is what [`CODES`] and
//! [`CLASSES`] sort it into, [`Error::Unavailable`] where the same call made again after a pause
//! can succeed with nobody acting, a lock waited for past the commit's timeout among them, and else
//! [`Error::Unusable`] for its cause, named by the SQLSTATE; and a failure of the connection
//! itself, which carries no SQLSTATE, is unavailable. A failure inside a transaction aborts it, so
//! its `COMMIT` rolls it back; a failure of the `COMMIT` itself may or may not have landed it, as
//! the port says. A SQLSTATE is sorted by its own row where it has one, and by its class, its first
//! two characters, otherwise; a class with no row is unexpected
//! (<https://www.postgresql.org/docs/current/errcodes-appendix.html>).

use store::{Cause, Code, Error};
use tokio_postgres::Row;
use tokio_postgres::types::FromSql;

/// What a SQLSTATE answers: none where time clears it, and else the cause it is sorted into.
type Sorted = Option<fn(Code) -> Cause>;

/// Each SQLSTATE the store sorts on its own, apart from its class.
pub(crate) const CODES: [(&str, Sorted); 15] = [
    ("25006", Some(Cause::ReadOnly)),
    ("40002", Some(Cause::Unexpected)),
    ("42501", Some(Cause::Unopenable)),
    ("53100", Some(Cause::Full)),
    ("53200", None),
    ("53300", None),
    ("55006", None),
    ("55P03", None),
    ("57014", None),
    ("57P01", None),
    ("57P02", None),
    ("57P03", None),
    ("57P04", Some(Cause::Unopenable)),
    ("XX001", Some(Cause::Corrupt)),
    ("XX002", Some(Cause::Corrupt)),
];

/// Each class the store sorts a SQLSTATE by where [`CODES`] holds no row of it.
pub(crate) const CLASSES: [(&str, Sorted); 9] = [
    ("08", None),
    ("28", Some(Cause::Unopenable)),
    ("3D", Some(Cause::Unopenable)),
    ("3F", Some(Cause::Unopenable)),
    ("40", None),
    ("53", None),
    ("57", None),
    ("58", Some(Cause::Io)),
    ("XX", Some(Cause::Unexpected)),
];

/// Returns what a failure of a statement answers: what its SQLSTATE is sorted into, and
/// unavailable for a failure of the connection, which carries none. What does not read back is
/// found by [`column`] and [`text`].
#[expect(
    clippy::needless_pass_by_value,
    reason = "`map_err` hands each failure over by value, and this is what it is handed to"
)]
pub(crate) fn fault(error: tokio_postgres::Error) -> Error {
    error
        .code()
        .map_or(Error::Unavailable, |state| sorted(state.code()))
}

/// Returns what the SQLSTATE `state` answers: its own row's, else its class's, else unexpected.
pub(crate) fn sorted(state: &str) -> Error {
    let row = |rows: &[(&str, Sorted)], key: &str| {
        (rows.iter())
            .find(|(held, _)| *held == key)
            .map(|(_, sorted)| *sorted)
    };
    let class = state.get(..2).unwrap_or_default();
    let sorted = row(&CODES, state)
        .or_else(|| row(&CLASSES, class))
        .unwrap_or(Some(Cause::Unexpected));
    let code = Code::Sqlstate(<[u8; 5]>::try_from(state.as_bytes()).unwrap_or(*b"?????"));
    sorted.map_or(Error::Unavailable, |cause| Error::Unusable(cause(code)))
}

/// Returns the value of a row's column, or [`Error::Unreadable`] where it is missing or does not
/// read as the type the store wrote.
pub(crate) fn column<'a, T: FromSql<'a>>(row: &'a Row, at: usize) -> Result<T, Error> {
    row.try_get(at).map_err(|_| Error::Unreadable)
}

/// Returns a key the store wrote as bytes, as the text it was made from.
pub(crate) fn text(bytes: Vec<u8>) -> Result<String, Error> {
    String::from_utf8(bytes).map_err(|_| Error::Unreadable)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use store::{Cause, Code, Error};

    use super::{CLASSES, CODES, sorted, text};

    /// The SQLSTATEs that time clears, each with its own row or by its class.
    const UNAVAILABLE: [&str; 15] = [
        "53200", "53300", "55006", "55P03", "57014", "57P01", "57P02", "57P03", "08000", "08003",
        "08006", "40001", "40P01", "53400", "57000",
    ];

    /// A SQLSTATE, with the cause it is sorted into.
    type Sorting = (&'static str, fn(Code) -> Cause);

    /// The SQLSTATEs that make the store unusable, each with its cause.
    const UNUSABLE: [Sorting; 16] = [
        ("25006", Cause::ReadOnly),
        ("40002", Cause::Unexpected),
        ("42501", Cause::Unopenable),
        ("53100", Cause::Full),
        ("57P04", Cause::Unopenable),
        ("XX001", Cause::Corrupt),
        ("XX002", Cause::Corrupt),
        ("28P01", Cause::Unopenable),
        ("3D000", Cause::Unopenable),
        ("3F000", Cause::Unopenable),
        ("58030", Cause::Io),
        ("XX000", Cause::Unexpected),
        ("23505", Cause::Unexpected),
        ("42P01", Cause::Unexpected),
        ("22P02", Cause::Unexpected),
        ("54000", Cause::Unexpected),
    ];

    /// Every SQLSTATE the store sorts, on its own or by its class, answers what its list says,
    /// named by it, and a class with no row is unexpected.
    ///
    /// Scenario: every SQLSTATE with a row of its own; one of each class with a row, past its own
    /// codes, or two where the class answers unavailable; and four of classes with no row,
    /// constraints, syntax and access, data and program limits. Each is run through the sorter and
    /// held against two lists of the test's own.
    ///
    /// Expected behavior:
    /// - a lost or refused connection, a serialization failure, a deadlock, a lock or a statement
    ///   past its timeout, a server shutting down or starting, and memory or connections spent
    ///   answer `unavailable`;
    /// - each other answers `unusable` for its cause, named `SQLSTATE` and its five characters: a
    ///   full disk (`53100`), a read-only transaction (`25006`), a role or a database refused or
    ///   gone, an input or output the server failed (`58030`), a corrupt page or index, and
    ///   anything else as unexpected;
    /// - the lists hold every row of the two tables.
    #[test]
    fn every_sqlstate_the_store_sorts_answers_what_its_list_says() {
        let mut expected: Vec<(&str, Error)> = (UNAVAILABLE.iter())
            .map(|state| (*state, Error::Unavailable))
            .collect();
        expected.extend(UNUSABLE.iter().map(|(state, cause)| {
            let code = Code::Sqlstate(<[u8; 5]>::try_from(state.as_bytes()).unwrap());
            (*state, Error::Unusable(cause(code)))
        }));

        let answered: Vec<(&str, Error)> = (expected.iter())
            .map(|(state, _)| (*state, sorted(state)))
            .collect();

        assert_eq!(answered, expected);
        let listed: BTreeSet<&str> = expected.iter().map(|(state, _)| *state).collect();
        let rows = CODES.iter().map(|(state, _)| *state);
        assert!(rows.into_iter().all(|state| listed.contains(state)));
        assert!((CLASSES.iter()).all(|(class, _)| {
            listed
                .iter()
                .any(|state| state.starts_with(class) && !CODES.iter().any(|(row, _)| row == state))
        }));
    }

    /// A key reads back as its text, and bytes that are no text do not read back.
    ///
    /// Scenario: the bytes of a key the store wrote, among them one that holds U+0000, and
    /// bytes that no text is made of.
    ///
    /// Expected behavior:
    /// - each key's bytes read back as its text, U+0000 included;
    /// - the bytes that are no text answer `unreadable`.
    #[test]
    fn a_key_reads_back_as_its_text_and_bytes_that_are_no_text_do_not_read_back() {
        let keys = ["a", "a\u{0}b", "é/1"].map(|key| text(key.as_bytes().to_vec()));

        let broken = text(vec![0xff, 0xfe]);

        assert_eq!(
            keys,
            [
                Ok("a".to_owned()),
                Ok("a\u{0}b".to_owned()),
                Ok("é/1".to_owned())
            ]
        );
        assert_eq!(broken, Err(Error::Unreadable));
    }
}
