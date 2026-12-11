// SPDX-License-Identifier: Apache-2.0
//! The literal retry of an act: everything that names the act at its server, and the bytes it was first sent as, in a form that outlives the process.
//!
//! An id is scoped to its author, the principal and the seat it named (§9,
//! clause 3), so the same bytes sent by another principal are another act. A
//! retry therefore names its server and its principal beside its space, its id
//! and its bytes, and only a client of both sends it. It never holds the
//! token, which is the client's own.

use std::borrow::Cow;
use std::net::SocketAddr;

use serde::{Deserialize, Serialize, Serializer};
use wire::{Act, Digest, Receipt, Text};

/// The literal retry of an act: its server, the principal it was made by, its space, its id and the bytes it was first sent as, which a retry sends again.
///
/// It is written as one JSON object of those five, `server`, `principal`,
/// `space`, `id` and `body`, the bytes as a text, so that a command can print
/// it as its next action and a later process can read it back and send it with
/// [`Client::again`](crate::Client::again). It never holds the token. A text
/// is refused whose `body` is not an act, or is an act of another id than
/// `id`; a field that this version does not know is ignored.
///
/// # Examples
///
/// ```
/// use std::net::SocketAddr;
/// use std::num::NonZeroU32;
/// use munus_client::{Client, Retry};
/// use wire::{Act, ActName, MadeAs, Text};
///
/// let nobody = SocketAddr::from(([127, 0, 0, 1], 1));
/// let client = Client::new(nobody, "dev_0123", &Text::new("ana")?)?.attempts(NonZeroU32::MIN);
/// let act = Act::new(Text::new("a1")?, ActName::Attend, MadeAs::Owner);
/// let failure = client.act(&Text::new("dev")?, &act).unwrap_err();
/// let printed = serde_json::to_string(failure.retry().unwrap())?;
/// assert_eq!(printed, r#"{"server":"127.0.0.1:1","principal":"ana","space":"dev","id":"a1","body":"{\"id\":\"a1\",\"act\":\"attend\",\"as\":\"owner\",\"declared\":[]}"}"#);
///
/// let retry: Retry = serde_json::from_str(&printed)?;
/// assert_eq!(client.again(&retry).unwrap_err().retry(), Some(&retry));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Written<'static>")]
pub struct Retry {
    server: SocketAddr,
    principal: Text,
    space: Text,
    id: Text,
    body: String,
    digest: Digest<Act>,
}

/// A retry as it is written and read: what it names, without the digest, which its bytes give.
#[derive(Serialize, Deserialize)]
struct Written<'a> {
    /// The address of the server the act was sent to.
    server: SocketAddr,
    /// The principal it was made by.
    principal: Cow<'a, Text>,
    /// The space it was sent to.
    space: Cow<'a, Text>,
    /// Its id.
    id: Cow<'a, Text>,
    /// The bytes it was first sent as.
    body: Cow<'a, str>,
}

impl Serialize for Retry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Written {
            server: self.server,
            principal: Cow::Borrowed(&self.principal),
            space: Cow::Borrowed(&self.space),
            id: Cow::Borrowed(&self.id),
            body: Cow::Borrowed(&self.body),
        }
        .serialize(serializer)
    }
}

impl TryFrom<Written<'static>> for Retry {
    type Error = String;

    fn try_from(written: Written<'static>) -> Result<Self, String> {
        let body = written.body.into_owned();
        let (id, digest) =
            named(&body).map_err(|said| format!("the retry's `body` is not an act: {said}"))?;
        if id != *written.id {
            return Err(format!(
                "the retry's `body` is the act `{}`, and its `id` is `{}`",
                id.as_str(),
                written.id.as_str()
            ));
        }
        Ok(Self {
            server: written.server,
            principal: written.principal.into_owned(),
            space: written.space.into_owned(),
            id,
            body,
            digest,
        })
    }
}

impl Retry {
    /// Returns the retry of `act`, sent to the space `space` of the server `server` by `principal`.
    ///
    /// # Errors
    ///
    /// What the wire says of an act that it could not read back, as one that
    /// holds a whole number past ±9007199254740991: no server could read it,
    /// and it has no digest to know its receipt by.
    pub(crate) fn of(
        server: SocketAddr,
        principal: &Text,
        space: &Text,
        act: &Act,
    ) -> Result<Self, String> {
        let body = serde_json::to_string(act).map_err(|said| said.to_string())?;
        let (id, digest) = named(&body)?;
        Ok(Self {
            server,
            principal: principal.clone(),
            space: space.clone(),
            id,
            body,
            digest,
        })
    }

    /// Says what of `receipt` names another act than this one, and nothing where its id and its digest are this act's (§9, clause 3).
    pub(crate) fn amiss(&self, receipt: &Receipt) -> Option<String> {
        if receipt.id != self.id {
            Some("the receipt is of another act's id".to_owned())
        } else if receipt.digest != self.digest {
            Some("the receipt is of another act, by its digest, under the act's id".to_owned())
        } else {
            None
        }
    }

    /// Returns the address of the server the act was sent to.
    #[must_use]
    pub const fn server(&self) -> SocketAddr {
        self.server
    }

    /// Returns the principal the act was made by, to which its id is scoped (§9, clause 3).
    #[must_use]
    pub const fn principal(&self) -> &Text {
        &self.principal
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

/// Returns the id and the digest of the act that `body` is, read as a server reads it.
fn named(body: &str) -> Result<(Text, Digest<Act>), String> {
    let act: Act = serde_json::from_str(body).map_err(|said| said.to_string())?;
    let digest = act.digest().map_err(|said| said.to_string())?;
    Ok((act.id, digest))
}
