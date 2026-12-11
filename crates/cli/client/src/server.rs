// SPDX-License-Identifier: Apache-2.0
//! The server a client calls, named by its URL, in one written form, so that a retry names its server as its caller did and two spellings of one URL are one server.
//!
//! A server is named by its URL and not by an address, because an address is
//! what a name resolved to once: a later process may resolve it to another,
//! and would withhold every retry of the first. So the URL is the server's
//! name in a literal retry, and a client's server is the same URL or another
//! server. The client parses the URL itself, with hyper's reader of URIs, and
//! takes only what it can call: `http`, a host and a port.

use std::fmt;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::str::FromStr;

use hyper::Uri;
use hyper::http::uri::Scheme;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The port of a URL of `http` that names none.
const HTTP_PORT: u16 = 80;

/// The server a client calls, named by its URL: `http://`, a host, which is a name or an address, and a port.
///
/// It is written in one form, `http://<host>:<port>`: the host in lower
/// case, an address as the standard library writes it, one of IPv6 in
/// brackets, and the port always, 80 where the URL names none. Two URLs that
/// differ only in those ways are one server; a name and the address it
/// resolves to are two. It is read from a URL of `http` with a host, and
/// nothing after it but a `/`: no user, no path, query or fragment, since a
/// server of the API's version 1 is called at its root.
///
/// # Examples
///
/// ```
/// use std::net::SocketAddr;
/// use munus_client::{Server, Uncallable};
///
/// let server: Server = "HTTP://LocalHost:7117/".parse()?;
/// assert_eq!(server.to_string(), "http://localhost:7117");
///
/// let address = Server::from(SocketAddr::from(([127, 0, 0, 1], 7117)));
/// assert_eq!(address, "http://127.0.0.1:7117".parse()?);
/// assert_ne!(address, server);
///
/// assert_eq!("https://localhost:7117".parse::<Server>(), Err(Uncallable));
/// # Ok::<(), Uncallable>(())
/// ```
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Server {
    /// The host as the URL is written with it: a name in lower case, or an address, IPv6 in brackets.
    host: String,
    /// The port.
    port: u16,
}

impl Server {
    /// Returns the server's host and port as a `host` header states them, which is also what a connection is made to: an address, or each address a name resolves to.
    pub(crate) fn authority(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// A text that names no server the client calls: no URL, or one of another scheme than `http`, with no host, or with a user, a path, a query or a fragment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uncallable;

impl fmt::Display for Uncallable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "The server is no URL the client calls: `http://`, a host and a port, with no user, path, query or fragment.",
        )
    }
}

impl std::error::Error for Uncallable {}

impl From<SocketAddr> for Server {
    /// Returns the server at `address`, whose URL is `http://` and the address.
    fn from(address: SocketAddr) -> Self {
        Self {
            host: written(address.ip()),
            port: address.port(),
        }
    }
}

impl FromStr for Server {
    type Err = Uncallable;

    /// Returns the server that the URL `text` names.
    ///
    /// # Errors
    ///
    /// [`Uncallable`] where `text` is no URL of `http` with a host, or names a
    /// user, a path, a query or a fragment.
    fn from_str(text: &str) -> Result<Self, Uncallable> {
        let url: Uri = text.parse().map_err(|_| Uncallable)?;
        let authority = url.authority().ok_or(Uncallable)?;
        let whole = url.scheme() == Some(&Scheme::HTTP)
            && !authority.as_str().contains('@')
            && url.path() == "/"
            && url.query().is_none()
            && !text.contains('#')
            && !authority.host().is_empty();
        if !whole {
            return Err(Uncallable);
        }
        let host = authority.host();
        let inner = (host.strip_prefix('[')).and_then(|inner| inner.strip_suffix(']'));
        let host = match inner {
            Some(inner) => written(IpAddr::V6(
                inner.parse::<Ipv6Addr>().map_err(|_| Uncallable)?,
            )),
            None => host
                .parse::<IpAddr>()
                .map_or_else(|_| host.to_ascii_lowercase(), written),
        };
        Ok(Self {
            host,
            port: authority.port_u16().unwrap_or(HTTP_PORT),
        })
    }
}

impl fmt::Display for Server {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "http://{}:{}", self.host, self.port)
    }
}

impl fmt::Debug for Server {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("Server")
            .field(&format_args!("{self}"))
            .finish()
    }
}

impl Serialize for Server {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Server {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// Returns `address` as a URL's host writes it: as the standard library writes it, one of IPv6 in brackets.
fn written(address: IpAddr) -> String {
    match address {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => format!("[{v6}]"),
    }
}

#[cfg(test)]
mod tests {
    use super::{Server, Uncallable};

    /// A URL is read as the server it names, in one written form, and a URL the client cannot call
    /// is refused.
    ///
    /// Scenario: URLs of a name and of addresses of both kinds, with and without a port and a last
    /// `/`, in upper case and lower; and URLs that name another scheme, no scheme, a user, a path,
    /// a query, a fragment, no host, or an address of IPv6 that is not one.
    ///
    /// Expected behavior:
    /// - each of the first is the server written as `http://`, the host in lower case or as the
    ///   standard library writes its address, and the port, 80 where none is named;
    /// - each of the second is refused as a URL the client does not call.
    #[test]
    fn a_url_is_read_as_the_server_it_names_in_one_form_and_one_the_client_cannot_call_is_refused()
    {
        let read = [
            ("http://127.0.0.1:7117", "http://127.0.0.1:7117"),
            ("http://127.0.0.1:7117/", "http://127.0.0.1:7117"),
            ("HTTP://LocalHost:7117", "http://localhost:7117"),
            ("http://munus.example", "http://munus.example:80"),
            ("http://[::1]:7117", "http://[::1]:7117"),
            ("http://[0:0:0:0:0:0:0:1]:7117", "http://[::1]:7117"),
            (
                "http://[::FFFF:127.0.0.1]:7117",
                "http://[::ffff:127.0.0.1]:7117",
            ),
        ];
        let refused = [
            "https://127.0.0.1:7117",
            "127.0.0.1:7117",
            "localhost",
            "http://ana@127.0.0.1:7117",
            "http://127.0.0.1:7117/v1",
            "http://127.0.0.1:7117/?a=b",
            "http://127.0.0.1:7117/#top",
            "http://:7117",
            "http://[::g]:7117",
            "",
        ];

        for (url, written) in read {
            assert_eq!(
                url.parse::<Server>().map(|server| server.to_string()),
                Ok(written.to_owned()),
                "{url}"
            );
        }
        for url in refused {
            assert_eq!(url.parse::<Server>(), Err(Uncallable), "{url}");
        }
    }
}
