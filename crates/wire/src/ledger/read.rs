// SPDX-License-Identifier: Apache-2.0
//! A read, as a client sends it: who reads, and what.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Capacity, Text, Unknown, expect};

/// A read: the seat its reader reads as, the capacity it names, and the thing it reads (§8.3).
///
/// A reader reads as the seat it attends, and as a seat that seat holds in
/// the capacity it names (§2). A read writes nothing and takes no revision.
/// A wait sends a read too: it names the thing whose ending it waits on
/// (§1.3).
///
/// # Examples
///
/// ```
/// use munus_wire::{Read, Text, Thing};
///
/// let read = Read::new(Text::new("agent/bo")?, Thing::Task(Text::new("t1")?));
/// let line = serde_json::to_string(&read)?;
/// assert_eq!(line, r#"{"seat":"agent/bo","of":{"task":"t1"}}"#);
/// assert_eq!(serde_json::from_str::<Read>(&line)?, read);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Read {
    /// The seat its reader reads as (§2, §8.3).
    pub seat: Text,
    /// The capacity it names, where it names one (§2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Capacity")]
    pub capacity: Option<Capacity>,
    /// What it reads.
    pub of: Thing,
}

/// How a read's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Read")]
struct ReadFields {
    /// The seat it reads as.
    seat: Text,
    /// The capacity it names, where it names one.
    #[serde(default, deserialize_with = "expect::present")]
    capacity: Option<Capacity>,
    /// What it reads.
    of: Thing,
}

expect::own_object!(Read, fields ReadFields, "a read, which is a JSON object");

impl Read {
    /// Returns the read of `of` as `seat`, naming no capacity.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Read, Text, Thing};
    ///
    /// let read = Read::new(Text::new("agent/bo")?, Thing::Head(Text::new("agent/bo")?));
    /// assert!(read.capacity.is_none());
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(seat: Text, of: Thing) -> Self {
        Self {
            seat,
            capacity: None,
            of,
        }
    }
}

/// What a read names: a task, a message or a set by its id, or a seat or the head of one (§8.3; §13, the reads).
///
/// On the wire it is an object of one key, which names what is read, whose
/// value is its id or its seat. A later version may name another thing: this
/// one keeps a key it does not know, as an [`Unknown<Thing>`], with its value
/// as it came.
///
/// # Examples
///
/// ```
/// use munus_wire::{Text, Thing};
///
/// let thing: Thing = serde_json::from_str(r#"{"head":"agent/bo"}"#)?;
/// assert_eq!(thing, Thing::Head(Text::new("agent/bo")?));
/// assert_eq!(serde_json::to_string(&Thing::Set(Text::new("s1")?))?, r#"{"set":"s1"}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Thing {
    /// A task, by its id.
    Task(Text),
    /// A message, by its id.
    Message(Text),
    /// A set of copies, or an ask's, by its id (§4.7).
    Set(Text),
    /// A seat: its counts of open tasks (§6.7).
    Seat(Text),
    /// What a seat's head has been served (§4.6).
    Head(Text),
    /// A thing that this version does not know, by its key, with its value as it came.
    Unknown(Unknown<Self>, Value),
}

impl Thing {
    /// The key of a task.
    pub const TASK: &'static str = "task";
    /// The key of a message.
    pub const MESSAGE: &'static str = "message";
    /// The key of a set.
    pub const SET: &'static str = "set";
    /// The key of a seat.
    pub const SEAT: &'static str = "seat";
    /// The key of a seat's head.
    pub const HEAD: &'static str = "head";
    /// Every key that this version knows.
    pub const KEYS: [&'static str; 5] =
        [Self::TASK, Self::MESSAGE, Self::SET, Self::SEAT, Self::HEAD];
}

crate::open::keyed_sum!(
    Thing,
    Things,
    "a thing read, which is a JSON object of one key",
    "a thing read holds one key, `task`, `message`, `set`, `seat` or `head`",
    "What a read names: an object of one key, `task`, `message` or `set` with its id, or `seat` or `head` with its seat.",
    [
        Task(Text) = TASK,
        Message(Text) = MESSAGE,
        Set(Text) = SET,
        Seat(Text) = SEAT,
        Head(Text) = HEAD,
    ]
);
