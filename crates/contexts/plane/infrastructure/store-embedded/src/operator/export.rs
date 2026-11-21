// SPDX-License-Identifier: Apache-2.0
//! The format of an export, one for every store: what a store holds, as records of fixed kinds
//! in a fixed order, and their bytes. It names nothing of SQLite, so that it moves whole to the
//! port's crate when a second store reads it; `rows` fills and drains it.
//!
//! The bytes open with `munus export` and a line feed, then the format's number, 1, which may
//! change until the first release. A number is 8 bytes, big-endian, below 2^63; an amount is 8
//! bytes of a signed integer; a text or bytes is its length as a number, then its bytes; a number
//! that may be none is a byte 0, or a byte 1 and the number. Each record is its kind's byte and its
//! fields, in the order of [`Kind::ALL`], and the bytes end with the end record: its byte, the
//! count of records before it, and the 64-bit FNV-1a hash of every byte before the hash, the
//! opening included. The hash finds an export torn, cut or changed by accident; it is no defence
//! against a change made on purpose.

use store::Error;

/// The opening of an export's bytes.
const OPENING: &[u8] = b"munus export\n";

/// The number of the format.
const FORMAT: u64 = 1;

/// The byte of the end record.
const END: u8 = 0xff;

/// Names a field's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    /// A number below 2^63.
    Number,
    /// A signed amount.
    Amount,
    /// A text.
    Text,
    /// Bytes.
    Bytes,
    /// A number below 2^63, or none.
    Maybe,
}

/// Holds one field of a record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    /// A number below 2^63.
    Number(u64),
    /// A signed amount.
    Amount(i64),
    /// A text.
    Text(String),
    /// Bytes.
    Bytes(Vec<u8>),
    /// A number below 2^63, or none.
    Maybe(Option<u64>),
}

impl Field {
    /// Returns the field's type.
    const fn shape(&self) -> Shape {
        match self {
            Self::Number(_) => Shape::Number,
            Self::Amount(_) => Shape::Amount,
            Self::Text(_) => Shape::Text,
            Self::Bytes(_) => Shape::Bytes,
            Self::Maybe(_) => Shape::Maybe,
        }
    }
}

/// Names a kind of record, in the order an export holds them; a key in its kept form is the form
/// `keys` writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    /// The store's time: the latest it gave.
    Time,
    /// A space's head: the space, its generation, revision and time.
    Head,
    /// An entry: the space, its generation, revision and time, its author in its kept form, its
    /// id, what was written of it and its content.
    Entry,
    /// A fact: the space, its id, what was written of it, its last step's revision, its due time.
    Fact,
    /// A party a fact's envelope names: the space, the fact, the party in its kept form.
    Party,
    /// A seat a fact covers: the space, the fact, the seat's space and role in their kept form,
    /// its point.
    Seat,
    /// A prefix a fact covers: the space, the fact, its space and role, its text.
    Prefix,
    /// An interval a fact covers: the space, the fact, its space and role, its type, its first
    /// and last numbers, both held.
    Interval,
    /// Every seat of a role, which a fact covers: the space, the fact, its space and role.
    Every,
    /// An amount a step appended: the space, the step's revision, its place in the step, the
    /// measure, the group in its kept form, the time and the amount.
    Appended,
    /// A seat's head: the space, the seat in its kept form, how far it advanced.
    SeatHead,
    /// A signal's last value: the space, the signal's word, what it names, when it came, its
    /// value and its due time.
    Signal,
    /// A count of refusals: the space, the code, the rule and the author in their kept forms, the
    /// count.
    Refusal,
    /// The last time the plane could admit: the space and the time.
    LastAble,
    /// A follower's saved cursor: the space, the follower, a generation and a revision.
    Cursor,
}

