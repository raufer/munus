// SPDX-License-Identifier: Apache-2.0
//! What a call answers when no typed answer came: one failure, of one class, and for an act left unsure its literal retry.
//!
//! The class is what an exit class is made from: a refusal carries the
//! problem the server answered, whose code sets one; the others are the
//! client's own. An act whose fate the answer does not say, because none came
//! whole, or one came that is not its shape, or the server failed in a way
//! other than a stop as not built (501), hands back its id and the bytes it
//! was sent as, so that its author can send it again under that id (§9,
//! clause 3). A 501 is decided, as a refusal of 400 to 499 is: the act was
//! stopped before anything was kept, and sent again it meets the same stop.

use std::fmt;

use wire::{Problem, Text};

/// The status of a stop as not built, which keeps nothing and meets the same stop when sent again.
const NOT_BUILT: u16 = 501;

/// What a call answers when no typed answer came: its class, and for an act left unsure its literal retry.
///
/// # Examples
///
/// ```no_run
/// use std::net::SocketAddr;
/// use munus_client::{Class, Client};
/// use wire::{Act, ActName, MadeAs, Text};
///
/// let client = Client::new(SocketAddr::from(([127, 0, 0, 1], 7117)), "dev_0123", &Text::new("ana")?)?;
/// let act = Act::new(Text::new("a1")?, ActName::Attend, MadeAs::Seat(Text::new("agent/ana")?));
/// if let Err(failure) = client.act(&Text::new("dev")?, &act) {
///     if let Some(retry) = failure.retry() {
///         client.again(retry)?;
///     }
/// }
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    class: Class,
    retry: Option<Box<Retry>>,
}

impl Failure {
    /// Returns the failure of a signal, a read or a wait, which carries no retry: each writes nothing, and is made again as it was.
    pub(crate) const fn of(class: Class) -> Self {
        Self { class, retry: None }
    }

    /// Returns the failure of an act: with its retry where the answer leaves the act unsure, and without one where the server decided it, a stop as not built included.
    pub(crate) fn of_act(class: Class, retry: &Retry) -> Self {
        let unsure = match &class {
            Class::Refused(problem) => problem.status() >= 500 && problem.status() != NOT_BUILT,
            Class::Transport(_) | Class::NotTheShape { .. } => true,
            Class::Unauthenticated => false,
        };
        Self {
            class,
            retry: unsure.then(|| Box::new(retry.clone())),
        }
    }

    /// Returns the class of the failure, which an exit class is made from.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::num::NonZeroU32;
    /// use munus_client::{Class, Client, Transport};
    /// use wire::{MadeAs, Read, Text, Thing};
    ///
    /// let nobody = SocketAddr::from(([127, 0, 0, 1], 1));
    /// let client = Client::new(nobody, "dev_0123", &Text::new("ana")?)?.attempts(NonZeroU32::MIN);
    /// let read = Read::new(MadeAs::Owner, Thing::Task(Text::new("t1")?));
    /// let failure = client.read(&Text::new("dev")?, &read).unwrap_err();
    /// assert_eq!(failure.class(), &Class::Transport(Transport::Unreached));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn class(&self) -> &Class {
        &self.class
    }

    /// Returns the literal retry of an act the answer left unsure, and nothing for a call the server decided or one that is not an act.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::num::NonZeroU32;
    /// use munus_client::Client;
    /// use wire::{Act, ActName, MadeAs, Text};
    ///
    /// let nobody = SocketAddr::from(([127, 0, 0, 1], 1));
    /// let client = Client::new(nobody, "dev_0123", &Text::new("ana")?)?.attempts(NonZeroU32::MIN);
    /// let act = Act::new(Text::new("a1")?, ActName::Attend, MadeAs::Seat(Text::new("agent/ana")?));
    /// let failure = client.act(&Text::new("dev")?, &act).unwrap_err();
    /// let retry = failure.retry().unwrap();
    /// assert_eq!(retry.id().as_str(), "a1");
    /// assert_eq!(retry.body(), serde_json::to_string(&act)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn retry(&self) -> Option<&Retry> {
        self.retry.as_deref()
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.class {
            Class::Refused(problem) => write!(
                formatter,
                "The server refused the call, `{}`: {}",
                problem.refusal().code().name(),
                problem.refusal().message()
            ),
            Class::Unauthenticated => {
                formatter.write_str("The server did not take the call's token.")
            }
            Class::Transport(transport) => formatter.write_str(transport.says()),
            Class::NotTheShape { status, said } => write!(
                formatter,
                "The answer, of status {status}, is not the call's shape: {said}."
            ),
        }
    }
}

