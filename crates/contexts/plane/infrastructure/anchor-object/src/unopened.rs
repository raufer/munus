// SPDX-License-Identifier: Apache-2.0
//! Why an anchor as an object was not made or opened: what the opening found, and what the anchor
//! needs.
//!
//! An opening checks its settings before it asks the server anything, and each setting it refuses
//! is a member of its own. It then asks the server to show that it honours a conditional write, by
//! the probe object beside the anchor: a server that ignores the condition would let a second
//! writer overwrite the first, so it is refused, by a member whose words name the fix.

use std::fmt;

use store::Error;

/// Names why an anchor as an object was not made or opened.
///
/// # Examples
///
/// ```
/// use munus_anchor_object::Unopened;
///
/// let later = Unopened::Version { holds: 2, reads: 1 };
/// assert_eq!(
///     later.to_string(),
///     "the object holds an anchor at format 2, and the anchor reads format 1"
/// );
/// assert_eq!(store::Error::from(later), store::Error::Unreadable);
/// assert_eq!(store::Error::from(Unopened::Unconditional), store::Error::Unavailable);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unopened {
    /// What the anchor answers in place of the object: unavailable where the server does not
    /// answer, where the object is missing for `at`, or where an object is already there for
    /// `new`; unreadable where the object holds no anchor.
    Anchor(Error),
    /// The object holds an anchor at another format than the one this crate reads.
    Version {
        /// The format the object holds.
        holds: u64,
        /// The format this crate reads and writes.
        reads: u64,
    },
    /// The opening was asked outside a Tokio runtime, which the client's requests run on.
    Runtime,
    /// The settings name no bucket.
    Bucket,
    /// The prefix is not whole segments of a key with no `/` at either end.
    Prefix {
        /// The prefix given.
        prefix: String,
    },
    /// The endpoint is not an address of `http` or `https` with a host and no keys in it.
    Endpoint {
        /// The endpoint given.
        endpoint: String,
    },
    /// The endpoint is plain `http` to a host that is not the loopback address.
    Plain {
        /// The host it names.
        host: String,
    },
    /// The settings name no region.
    Region,
    /// The settings' keys have no id or no secret.
    Keys,
    /// The server did not refuse a second create of the probe object, or an update of it on an
    /// `ETag` it never gave.
    Unconditional,
}

impl Unopened {
    /// Returns what the opening found and what the anchor needs, in full sentences.
    #[must_use]
    pub fn words(&self) -> String {
        match self {
            Self::Anchor(error) => error.to_string(),
            Self::Version { holds, reads } => format!(
                "the object holds an anchor at format {holds}, and the anchor reads format {reads}"
            ),
            Self::Runtime => String::from(
                "the anchor was opened outside a Tokio runtime, and its requests run on the \
                 runtime it is called on, with its input and its time",
            ),
            Self::Bucket => String::from("the settings name no bucket, and the anchor needs one"),
            Self::Prefix { prefix } => format!(
                "the prefix `{prefix}` is not whole segments of a key, and the anchor needs \
                 segments joined by `/` with none at either end, or no prefix"
            ),
            Self::Endpoint { endpoint } => format!(
                "the endpoint `{endpoint}` is not an address of `https` or `http` with a host, \
                 and the anchor takes its keys from the settings alone, never from the address"
            ),
            Self::Plain { host } => format!(
                "the endpoint is plain `http` to `{host}`, and the anchor takes plain `http` only \
                 to the loopback address, since a reply not sent over TLS can be changed on its \
                 way: use `https`"
            ),
            Self::Region => String::from(
                "the settings name no region, and the anchor signs every request for one",
            ),
            Self::Keys => String::from(
                "the settings' keys have no id or no secret, and the anchor signs every request \
                 with both",
            ),
            Self::Unconditional => String::from(
                "the server did not refuse a second create of the probe object, or an update of \
                 it on an ETag it never gave, so a second writer could overwrite the first: use \
                 a server, or a version of it, that honours `If-None-Match` and `If-Match` on \
                 `PutObject`",
            ),
        }
    }
}

// jscpd:ignore-start: each adapter's `Unopened` is a sum of its own, shown and turned into the port's error as its neighbours' are
impl fmt::Display for Unopened {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.words())
    }
}

impl std::error::Error for Unopened {}

impl From<Error> for Unopened {
    fn from(error: Error) -> Self {
        Self::Anchor(error)
    }
}

impl From<Unopened> for Error {
    /// Returns what the port answers for an anchor not opened: what the anchor answered, an
    /// object at another format as unreadable, and every other refusal as unavailable.
    fn from(unopened: Unopened) -> Self {
        match unopened {
            Unopened::Anchor(error) => error,
            Unopened::Version { .. } => Self::Unreadable,
            Unopened::Runtime
            | Unopened::Bucket
            | Unopened::Prefix { .. }
            | Unopened::Endpoint { .. }
            | Unopened::Plain { .. }
            | Unopened::Region
            | Unopened::Keys
            | Unopened::Unconditional => Self::Unavailable,
        }
    }
}
// jscpd:ignore-end
