// SPDX-License-Identifier: Apache-2.0
//! A signal, as a runtime sends it: a pull or a cursor.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Text, Unknown, expect};

/// What a runtime tells the plane that moves a time, a count or a cursor and changes no fact (§1.3): a pull or a cursor.
///
/// On the wire it is an object of one key, `pull` or `cursor`, whose value
/// is the signal. A signal carries no id: it takes no revision, and one made
/// again finds what the first kept (§1.3, §9, clause 7). A later version may
/// add a key, such as a heartbeat's: this one keeps a key it does not know, as
/// an [`Unknown<Signal>`], with its value as it came.
///
/// # Examples
///
/// ```
/// use munus_wire::{Cursor, Signal, Text};
///
/// let signal: Signal = serde_json::from_str(r#"{"pull":{"seat":"agent/bo","turn":"u1","tasks":["t1"]}}"#)?;
/// let Signal::Pull(pull) = &signal else {
///     return Err("the signal is a pull".into());
/// };
/// assert_eq!(pull.tasks, [Text::new("t1")?]);
/// let cursor = Signal::Cursor(Cursor::new(Text::new("t1")?));
/// assert_eq!(serde_json::to_string(&cursor)?, r#"{"cursor":{"task":"t1"}}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Signal {
    /// A pull: the tasks a turn fetches as it opens, or while it is open (§4.6).
    Pull(Pull),
    /// A cursor: a runtime has shown a task to its agent (§4.6).
    Cursor(Cursor),
    /// A signal that this version does not know, by its key, with its value as it came.
    Unknown(Unknown<Self>, Value),
}

impl Signal {
    /// The key of a pull.
    pub const PULL: &'static str = "pull";
    /// The key of a cursor.
    pub const CURSOR: &'static str = "cursor";
    /// Every key that this version knows.
    pub const KEYS: [&'static str; 2] = [Self::PULL, Self::CURSOR];
}

crate::open::keyed_sum!(
    Signal,
    Signals,
    "a signal, which is a JSON object of one key",
    "a signal holds one key, `pull` or `cursor`",
    "What a runtime tells the plane that moves a time, a count or a cursor and changes no fact: an object of one key, `pull` or `cursor`.",
    [Pull(Pull) = PULL, Cursor(Cursor) = CURSOR]
);

/// A pull, made as an agent's seat its author attends: the turn it names, and the tasks it fetches among those its runtime holds at that seat (§4.6).
///
/// The plane fetches them in the order of the seat's head, each once,
/// whatever the order they are named in; a pull that names no task is
/// refused by the plane, not by the reader.
///
/// # Examples
///
/// ```
/// use munus_wire::{Pull, Text};
///
/// let pull = Pull::new(Text::new("agent/bo")?, Text::new("u1")?, vec![Text::new("t1")?, Text::new("t2")?]);
/// assert_eq!(serde_json::to_string(&pull)?, r#"{"seat":"agent/bo","turn":"u1","tasks":["t1","t2"]}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Pull {
    /// The agent's seat it is made as, whose registration's the turn is (§2, §4.6).
    pub seat: Text,
    /// The turn it names, by its name (§4.6).
    pub turn: Text,
    /// The tasks it fetches, by their ids, in the order named (§4.6).
    pub tasks: Vec<Text>,
}

/// How a pull's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Pull")]
struct PullFields {
    /// The seat it is made as.
    seat: Text,
    /// The turn it names.
    turn: Text,
    /// The tasks it fetches, from a list.
    #[serde(deserialize_with = "expect::list")]
    tasks: Vec<Text>,
}

expect::own_object!(Pull, fields PullFields, "a pull, which is a JSON object");

impl Pull {
    /// Returns the pull made as `seat` into the turn named `turn`, fetching `tasks`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Pull, Text};
    ///
    /// let pull = Pull::new(Text::new("agent/bo")?, Text::new("u1")?, Vec::new());
    /// assert!(pull.tasks.is_empty());
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(seat: Text, turn: Text, tasks: Vec<Text>) -> Self {
        Self { seat, turn, tasks }
    }
}

/// A cursor shown through: a runtime reports that it has shown the task it names to its agent, after the showing (§4.6).
///
/// # Examples
///
/// ```
/// use munus_wire::{Cursor, Text};
///
/// let cursor: Cursor = serde_json::from_str(r#"{"task":"t1"}"#)?;
/// assert_eq!(cursor, Cursor::new(Text::new("t1")?));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Cursor {
    /// The task shown, by its id.
    pub task: Text,
}

/// How a cursor's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Cursor")]
struct CursorFields {
    /// The task shown.
    task: Text,
}

expect::own_object!(Cursor, fields CursorFields, "a cursor, which is a JSON object");

impl Cursor {
    /// Returns the cursor shown through `task`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Cursor, Text};
    ///
    /// assert_eq!(Cursor::new(Text::new("t1")?).task.as_str(), "t1");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(task: Text) -> Self {
        Self { task }
    }
}
