// SPDX-License-Identifier: Apache-2.0
//! The form an anchor is kept in, as a file or as an object: what it holds as records in the
//! port's form of records' bytes, [`crate::records`], under the opening `munus anchor` at format
//! 1, and the hash at their end, so that bytes torn, cut or of another kind read as no anchor.
//!
//! The records are of five kinds, in this order: the era, once; each space's generation; each
//! count of made ids, by its space and the word of its kind; each space's highest revision issued;
//! and the last signed checkpoint, once or not at all. Within a kind the keys stand in their order,
//! each once, so that a file reads one way: a key out of order or named twice is refused as
//! unreadable, as is a file with no era or with two of a kind that is held once.

use std::collections::BTreeMap;

use kernel::shape::ledger::{Generation, Name, Revision, Space};

use crate::records::{self, Field, Format, Record, Shape};
use crate::{Anchored, Checkpoint, Era, Error};

/// The number of the format this module reads and writes.
pub const NUMBER: u64 = 1;

/// The opening of an anchor's bytes, and the number of its format.
const ANCHOR: Format = Format {
    opening: b"munus anchor\n",
    number: NUMBER,
};

/// Names a kind of record of an anchor's bytes, in the order they hold them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// The store's era: its number.
    Era,
    /// A space's generation: the space, the generation.
    Generation,
    /// A count of made ids: the space, the word of its kind, the count.
    Count,
    /// A space's highest revision issued: the space, the revision.
    Issued,
    /// The last signed checkpoint: its number, its bytes.
    Checkpoint,
}

impl records::Kind for Kind {
    fn every() -> &'static [Self] {
        &[
            Self::Era,
            Self::Generation,
            Self::Count,
            Self::Issued,
            Self::Checkpoint,
        ]
    }

    fn shape(self) -> &'static [Shape] {
        use Shape::{Bytes, Number, Text};
        match self {
            Self::Era => &[Number],
            Self::Generation | Self::Issued => &[Text, Number],
            Self::Count => &[Text, Text, Number],
            Self::Checkpoint => &[Number, Bytes],
        }
    }
}

/// Returns the records of what an anchor holds, in their order.
fn records_of(held: &Anchored) -> Vec<Record<Kind>> {
    let text = |name: &Name| Field::Text(name.0.clone());
    let era = std::iter::once(Record {
        kind: Kind::Era,
        fields: vec![Field::Number(held.era.0)],
    });
    let generations = held.generations.iter().map(|(space, generation)| Record {
        kind: Kind::Generation,
        fields: vec![text(&space.0), Field::Number(generation.0)],
    });
    let counts = held.counts.iter().map(|((space, kind), next)| Record {
        kind: Kind::Count,
        fields: vec![text(&space.0), text(kind), Field::Number(*next)],
    });
    let issued = held.issued.iter().map(|(space, revision)| Record {
        kind: Kind::Issued,
        fields: vec![text(&space.0), Field::Number(revision.0)],
    });
    let checkpoint = held.checkpoint.iter().map(|checkpoint| Record {
        kind: Kind::Checkpoint,
        fields: vec![
            Field::Number(checkpoint.number),
            Field::Bytes(checkpoint.signed.clone()),
        ],
    });
    era.chain(generations)
        .chain(counts)
        .chain(issued)
        .chain(checkpoint)
        .collect()
}

/// Returns the bytes of an anchor that holds what is given.
///
/// # Errors
///
/// [`Error::Unreadable`] when a number it holds is not below 2^63, which the port's rule never
/// lets an anchor hold.
///
/// # Examples
///
/// ```
/// use munus_store::Anchored;
/// use munus_store::kept::anchor;
///
/// let bytes = anchor::written(&Anchored::default()).unwrap();
/// assert_eq!(anchor::read(&bytes), Ok(Anchored::default()));
/// assert_eq!(anchor::numbered(&bytes), Ok(anchor::NUMBER));
/// ```
pub fn written(held: &Anchored) -> Result<Vec<u8>, Error> {
    records::written(&ANCHOR, &records_of(held))
}

