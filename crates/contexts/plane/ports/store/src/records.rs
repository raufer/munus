// SPDX-License-Identifier: Apache-2.0
//! Records of fields and their bytes: the one form in which what is written out whole is kept, an
//! export, which is one for every store, and an anchor kept as a file. Each names its own opening,
//! its format's number and its kinds of record; this module writes and reads them.
//!
//! The bytes open with the format's opening, then its number. A number is 8 bytes, big-endian,
//! below 2^63; an amount is 8 bytes of a signed integer; a text or bytes is its length as a number,
//! then its bytes; a number that may be none is a byte 0, or a byte 1 and the number. Each record is
//! its kind's byte, its place among the format's kinds from 1, and its fields, the kinds in their
//! order, and the bytes end with the end record: its byte, 255, the count of records before it, and
//! the 64-bit FNV-1a hash of every byte before the hash, the opening included. The hash finds bytes
//! torn, cut or changed by accident; it is no defence against a change made on purpose.

use crate::Error;

/// The byte of the end record.
const END: u8 = 0xff;

/// Names a field's type.
///
/// # Examples
///
/// ```
/// use munus_store::records::{Field, Shape};
///
/// assert_eq!(Field::Maybe(None).shape(), Shape::Maybe);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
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
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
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
    #[must_use]
    pub const fn shape(&self) -> Shape {
        match self {
            Self::Number(_) => Shape::Number,
            Self::Amount(_) => Shape::Amount,
            Self::Text(_) => Shape::Text,
            Self::Bytes(_) => Shape::Bytes,
            Self::Maybe(_) => Shape::Maybe,
        }
    }
}

/// Names the kinds of record of one format, in the order its bytes hold them.
pub trait Kind: Copy + Ord + 'static {
    /// Returns every kind of the format, in the order its bytes hold them.
    fn every() -> &'static [Self];

    /// Returns the type of each of the kind's fields, in their order.
    fn shape(self) -> &'static [Shape];
}

/// Holds one record: its kind and its fields, of the kind's types.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record<K> {
    /// Its kind.
    pub kind: K,
    /// Its fields.
    pub fields: Vec<Field>,
}

/// Names a format: the bytes its records open with, and its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    /// The bytes that open its records, such as `munus export` and a line feed.
    pub opening: &'static [u8],
    /// Its number, which follows the opening.
    pub number: u64,
}

/// Returns the kind's byte: its place among every kind of its format, from 1.
fn byte<K: Kind>(kind: K) -> u8 {
    let place = K::every().iter().position(|each| *each == kind);
    place.map_or(0, |place| u8::try_from(place + 1).unwrap_or(0))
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

/// Returns the bytes of these records in a format, each of its kind's types and the kinds in
/// their order.
///
/// # Errors
///
/// [`Error::Unreadable`] when a record is out of order or not of its kind's types, or a number is
/// not below 2^63: what was given does not read back in the format.
pub fn written<K: Kind>(format: &Format, records: &[Record<K>]) -> Result<Vec<u8>, Error> {
    let mut out = format.opening.to_vec();
    number(&mut out, format.number)?;
    let mut last = None;
    for record in records {
        let shapes: Vec<Shape> = record.fields.iter().map(Field::shape).collect();
        if last.is_some_and(|last| record.kind < last) || shapes != record.kind.shape() {
            return Err(Error::Unreadable);
        }
        last = Some(record.kind);
        out.push(byte(record.kind));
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

/// Reads bytes of records from their start.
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

/// Returns a reader of the bytes after the opening, once the bytes open with it and their hash is
/// that of every byte before it.
fn opened<'a>(opening: &[u8], bytes: &'a [u8]) -> Result<Reader<'a>, Error> {
    let body_end = bytes.len().checked_sub(8).ok_or(Error::Unreadable)?;
    let (body, hash) = bytes.split_at(body_end);
    let hash = u64::from_be_bytes(hash.try_into().map_err(|_| Error::Unreadable)?);
    if !body.starts_with(opening) || hashed(body) != hash {
        return Err(Error::Unreadable);
    }
    Ok(Reader {
        bytes: body,
        at: opening.len(),
    })
}

/// Returns the number of the format that bytes of records under an opening hold, so that a
/// format of another number is told apart from bytes that are no records at all.
///
/// # Errors
///
/// [`Error::Unreadable`] when the bytes do not open with `opening`, are too short to hold a
/// number, or another hash ends them, as bytes torn, cut or changed give.
pub fn numbered(opening: &[u8], bytes: &[u8]) -> Result<u64, Error> {
    opened(opening, bytes)?.number()
}

/// Returns the records that bytes in a format hold, in their order.
///
/// # Errors
///
/// [`Error::Unreadable`] when the bytes are not in the format: another opening, another number, a
/// kind out of order or unknown, a field that does not read, no end record, another count of
/// records, or another hash, as bytes torn, cut or changed give.
pub fn read<K: Kind>(format: &Format, bytes: &[u8]) -> Result<Vec<Record<K>>, Error> {
    let mut reader = opened(format.opening, bytes)?;
    if reader.number()? != format.number {
        return Err(Error::Unreadable);
    }
    let mut records = Vec::new();
    let mut last = None;
    loop {
        let byte = reader.byte()?;
        if byte == END {
            break;
        }
        let kind = *K::every()
            .iter()
            .find(|kind| self::byte(**kind) == byte)
            .ok_or(Error::Unreadable)?;
        if last.is_some_and(|last| kind < last) {
            return Err(Error::Unreadable);
        }
        last = Some(kind);
        let fields = kind
            .shape()
            .iter()
            .map(|shape| reader.field(*shape))
            .collect::<Result<Vec<Field>, Error>>()?;
        records.push(Record { kind, fields });
    }
    let count = usize::try_from(reader.number()?).map_err(|_| Error::Unreadable)?;
    if count != records.len() || reader.at != reader.bytes.len() {
        return Err(Error::Unreadable);
    }
    Ok(records)
}