impl Kind {
    /// Every kind, in the order an export holds them.
    pub(crate) const ALL: [Self; 15] = [
        Self::Time,
        Self::Head,
        Self::Entry,
        Self::Fact,
        Self::Party,
        Self::Seat,
        Self::Prefix,
        Self::Interval,
        Self::Every,
        Self::Appended,
        Self::SeatHead,
        Self::Signal,
        Self::Refusal,
        Self::LastAble,
        Self::Cursor,
    ];

    /// Returns the kind's byte: its place in [`Kind::ALL`], from 1.
    fn byte(self) -> u8 {
        let place = Self::ALL.iter().position(|kind| *kind == self);
        place.map_or(0, |place| u8::try_from(place + 1).unwrap_or(0))
    }

    /// Returns the type of each of the kind's fields, in their order.
    const fn shape(self) -> &'static [Shape] {
        use Shape::{Amount, Bytes, Maybe, Number, Text};
        match self {
            Self::Time => &[Number],
            Self::Head => &[Text, Number, Number, Number],
            Self::Entry => &[Text, Number, Number, Number, Text, Text, Bytes, Bytes],
            Self::Fact => &[Text, Text, Bytes, Number, Maybe],
            Self::Party | Self::Every => &[Text, Text, Text],
            Self::Seat | Self::Prefix => &[Text, Text, Text, Text],
            Self::Interval => &[Text, Text, Text, Text, Number, Number],
            Self::Appended => &[Text, Number, Number, Text, Text, Number, Amount],
            Self::SeatHead => &[Text, Text, Number],
            Self::Signal => &[Text, Text, Text, Number, Bytes, Maybe],
            Self::Refusal => &[Text, Text, Text, Text, Number],
            Self::LastAble => &[Text, Number],
            Self::Cursor => &[Text, Text, Number, Number],
        }
    }
}

/// Holds one record: its kind and its fields, of the kind's types.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Record {
    /// Its kind.
    pub(crate) kind: Kind,
    /// Its fields.
    pub(crate) fields: Vec<Field>,
}

/// Returns the 64-bit FNV-1a hash of bytes.
fn hashed(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Writes a number below 2^63.
fn number(out: &mut Vec<u8>, number: u64) -> Result<(), Error> {
    i64::try_from(number).map_err(|_| Error::Unreadable)?;
    out.extend_from_slice(&number.to_be_bytes());
    Ok(())
}

/// Writes bytes as their length and themselves.
fn sized(out: &mut Vec<u8>, bytes: &[u8]) -> Result<(), Error> {
    number(
        out,
        u64::try_from(bytes.len()).map_err(|_| Error::Unreadable)?,
    )?;
    out.extend_from_slice(bytes);
    Ok(())
}

/// Returns the bytes of an export of these records, each of its kind's types and the kinds in
/// their order.
///
/// # Errors
///
/// [`Error::Unreadable`] when a record is out of order or not of its kind's types, or a number is
/// not below 2^63: what the store holds does not read back as an export.
pub(crate) fn written(records: &[Record]) -> Result<Vec<u8>, Error> {
    let mut out = OPENING.to_vec();
    number(&mut out, FORMAT)?;
    let mut last = Kind::Time;
    for record in records {
        let shapes: Vec<Shape> = record.fields.iter().map(Field::shape).collect();
        if record.kind < last || shapes != record.kind.shape() {
            return Err(Error::Unreadable);
        }
        last = record.kind;
        out.push(record.kind.byte());
        for field in &record.fields {
            match field {
                Field::Number(value) => number(&mut out, *value)?,
                Field::Amount(value) => out.extend_from_slice(&value.to_be_bytes()),
                Field::Text(text) => sized(&mut out, text.as_bytes())?,
                Field::Bytes(bytes) => sized(&mut out, bytes)?,
                Field::Maybe(None) => out.push(0),
                Field::Maybe(Some(value)) => {
                    out.push(1);
                    number(&mut out, *value)?;
                }
            }
        }
    }
    out.push(END);
    number(
        &mut out,
        u64::try_from(records.len()).map_err(|_| Error::Unreadable)?,
    )?;
    let hash = hashed(&out);
    out.extend_from_slice(&hash.to_be_bytes());
    Ok(out)
}

/// Reads an export's bytes from their start.
struct Reader<'a> {
    /// The bytes.
    bytes: &'a [u8],
    /// Where the next read begins.
    at: usize,
}