impl std::error::Error for Failure {}

/// The class of a failure: refused, unauthenticated, transport, or an answer that is not the call's shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Class {
    /// The server refused the call, in the problem it answered: its code, reason, details, fix and the rule that refused.
    Refused(Box<Problem>),
    /// The server did not take the call's token, and said nothing more.
    Unauthenticated,
    /// No whole answer came, for the reason it names.
    Transport(Transport),
    /// An answer came that is neither the call's shape nor a problem.
    NotTheShape {
        /// The status of the answer.
        status: u16,
        /// What the reader said of the answer.
        said: String,
    },
}

/// Why no whole answer came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    /// The call was not sent: its request could not be made, or the client could not start.
    Unsent,
    /// No connection was made to the server.
    Unreached,
    /// The connection closed before the whole answer came.
    Dropped,
    /// The whole answer did not come within the call's time.
    Late,
}

impl Transport {
    /// Returns what happened, in one sentence.
    const fn says(self) -> &'static str {
        match self {
            Self::Unsent => {
                "The call was not sent: its request could not be made, or the client could not start."
            }
            Self::Unreached => "No connection was made to the server.",
            Self::Dropped => "The connection closed before the whole answer came.",
            Self::Late => "The whole answer did not come within the call's time.",
        }
    }
}

/// The literal retry of an act: its space, its id and the bytes it was first sent as, which a retry sends again.
///
/// # Examples
///
/// ```
/// use std::net::SocketAddr;
/// use std::num::NonZeroU32;
/// use munus_client::Client;
/// use wire::{Act, ActName, MadeAs, Text};
///
/// let nobody = SocketAddr::from(([127, 0, 0, 1], 1));
/// let client = Client::new(nobody, "dev_0123", &Text::new("ana")?)?.attempts(NonZeroU32::MIN);
/// let act = Act::new(Text::new("a1")?, ActName::Attend, MadeAs::Seat(Text::new("agent/ana")?));
/// let failure = client.act(&Text::new("dev")?, &act).unwrap_err();
/// let retry = failure.retry().unwrap();
/// assert_eq!(retry.space().as_str(), "dev");
/// assert_eq!(client.again(retry).unwrap_err().retry(), Some(retry));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retry {
    space: Text,
    id: Text,
    body: String,
}

impl Retry {
    /// Returns the retry of the act whose id is `id`, sent to `space` as `body`.
    pub(crate) const fn new(space: Text, id: Text, body: String) -> Self {
        Self { space, id, body }
    }

    /// Returns the space the act was sent to.
    #[must_use]
    pub const fn space(&self) -> &Text {
        &self.space
    }

    /// Returns the act's id, which its author made before it was first sent.
    #[must_use]
    pub const fn id(&self) -> &Text {
        &self.id
    }

    /// Returns the bytes the act was first sent as, which a retry sends again, byte for byte.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }
}

/// What a header cannot carry, which a client is refused at its making for.
///
/// # Examples
///
/// ```
/// use std::net::SocketAddr;
/// use munus_client::{Client, Unsendable};
/// use wire::Text;
///
/// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
/// let made = Client::new(server, "dev_01\n23", &Text::new("ana")?);
/// assert_eq!(made.unwrap_err(), Unsendable::Token);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsendable {
    /// The token holds a character that a header cannot carry, a control character.
    Token,
    /// The principal holds a character that a header cannot carry, a control character.
    Principal,
}

impl fmt::Display for Unsendable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Token => "The token holds a control character, which a header cannot carry.",
            Self::Principal => {
                "The principal holds a control character, which a header cannot carry."
            }
        })
    }
}

impl std::error::Error for Unsendable {}
