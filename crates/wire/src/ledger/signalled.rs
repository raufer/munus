// SPDX-License-Identifier: Apache-2.0
//! What a signal is answered with: what munus kept of it, a pull's turn and the tasks it shows, or the position a cursor leaves.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Content, Natural, Text, Unknown, expect};

/// What a signal is answered with, once munus has kept it (§1.3): of a pull, its turn and the tasks it shows; of a cursor, the position munus holds.
///
/// On the wire it is an object of one key, `pull` or `cursor`, as the signal
/// it answers. There is no answer of nothing: a pull whose turn holds nothing
/// shows an empty list. A later version may answer another signal: this one
/// keeps a key it does not know, as an [`Unknown<Signalled>`], with its value
/// as it came.
///
/// # Examples
///
/// ```
/// use munus_wire::{PullKept, Signalled, Text};
///
/// let line = r#"{"pull":{"turn":"u1","shown":[{"task":"t1","message":{"author":"agent/ana","kind":"post"}}]}}"#;
/// let signalled: Signalled = serde_json::from_str(line)?;
/// let Signalled::Pull(kept) = &signalled else {
///     return Err("the answer is a pull's".into());
/// };
/// assert_eq!(kept.shown[0].task.as_str(), "t1");
/// assert_eq!(serde_json::to_string(&signalled)?, line);
/// let nothing_new = Signalled::Pull(PullKept::new(Text::new("u1")?, Vec::new()));
/// assert_eq!(serde_json::to_string(&nothing_new)?, r#"{"pull":{"turn":"u1","shown":[]}}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Signalled {
    /// What a pull kept: its turn, and the tasks it shows (§4.6).
    Pull(PullKept),
    /// What a cursor kept: the position munus holds (§4.6).
    Cursor(CursorKept),
    /// An answer that this version does not know, by its key, with its value as it came.
    Unknown(Unknown<Self>, Value),
}

impl Signalled {
    /// The key of a pull's answer.
    pub const PULL: &'static str = "pull";
    /// The key of a cursor's answer.
    pub const CURSOR: &'static str = "cursor";
    /// Every key that this version knows.
    pub const KEYS: [&'static str; 2] = [Self::PULL, Self::CURSOR];
}

crate::open::keyed_sum!(
    Signalled,
    Answers,
    "what a signal is answered with, which is a JSON object of one key",
    "what a signal is answered with holds one key, `pull` or `cursor`",
    "What a signal is answered with: an object of one key, `pull` or `cursor`, as the signal it answers.",
    [Pull(PullKept) = PULL, Cursor(CursorKept) = CURSOR]
);

/// What a pull kept: the turn it opened or added to, and the tasks this pull shows in it, each once, in the order of the seat's head (§4.6).
///
/// They are every task the turn has fetched, by this pull or one before it,
/// that is still open and held by the runtime that pulled it, whatever its
/// cursor has passed: so the answer to the turn's last pull shows whatever its
/// `attend` may then end, and a pull whose answer was lost shows the same tasks
/// when it is made again, the turn's showing of each counted once. A task that
/// has ended or was given up since is left out, and the list is empty only
/// where the turn holds nothing. What a runtime owes before it attends a turn
/// of which a pull went unanswered is said at [`Pull`](crate::Pull).
///
/// # Examples
///
/// ```
/// use munus_wire::{MessageSeen, PullKept, Shown, Text};
///
/// let shown = Shown::new(Text::new("t1")?, MessageSeen::new(Text::new("agent/ana")?));
/// let kept = PullKept::new(Text::new("u1")?, vec![shown]);
/// assert_eq!(serde_json::to_string(&kept)?, r#"{"turn":"u1","shown":[{"task":"t1","message":{"author":"agent/ana"}}]}"#);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct PullKept {
    /// The turn, by its name (§4.6).
    pub turn: Text,
    /// The tasks this pull shows, in the order of the seat's head: every one the turn has fetched, by this pull or one before it, that is still open and held by the runtime that pulled it, whatever its cursor has passed. An `attend` of the turn may end any of them, so before a runtime attends a turn of which a pull went unanswered, it pulls again, after its last take and naming every task it holds, until a pull is answered with this list: a refused pull shows nothing, and one given up may still land after a later one.
    pub shown: Vec<Shown>,
}

/// How a pull's answer's fields are read.
#[derive(Deserialize)]
#[serde(remote = "PullKept")]
struct PullKeptFields {
    /// The turn.
    turn: Text,
    /// The tasks shown, from a list.
    #[serde(deserialize_with = "expect::list")]
    shown: Vec<Shown>,
}

expect::own_object!(PullKept, fields PullKeptFields, "what a pull kept, which is a JSON object");

impl PullKept {
    /// Returns what a pull kept in the turn named `turn`, showing `shown`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{PullKept, Text};
    ///
    /// assert!(PullKept::new(Text::new("u1")?, Vec::new()).shown.is_empty());
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(turn: Text, shown: Vec<Shown>) -> Self {
        Self { turn, shown }
    }
}