/// Returns the bytes of an anchor at a format of another number, whose hash is whole: what a
/// later format would write, for an anchor's tests that such bytes are refused in words.
///
/// # Errors
///
/// [`Error::Unreadable`] when a number it holds is not below 2^63.
pub fn written_at(number: u64, held: &Anchored) -> Result<Vec<u8>, Error> {
    records::written(&Format { number, ..ANCHOR }, &records_of(held))
}

/// Returns the number of the format an anchor's bytes hold, once their opening and their hash are
/// whole.
///
/// # Errors
///
/// [`Error::Unreadable`] when the bytes are no anchor's, or are torn, cut or changed.
pub fn numbered(bytes: &[u8]) -> Result<u64, Error> {
    records::numbered(ANCHOR.opening, bytes)
}

/// Puts `value` in place for `key`, which must come after every key put before it.
fn put<K: Ord, V>(map: &mut BTreeMap<K, V>, key: K, value: V) -> Result<(), Error> {
    if map.last_key_value().is_some_and(|(last, _)| *last >= key) {
        return Err(Error::Unreadable);
    }
    map.insert(key, value);
    Ok(())
}

/// Returns a space named by a text field.
fn space(name: &str) -> Space {
    Space(Name(name.to_owned()))
}

/// Takes one record into what is read so far.
fn taken(held: &mut Read, record: &Record<Kind>) -> Result<(), Error> {
    match (record.kind, record.fields.as_slice()) {
        (Kind::Era, [Field::Number(era)]) if held.era.is_none() => held.era = Some(Era(*era)),
        (Kind::Generation, [Field::Text(name), Field::Number(generation)]) => {
            put(&mut held.generations, space(name), Generation(*generation))?;
        }
        (Kind::Count, [Field::Text(name), Field::Text(kind), Field::Number(next)]) => {
            put(&mut held.counts, (space(name), Name(kind.clone())), *next)?;
        }
        (Kind::Issued, [Field::Text(name), Field::Number(revision)]) => {
            put(&mut held.issued, space(name), Revision(*revision))?;
        }
        (Kind::Checkpoint, [Field::Number(number), Field::Bytes(signed)])
            if held.checkpoint.is_none() =>
        {
            held.checkpoint = Some(Checkpoint {
                number: *number,
                signed: signed.clone(),
            });
        }
        (Kind::Era | Kind::Generation | Kind::Count | Kind::Issued | Kind::Checkpoint, _) => {
            return Err(Error::Unreadable);
        }
    }
    Ok(())
}

/// Holds what is read of an anchor's bytes so far: its era once its record is read, and the rest.
#[derive(Default)]
struct Read {
    /// The era, once read.
    era: Option<Era>,
    /// Each space's generation.
    generations: BTreeMap<Space, Generation>,
    /// Each count of made ids.
    counts: BTreeMap<(Space, Name), u64>,
    /// Each space's highest revision issued.
    issued: BTreeMap<Space, Revision>,
    /// The last signed checkpoint, once read.
    checkpoint: Option<Checkpoint>,
}

/// Returns what an anchor's bytes hold.
///
/// # Errors
///
/// [`Error::Unreadable`] when the bytes are no anchor's at this format: another opening or
/// number, torn, cut or changed bytes, no era, a kind held once held twice, or a key out of order
/// or named twice.
pub fn read(bytes: &[u8]) -> Result<Anchored, Error> {
    let mut held = Read::default();
    for record in records::read::<Kind>(&ANCHOR, bytes)? {
        taken(&mut held, &record)?;
    }
    let era = held.era.ok_or(Error::Unreadable)?;
    Ok(Anchored {
        era,
        generations: held.generations,
        checkpoint: held.checkpoint,
        counts: held.counts,
        issued: held.issued,
    })
}

#[cfg(test)]
mod tests;
