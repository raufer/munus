// SPDX-License-Identifier: Apache-2.0
//! The form of records' bytes, which an export and an anchor kept as a file share: what is
//! written reads back, and bytes of another format, torn or cut are refused.

use munus_store::Error;
use munus_store::records::{self, Field, Format, Kind, Record, Shape};

/// The two kinds of record of these tests' format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kinds {
    /// A record of every shape.
    Every,
    /// A record of one number.
    One,
}

impl Kind for Kinds {
    fn every() -> &'static [Self] {
        &[Self::Every, Self::One]
    }

    fn shape(self) -> &'static [Shape] {
        match self {
            Self::Every => &[
                Shape::Number,
                Shape::Amount,
                Shape::Text,
                Shape::Bytes,
                Shape::Maybe,
                Shape::Maybe,
            ],
            Self::One => &[Shape::Number],
        }
    }
}

/// These tests' format.
const FORMAT: Format = Format {
    opening: b"munus test\n",
    number: 3,
};

/// Returns a record of every shape, at its edges, then one of one number.
fn edges() -> Vec<Record<Kinds>> {
    vec![
        Record {
            kind: Kinds::Every,
            fields: vec![
                Field::Number((1 << 63) - 1),
                Field::Amount(i64::MIN),
                Field::Text("a\nb é".to_owned()),
                Field::Bytes((0..=255).collect()),
                Field::Maybe(None),
                Field::Maybe(Some(0)),
            ],
        },
        Record {
            kind: Kinds::One,
            fields: vec![Field::Number(7)],
        },
    ]
}

/// What is written reads back record by record, and its bytes open and end as the form says.
///
/// Scenario: a record of every shape at its edges (the greatest number below 2^63, the least
/// amount, a text with a line feed and a letter outside ASCII, bytes of every value, a number that
/// is none and one that is 0), then a record of one number, written in a format of its own.
///
/// Expected behavior:
/// - the bytes open with the format's opening and its number, 8 bytes;
/// - the byte before the last 16 is 255, the end record's, and the 8 after it count two records;
/// - the bytes read back as the two records, and the format's number is 3.
#[test]
fn what_is_written_reads_back_record_by_record() {
    let records = edges();

    let bytes = records::written(&FORMAT, &records).unwrap();

    let opened = [b"munus test\n".as_slice(), &3_u64.to_be_bytes()].concat();
    assert_eq!(bytes.get(..19), Some(opened.as_slice()));
    let end = bytes.len() - 17;
    assert_eq!(bytes.get(end), Some(&0xff));
    assert_eq!(
        bytes.get(end + 1..end + 9),
        Some(2_u64.to_be_bytes().as_slice())
    );
    assert_eq!(records::read::<Kinds>(&FORMAT, &bytes), Ok(records));
    assert_eq!(records::numbered(FORMAT.opening, &bytes), Ok(3));
}

/// Bytes of another number of the format give that number, and are refused by the format's read.
///
/// Scenario: the same records written in the format under its own opening at number 4, read in
/// the format at number 3.
///
/// Expected behavior:
/// - the format's number they hold is 4;
/// - the read at number 3 is refused as unreadable.
#[test]
fn bytes_of_another_number_give_it_and_are_refused() {
    let other = Format {
        number: 4,
        ..FORMAT
    };
    let bytes = records::written(&other, &edges()).unwrap();

    let number = records::numbered(FORMAT.opening, &bytes);
    let read = records::read::<Kinds>(&FORMAT, &bytes);

    assert_eq!(number, Ok(4));
    assert_eq!(read, Err(Error::Unreadable));
}

/// Bytes changed, cut, under another opening, or none at all are refused, and give no number.
///
/// Scenario: the records' bytes with one byte inside a text changed, with their last byte cut,
/// read under another opening, and no bytes at all; what varies is the bytes.
///
/// Expected behavior:
/// - each read is refused as unreadable;
/// - none gives the format's number.
#[test]
fn bytes_changed_cut_or_under_another_opening_are_refused() {
    let bytes = records::written(&FORMAT, &edges()).unwrap();
    let mut changed = bytes.clone();
    if let Some(byte) = changed.get_mut(60) {
        *byte ^= 1;
    }
    let cut = bytes.get(..bytes.len() - 1).unwrap_or_default().to_vec();
    let elsewhere = Format {
        opening: b"munus other\n",
        ..FORMAT
    };

    let read = [
        records::read::<Kinds>(&FORMAT, &changed),
        records::read::<Kinds>(&FORMAT, &cut),
        records::read::<Kinds>(&elsewhere, &bytes),
        records::read::<Kinds>(&FORMAT, &[]),
    ];
    let numbered = [
        records::numbered(FORMAT.opening, &changed),
        records::numbered(FORMAT.opening, &cut),
        records::numbered(elsewhere.opening, &bytes),
        records::numbered(FORMAT.opening, &[]),
    ];

    assert_eq!(read, [const { Err(Error::Unreadable) }; 4]);
    assert_eq!(numbered, [const { Err(Error::Unreadable) }; 4]);
}

/// Records that do not read back in the format are not written.
///
/// Scenario: a record of one number at 2^63; the two records in the wrong order; and a record of
/// one number given a text; what varies is the records.
///
/// Expected behavior:
/// - each is refused as unreadable.
#[test]
fn records_that_do_not_read_back_are_not_written() {
    let one = |field| Record {
        kind: Kinds::One,
        fields: vec![field],
    };
    let mut backwards = edges();
    backwards.reverse();

    let written = [
        records::written(&FORMAT, &[one(Field::Number(1 << 63))]),
        records::written(&FORMAT, &backwards),
        records::written(&FORMAT, &[one(Field::Text("7".to_owned()))]),
    ];

    assert_eq!(written, [const { Err(Error::Unreadable) }; 3]);
}
