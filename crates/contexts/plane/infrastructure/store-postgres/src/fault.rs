// SPDX-License-Identifier: Apache-2.0
//! What a failure of Postgres answers: a value read that does not hold what the store writes is
//! [`Error::Unreadable`], and every other failure, a lock waited for past the commit's timeout and
//! a connection lost among them, is [`Error::Unavailable`]. A failure inside a transaction aborts
//! it, so its `COMMIT` rolls it back; a failure of the `COMMIT` itself may or may not have landed
//! it, as the port says.

use store::Error;
use tokio_postgres::Row;
use tokio_postgres::types::FromSql;

/// Returns what a failure of a statement answers: every failure the server or the connection
/// gives is one the caller may retry; what does not read back is found by [`column`] and
/// [`text`].
pub(crate) fn fault(error: tokio_postgres::Error) -> Error {
    drop(error);
    Error::Unavailable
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
    use store::Error;

    use super::text;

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
