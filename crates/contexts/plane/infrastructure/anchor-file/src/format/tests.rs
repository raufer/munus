// SPDX-License-Identifier: Apache-2.0
//! The anchor's file as bytes: what it holds reads back whole, and a file that would read two ways,
//! or at another format, is refused.

use std::collections::BTreeMap;

use kernel::shape::ledger::{Generation, Name, Revision, Space};
use store::records::{self, Field, Record};
use store::{Anchored, Checkpoint, Era, Error};

use super::{ANCHOR, Kind, numbered, read, written, written_at};

/// Returns the space of the given name.
fn space(name: &str) -> Space {
    Space(Name(name.to_owned()))
}

/// Returns a record of a kind with its fields.
fn record(kind: Kind, fields: Vec<Field>) -> Record<Kind> {
    Record { kind, fields }
}

/// Returns a text field.
fn text(value: &str) -> Field {
    Field::Text(value.to_owned())
}

/// Returns the bytes of an anchor's file of these records, at this crate's format.
fn file_of(each: &[Record<Kind>]) -> Vec<u8> {
    records::written(&ANCHOR, each).unwrap()
}

/// A new anchor's file holds the era alone, in 47 bytes, and reads back as a new anchor.
///
/// Scenario: what a new anchor holds, era 0 and nothing else, written as its file.
///
/// Expected behavior:
/// - the bytes open with `munus anchor`, a line feed and the format's number, 1;
/// - they are 47 bytes: the opening and the number, the era's record, the end record and the hash;
/// - they read back as era 0 and nothing else, at format 1.
#[test]
fn a_new_anchor_s_file_holds_the_era_alone() {
    let bytes = written(&Anchored::default()).unwrap();

    let opened = [b"munus anchor\n".as_slice(), &1_u64.to_be_bytes()].concat();
    assert_eq!(bytes.get(..21), Some(opened.as_slice()));
    assert_eq!(bytes.len(), 47);
    assert_eq!(read(&bytes), Ok(Anchored::default()));
    assert_eq!(numbered(&bytes), Ok(1));
}

/// What an anchor holds reads back whole from its file, every kind of value at its edges.
///
/// Scenario: an anchor at era 2^63 − 1, with a space of no name and one whose name holds a line
/// feed and a letter outside ASCII, each with a generation, a count and a highest revision issued
/// at 1 and at 2^63 − 1, and a checkpoint at 2^63 − 1 of every byte value.
///
/// Expected behavior:
/// - its file reads back as what it held.
#[test]
fn what_an_anchor_holds_reads_back_whole_from_its_file() {
    let last = (1 << 63) - 1;
    let (none, other) = (space(""), space("a\nb é"));
    let held = Anchored {
        era: Era(last),
        generations: BTreeMap::from([
            (none.clone(), Generation(1)),
            (other.clone(), Generation(last)),
        ]),
        checkpoint: Some(Checkpoint {
            number: last,
            signed: (0..=255).collect(),
        }),
        counts: BTreeMap::from([
            ((none.clone(), Name(String::new())), 1),
            ((other.clone(), Name("task".to_owned())), last),
        ]),
        issued: BTreeMap::from([(none, Revision(1)), (other, Revision(last))]),
    };

    let bytes = written(&held).unwrap();

    assert_eq!(read(&bytes), Ok(held));
}

/// A file that would read two ways is refused as unreadable.
///
/// Scenario: files whose hash is whole and whose records are of their kinds' types, but which name
/// a space's generation twice, name two spaces' generations out of order, name a count twice, name
/// two highest revisions issued out of order, hold no era, hold two eras, and hold two
/// checkpoints; what varies is the records.
///
/// Expected behavior:
/// - each is refused as unreadable;
/// - the same records with every key once and in order, and one era, read back.
#[test]
fn a_file_that_would_read_two_ways_is_refused() {
    let era = || record(Kind::Era, vec![Field::Number(3)]);
    let generation = |name: &str| record(Kind::Generation, vec![text(name), Field::Number(2)]);
    let count = |kind: &str| record(Kind::Count, vec![text("a"), text(kind), Field::Number(7)]);
    let issued = |name: &str| record(Kind::Issued, vec![text(name), Field::Number(9)]);
    let checkpoint = || {
        record(
            Kind::Checkpoint,
            vec![Field::Number(5), Field::Bytes(Vec::new())],
        )
    };
    let files = [
        vec![era(), generation("a"), generation("a")],
        vec![era(), generation("b"), generation("a")],
        vec![era(), count("task"), count("task")],
        vec![era(), issued("b"), issued("a")],
        vec![generation("a")],
        vec![era(), era()],
        vec![era(), checkpoint(), checkpoint()],
    ];
    let whole = vec![
        era(),
        generation("a"),
        generation("b"),
        count("set"),
        count("task"),
        issued("a"),
        issued("b"),
        checkpoint(),
    ];

    let refused = files.map(|each| read(&file_of(&each)));
    let taken = read(&file_of(&whole));

    assert_eq!(refused, [const { Err(Error::Unreadable) }; 7]);
    assert!(taken.is_ok(), "{taken:?}");
}

/// A file of another format gives its number, and is not read as an anchor.
///
/// Scenario: what a new anchor holds, written under the anchor's opening at format 2.
///
/// Expected behavior:
/// - the number of its format is 2;
/// - it is refused as unreadable.
#[test]
fn a_file_of_another_format_gives_its_number_and_is_not_read() {
    let bytes = written_at(2, &Anchored::default()).unwrap();

    let number = numbered(&bytes);
    let held = read(&bytes);

    assert_eq!(number, Ok(2));
    assert_eq!(held, Err(Error::Unreadable));
}