/// A task a pull shows, by its id, with its message as the task's receiver may see it (§4.1, §4.6).
///
/// # Examples
///
/// ```
/// use munus_wire::Shown;
///
/// let shown: Shown = serde_json::from_str(r#"{"task":"t1","message":{"author":"agent/ana"}}"#)?;
/// assert_eq!(shown.message.author.as_str(), "agent/ana");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Shown {
    /// The task, by its id.
    pub task: Text,
    /// The message it is the copy of, as its receiver may see it.
    pub message: MessageSeen,
}

/// How a task shown's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Shown")]
struct ShownFields {
    /// The task.
    task: Text,
    /// Its message.
    message: MessageSeen,
}

expect::own_object!(Shown, fields ShownFields, "a task shown, which is a JSON object");

impl Shown {
    /// Returns the task `task` shown with `message`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{MessageSeen, Shown, Text};
    ///
    /// let shown = Shown::new(Text::new("t1")?, MessageSeen::new(Text::new("agent/ana")?));
    /// assert_eq!(shown.task.as_str(), "t1");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(task: Text, message: MessageSeen) -> Self {
        Self { task, message }
    }
}

/// What a reader sees of a message: the seat it was said as, its kind, and what it says where its reader reads it at the grade of content (§4.1, §8.3; §13, the read `{message}`).
///
/// What it says is its `text`: the content its act carried, as the act
/// carried it, which the plane never interprets (§1.2). It is there only for a
/// reader that reads the message at the grade of content, its stakeholders by
/// default, the receiver and the sender (§8.1, step 3). A later version may add
/// a time to reply by, as a field an older reader ignores.
///
/// # Examples
///
/// ```
/// use munus_wire::{Content, MessageSeen, Text};
/// use serde_json::json;
///
/// let mut seen = MessageSeen::new(Text::new("agent/ana")?);
/// seen.kind = Some(Text::new("post")?);
/// seen.text = Some(Content::new(json!("A quote, please.")));
/// assert_eq!(
///     serde_json::to_string(&seen)?,
///     r#"{"author":"agent/ana","kind":"post","text":"A quote, please."}"#
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct MessageSeen {
    /// The seat it was said as (§4.1).
    pub author: Text,
    /// Its kind: `answer`, `post` or a declared kind's name, where it has one (§4.1, §6.6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub kind: Option<Text>,
    /// What it says: the content its act carried, which the plane never interprets, where its reader reads it at the grade of content (§1.2, §8.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Content")]
    pub text: Option<Content>,
}

/// How a message seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "MessageSeen")]
struct MessageSeenFields {
    /// The seat it was said as.
    author: Text,
    /// Its kind, where it has one.
    #[serde(default, deserialize_with = "expect::present")]
    kind: Option<Text>,
    /// What it says, where its reader reads it at the grade of content.
    #[serde(default, deserialize_with = "expect::present")]
    text: Option<Content>,
}

expect::own_object!(MessageSeen, fields MessageSeenFields, "a message seen, which is a JSON object");

impl MessageSeen {
    /// Returns what is seen of a message said as `author`, of no kind, with nothing of what it says.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{MessageSeen, Text};
    ///
    /// let seen = MessageSeen::new(Text::new("agent/ana")?);
    /// assert!(seen.kind.is_none() && seen.text.is_none());
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(author: Text) -> Self {
        Self {
            author,
            kind: None,
            text: None,
        }
    }
}

/// What a cursor kept: the position on the seat's head that munus holds as shown through, for the reporter's registration at that seat, once the cursor is kept (§4.6).
///
/// The furthest position reported is the one held, so a cursor behind it
/// leaves it where it is. Where munus holds none, the answer names none.
///
/// # Examples
///
/// ```
/// use munus_wire::{CursorKept, Natural};
///
/// let kept = CursorKept::new(Some(Natural::from(4)));
/// assert_eq!(serde_json::to_string(&kept)?, r#"{"kept":"4"}"#);
/// assert_eq!(serde_json::to_string(&CursorKept::new(None))?, "{}");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct CursorKept {
    /// The position held, on the seat's head, where munus holds one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub kept: Option<Natural>,
}

/// How a cursor's answer's fields are read.
#[derive(Deserialize)]
#[serde(remote = "CursorKept")]
struct CursorKeptFields {
    /// The position held, where munus holds one.
    #[serde(default, deserialize_with = "expect::present")]
    kept: Option<Natural>,
}

expect::own_object!(CursorKept, fields CursorKeptFields, "what a cursor kept, which is a JSON object");

impl CursorKept {
    /// Returns what a cursor kept: the position `kept`, or none.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{CursorKept, Natural};
    ///
    /// assert_eq!(CursorKept::new(Some(Natural::from(7))).kept.map(|kept| kept.get()), Some(7));
    /// ```
    #[must_use]
    pub const fn new(kept: Option<Natural>) -> Self {
        Self { kept }
    }
}