impl Reader<'_> {
    /// Returns the next `n` bytes.
    fn take(&mut self, n: usize) -> Result<&[u8], Error> {
        let end = self.at.checked_add(n).ok_or(Error::Unreadable)?;
        let taken = self.bytes.get(self.at..end).ok_or(Error::Unreadable)?;
        self.at = end;
        Ok(taken)
    }

    /// Returns the next eight bytes.
    fn eight(&mut self) -> Result<[u8; 8], Error> {
        self.take(8)?.try_into().map_err(|_| Error::Unreadable)
    }

    /// Returns the next byte.
    fn byte(&mut self) -> Result<u8, Error> {
        self.take(1)?.first().copied().ok_or(Error::Unreadable)
    }

    /// Returns the next number, which is below 2^63.
    fn number(&mut self) -> Result<u64, Error> {
        let number = u64::from_be_bytes(self.eight()?);
        i64::try_from(number).map_err(|_| Error::Unreadable)?;
        Ok(number)
    }

    /// Returns the next bytes given by their length.
    fn sized(&mut self) -> Result<Vec<u8>, Error> {
        let n = usize::try_from(self.number()?).map_err(|_| Error::Unreadable)?;
        Ok(self.take(n)?.to_vec())
    }

    /// Returns the next field of a type.
    fn field(&mut self, shape: Shape) -> Result<Field, Error> {
        Ok(match shape {
            Shape::Number => Field::Number(self.number()?),
            Shape::Amount => Field::Amount(i64::from_be_bytes(self.eight()?)),
            Shape::Text => {
                Field::Text(String::from_utf8(self.sized()?).map_err(|_| Error::Unreadable)?)
            }
            Shape::Bytes => Field::Bytes(self.sized()?),
            Shape::Maybe => match self.byte()? {
                0 => Field::Maybe(None),
                1 => Field::Maybe(Some(self.number()?)),
                _ => return Err(Error::Unreadable),
            },
        })
    }
}

/// Returns the records an export's bytes hold, in their order.
///
/// # Errors
///
/// [`Error::Unreadable`] when the bytes are no export: another opening, another format's number,
/// a kind out of order or unknown, a field that does not read, no end record, another count of
/// records, or another hash, as bytes torn, cut or changed give.
pub(crate) fn read(bytes: &[u8]) -> Result<Vec<Record>, Error> {
    let body_end = bytes.len().checked_sub(8).ok_or(Error::Unreadable)?;
    let (body, hash) = bytes.split_at(body_end);
    let hash = u64::from_be_bytes(hash.try_into().map_err(|_| Error::Unreadable)?);
    if !body.starts_with(OPENING) || hashed(body) != hash {
        return Err(Error::Unreadable);
    }
    let mut reader = Reader {
        bytes: body,
        at: OPENING.len(),
    };
    if reader.number()? != FORMAT {
        return Err(Error::Unreadable);
    }
    let mut records = Vec::new();
    let mut last = Kind::Time;
    loop {
        let byte = reader.byte()?;
        if byte == END {
            break;
        }
        let kind = *Kind::ALL
            .iter()
            .find(|kind| kind.byte() == byte)
            .ok_or(Error::Unreadable)?;
        if kind < last {
            return Err(Error::Unreadable);
        }
        last = kind;
        let fields = kind
            .shape()
            .iter()
            .map(|shape| reader.field(*shape))
            .collect::<Result<Vec<Field>, Error>>()?;
        records.push(Record { kind, fields });
    }
    let count = usize::try_from(reader.number()?).map_err(|_| Error::Unreadable)?;
    if count != records.len() || reader.at != body.len() {
        return Err(Error::Unreadable);
    }
    Ok(records)
}
