// SPDX-License-Identifier: Apache-2.0
//! The format of an export, one for every store: what a store holds, as records of fixed kinds
//! in a fixed order, and their bytes. It names no database, so that one store's export is
//! another's import; each store fills it from its tables and builds them again from it.
//!
//! The bytes open with `munus export` and a line feed, then the format's number, 2, which may
//! change until the first release (2 added what a step serves, the work under a hold and the
//! holds begun at a region, which 1 did not hold), and hold the records of [`Kind::ALL`] in the port's form of
//! records' bytes, [`crate::records`]: their fields, and an end record with their count and a hash
//! that finds an export torn, cut or changed by accident.

use crate::Error;
use crate::records::{self, Format, Shape};

/// The opening of an export's bytes, and the number of its format.
const EXPORT: Format = Format {
    opening: b"munus export\n",
    number: 2,
};

/// Names a kind of record, in the order an export holds them; a key in its kept form is the form
/// [`keys`](super::keys) writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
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
    /// An item served to a seat's head: the space, the seat in its kept form, its place on the
    /// head from 1, its word in its kept form and the fact served.
    Served,
    /// The last work under a hold: the space, the hold and when the work came.
    Worked,
    /// A fact ever keyed at a region: the space, the region in its kept form and the fact.
    Begun,
}

impl Kind {
    /// Every kind, in the order an export holds them.
    pub const ALL: [Self; 18] = [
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
        Self::Served,
        Self::Worked,
        Self::Begun,
    ];
}

impl records::Kind for Kind {
    fn every() -> &'static [Self] {
        &Self::ALL
    }

    fn shape(self) -> &'static [Shape] {
        use Shape::{Amount, Bytes, Maybe, Number, Text};
        match self {
            Self::Time => &[Number],
            Self::Head => &[Text, Number, Number, Number],
            Self::Entry => &[Text, Number, Number, Number, Text, Text, Bytes, Bytes],
            Self::Fact => &[Text, Text, Bytes, Number, Maybe],
            Self::Party | Self::Every | Self::Begun => &[Text, Text, Text],
            Self::Seat | Self::Prefix => &[Text, Text, Text, Text],
            Self::Interval => &[Text, Text, Text, Text, Number, Number],
            Self::Appended => &[Text, Number, Number, Text, Text, Number, Amount],
            Self::SeatHead | Self::Worked => &[Text, Text, Number],
            Self::Signal => &[Text, Text, Text, Number, Bytes, Maybe],
            Self::Refusal => &[Text, Text, Text, Text, Number],
            Self::LastAble => &[Text, Number],
            Self::Cursor => &[Text, Text, Number, Number],
            Self::Served => &[Text, Text, Number, Text, Text],
        }
    }
}

/// Holds one record of an export: its kind and its fields, of the kind's types.
pub type Record = records::Record<Kind>;

/// Returns the bytes of an export of these records, each of its kind's types and the kinds in
/// their order.
///
/// # Errors
///
/// [`Error::Unreadable`] when a record is out of order or not of its kind's types, or a number is
/// not below 2^63: what the store holds does not read back as an export.
pub fn written(records: &[Record]) -> Result<Vec<u8>, Error> {
    records::written(&EXPORT, records)
}

/// Returns the records an export's bytes hold, in their order.
///
/// # Errors
///
/// [`Error::Unreadable`] when the bytes are no export: another opening, another format's number,
/// a kind out of order or unknown, a field that does not read, no end record, another count of
/// records, or another hash, as bytes torn, cut or changed give.
pub fn read(bytes: &[u8]) -> Result<Vec<Record>, Error> {
    records::read(&EXPORT, bytes)
}

#[cfg(test)]
mod tests;
