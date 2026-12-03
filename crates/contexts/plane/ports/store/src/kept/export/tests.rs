// SPDX-License-Identifier: Apache-2.0
//! The format of an export held to literals: each kind's byte and fields, and the bytes of an
//! export of no record, so that a change of the format is seen as one.

use crate::records::{Field, Shape};

use super::{Kind, Record, read, written};

/// Returns a record of a kind whose every field is the least of its type.
fn least(kind: Kind) -> Record {
    let fields = <Kind as crate::records::Kind>::shape(kind)
        .iter()
        .map(|shape| match shape {
            Shape::Number => Field::Number(0),
            Shape::Amount => Field::Amount(0),
            Shape::Text => Field::Text(String::new()),
            Shape::Bytes => Field::Bytes(Vec::new()),
            Shape::Maybe => Field::Maybe(None),
        })
        .collect();
    Record { kind, fields }
}

/// Each kind of an export is its byte and its fields, as these literals.
///
/// Scenario: every kind of record an export holds, in the order of the kinds, each written alone
/// as an export of one record whose fields are the least of their types, and the byte that opens
/// that record read after the opening and the format's number.
///
/// Expected behavior:
/// - the kinds come in this order, each opening its record with its place from 1;
/// - each holds these fields, in this order.
#[test]
fn each_kind_of_an_export_is_its_byte_and_its_fields_as_these_literals() {
    use Shape::{Amount, Bytes, Maybe, Number, Text};
    let opening = b"munus export\n".len() + 8;

    let found: Vec<(Kind, Option<u8>, Vec<Shape>)> = Kind::ALL
        .iter()
        .map(|kind| {
            let bytes = written(&[least(*kind)]).unwrap_or_default();
            let shape = <Kind as crate::records::Kind>::shape(*kind).to_vec();
            (*kind, bytes.get(opening).copied(), shape)
        })
        .collect();

    let kept: Vec<(Kind, Option<u8>, Vec<Shape>)> = vec![
        (Kind::Time, Some(1), vec![Number]),
        (Kind::Head, Some(2), vec![Text, Number, Number, Number]),
        (
            Kind::Entry,
            Some(3),
            vec![Text, Number, Number, Number, Text, Text, Bytes, Bytes],
        ),
        (Kind::Fact, Some(4), vec![Text, Text, Bytes, Number, Maybe]),
        (Kind::Party, Some(5), vec![Text, Text, Text]),
        (Kind::Seat, Some(6), vec![Text, Text, Text, Text]),
        (Kind::Prefix, Some(7), vec![Text, Text, Text, Text]),
        (
            Kind::Interval,
            Some(8),
            vec![Text, Text, Text, Text, Number, Number],
        ),
        (Kind::Every, Some(9), vec![Text, Text, Text]),
        (
            Kind::Appended,
            Some(10),
            vec![Text, Number, Number, Text, Text, Number, Amount],
        ),
        (Kind::SeatHead, Some(11), vec![Text, Text, Number]),
        (
            Kind::Signal,
            Some(12),
            vec![Text, Text, Text, Number, Bytes, Maybe],
        ),
        (
            Kind::Refusal,
            Some(13),
            vec![Text, Text, Text, Text, Number],
        ),
        (Kind::LastAble, Some(14), vec![Text, Number]),
        (Kind::Cursor, Some(15), vec![Text, Text, Number, Number]),
        (Kind::Served, Some(16), vec![Text, Text, Number, Text, Text]),
        (Kind::Worked, Some(17), vec![Text, Text, Number]),
        (Kind::Begun, Some(18), vec![Text, Text, Text]),
    ];
    assert_eq!(found, kept);
}

/// An export of no record is its opening, its format's number and its end, and reads back as
/// none.
///
/// Scenario: an export written of no record, then read back.
///
/// Expected behavior:
/// - its bytes are `munus export` and a line feed, the number 2 in 8 bytes, the end record's byte
///   255, the count 0 in 8 bytes, and the FNV-1a hash of every byte before it;
/// - it reads back as no record.
#[test]
fn an_export_of_no_record_is_its_opening_its_number_and_its_end_and_reads_back_as_none() {
    let mut bytes = b"munus export\n".to_vec();
    bytes.extend_from_slice(&2_u64.to_be_bytes());
    bytes.push(0xff);
    bytes.extend_from_slice(&0_u64.to_be_bytes());
    bytes.extend_from_slice(&0x7d95_ac65_0aef_5a16_u64.to_be_bytes());

    let given = written(&[]);
    let back = read(&bytes);

    assert_eq!(given, Ok(bytes));
    assert_eq!(back, Ok(Vec::new()));
}

/// An export is written only of records in the kinds' order.
///
/// Scenario: a store's head and its time, each a record whose fields are the least of their
/// types, given to the writer of an export in that order, which is not the kinds', and then in
/// the kinds' order.
///
/// Expected behavior:
/// - out of the kinds' order, the export is refused as unreadable, and nothing is written;
/// - in their order, it is written, and reads back as the two records, the time first.
#[test]
fn an_export_is_written_only_of_records_in_the_kinds_order() {
    let (head, time) = (least(Kind::Head), least(Kind::Time));

    let disordered = written(&[head.clone(), time.clone()]);
    let ordered = written(&[time.clone(), head.clone()]).and_then(|bytes| read(&bytes));

    assert_eq!(disordered, Err(crate::Error::Unreadable));
    assert_eq!(ordered, Ok(vec![time, head]));
}

/// An export of the first format, which held no item served, no work and no hold begun, is
/// refused.
///
/// Scenario: the bytes of an export of no record in the first format, number 1, whole and with
/// their own hash.
///
/// Expected behavior:
/// - they read back as unreadable, so that an import never takes a store that held what the first
///   format did not carry as one that held none of it.
#[test]
fn an_export_of_the_first_format_is_refused() {
    let mut bytes = b"munus export\n".to_vec();
    bytes.extend_from_slice(&1_u64.to_be_bytes());
    bytes.push(0xff);
    bytes.extend_from_slice(&0_u64.to_be_bytes());
    bytes.extend_from_slice(&0xfe6a_f5a1_8743_02f1_u64.to_be_bytes());

    assert_eq!(read(&bytes), Err(crate::Error::Unreadable));
}
