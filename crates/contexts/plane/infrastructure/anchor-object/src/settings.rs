// SPDX-License-Identifier: Apache-2.0
//! What an anchor as an object is opened with: the bucket, the prefix of its objects' keys, the
//! server and its region, how a request names the bucket, and the keys it signs with; and the
//! checks of them that an opening makes before it asks the server anything.
//!
//! The crate reads no variable of the environment and asks no other source of keys: the host
//! gives every value. A plain `http` endpoint is taken only on the loopback address, since a reply
//! that is not sent over TLS can be changed on its way and the anchor would hold what it said.

use std::fmt;

use object_store::path::Path;

use crate::unopened::Unopened;

/// Holds what an anchor as an object is opened with.
///
/// # Examples
///
/// ```
/// use munus_anchor_object::{Keys, Settings, Style};
///
/// let settings = Settings {
///     bucket: "munus".to_owned(),
///     prefix: "plane".to_owned(),
///     endpoint: Some("http://127.0.0.1:7070".to_owned()),
///     region: "us-east-1".to_owned(),
///     style: Style::Path,
///     keys: Keys {
///         id: "id".to_owned(),
///         secret: "secret".to_owned(),
///         token: None,
///     },
/// };
/// assert!(!format!("{settings:?}").contains("\"secret\""));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// The bucket that holds the anchor's objects.
    pub bucket: String,
    /// The prefix of their keys, whole segments with no `/` at either end: the anchor is
    /// `<prefix>/anchor`, or `anchor` where the prefix is empty.
    pub prefix: String,
    /// The server's address, `https://` or, on the loopback address alone, `http://`; none for
    /// the region's own endpoint of Amazon S3.
    pub endpoint: Option<String>,
    /// The region a request is signed for.
    pub region: String,
    /// How a request names the bucket.
    pub style: Style,
    /// The keys a request is signed with.
    pub keys: Keys,
}

/// Names how a request names the bucket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// In the path, after the endpoint's host: what most servers other than Amazon S3 take.
    Path,
    /// In the host, before the endpoint's: where an endpoint is given, it names the bucket's
    /// own host.
    VirtualHosted,
}

/// Holds the keys a request is signed with. Its `Debug` prints the id alone, and nothing prints
/// the secret or the token.
#[derive(Clone, PartialEq, Eq)]
pub struct Keys {
    /// The id of the access key.
    pub id: String,
    /// The secret of the access key.
    pub secret: String,
    /// The token of a session, where the keys are a session's.
    pub token: Option<String>,
}

impl fmt::Debug for Keys {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Keys")
            .field("id", &self.id)
            .field("secret", &"<redacted>")
            .field("token", &self.token.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

/// Names whether requests go over TLS or, on the loopback address alone, in plain HTTP.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Transport {
    /// Over TLS: `https`, or no endpoint.
    Tls,
    /// In plain HTTP, to the loopback address.
    Plain,
}

/// The hosts a plain `http` endpoint may name: the loopback address, as a number or by name.
const LOOPBACK: [&str; 3] = ["127.0.0.1", "::1", "localhost"];

/// Returns how requests go, once every setting is what the anchor needs, in the order of the
/// fields: the bucket, the prefix, the endpoint, the region, then the keys.
///
/// # Errors
///
/// The member of [`Unopened`] for the first setting that is not what the anchor needs.
pub(crate) fn checked(settings: &Settings) -> Result<Transport, Unopened> {
    if settings.bucket.is_empty() {
        return Err(Unopened::Bucket);
    }
    let parsed = Path::parse(&settings.prefix).map_err(|_| Unopened::Prefix {
        prefix: settings.prefix.clone(),
    })?;
    if parsed.as_ref() != settings.prefix {
        return Err(Unopened::Prefix {
            prefix: settings.prefix.clone(),
        });
    }
    let transport = match &settings.endpoint {
        None => Transport::Tls,
        Some(endpoint) => carried(endpoint)?,
    };
    if settings.region.is_empty() {
        return Err(Unopened::Region);
    }
    if settings.keys.id.is_empty() || settings.keys.secret.is_empty() {
        return Err(Unopened::Keys);
    }
    Ok(transport)
}

/// Returns how requests to `endpoint` go: over TLS for `https`, in plain HTTP for `http` to the
/// loopback address.
fn carried(endpoint: &str) -> Result<Transport, Unopened> {
    let refused = || Unopened::Endpoint {
        endpoint: endpoint.to_owned(),
    };
    let (transport, rest) = if let Some(rest) = endpoint.strip_prefix("https://") {
        (Transport::Tls, rest)
    } else if let Some(rest) = endpoint.strip_prefix("http://") {
        (Transport::Plain, rest)
    } else {
        return Err(refused());
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // Keys come in the settings' own field alone, never in the address.
    if authority.is_empty() || authority.contains('@') {
        return Err(refused());
    }
    match transport {
        Transport::Tls => Ok(Transport::Tls),
        Transport::Plain if LOOPBACK.contains(&host(authority).to_ascii_lowercase().as_str()) => {
            Ok(Transport::Plain)
        }
        Transport::Plain => Err(Unopened::Plain {
            host: host(authority).to_owned(),
        }),
    }
}

/// Returns the host of an address's authority, without its port and an IPv6 address's brackets.
fn host(authority: &str) -> &str {
    match authority.strip_prefix('[') {
        Some(bracketed) => bracketed.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    }
}

/// Returns the key of an object named `name` under a prefix that [`checked`] took: the name alone
/// under the empty prefix.
pub(crate) fn key(prefix: &str, name: &str) -> Path {
    Path::from(prefix).join(name)
}

#[cfg(test)]
mod tests;
