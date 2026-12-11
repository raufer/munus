// SPDX-License-Identifier: Apache-2.0
//! Who is calling, in development: the host a call names, the token it carries, and the principal
//! it states, which the server believes in development alone.
//!
//! A call names `127.0.0.1` or `localhost`, with any port, in its `Host` and in its address where
//! it gives one in full, so that a web page whose own name was rebound to this machine is not
//! served. It carries `authorization: Bearer <token>`, the one header, compared with the token in
//! a time that does not depend on where the two differ. It states its principal in
//! `munus-principal`, as UTF-8 text.

use std::fmt;
use std::hint::black_box;

use hyper::header::{AUTHORIZATION, HOST, HeaderMap};
use hyper::http::request::Parts;
use wire::Text;

/// The header that states the principal a call is made by.
pub(crate) const PRINCIPAL: &str = "munus-principal";

/// The token a server lets a call in by, as the call's `authorization` header carries it.
///
/// It is never shown: its `Debug` names no byte of it, and no answer or refusal carries it.
///
/// # Examples
///
/// ```
/// use munus_api_http::Token;
///
/// let token = Token::new("dev_0123");
/// assert_eq!(format!("{token:?}"), "Token(…)");
/// ```
#[derive(Clone)]
pub struct Token {
    /// `Bearer `, then the token, as the header's value carries them.
    expected: Vec<u8>,
}

impl Token {
    /// Returns the token `token`, which a call carries as `authorization: Bearer <token>`.
    #[must_use]
    pub fn new(token: &str) -> Self {
        Self {
            expected: format!("Bearer {token}").into_bytes(),
        }
    }

    /// Says whether the call whose headers are `headers` carries this token, in one
    /// `authorization` header, compared in a time that does not depend on where they differ.
    pub(crate) fn lets_in(&self, headers: &HeaderMap) -> bool {
        let mut given = headers.get_all(AUTHORIZATION).iter();
        let (Some(given), None) = (given.next(), given.next()) else {
            return false;
        };
        same(&self.expected, given.as_bytes())
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Token(…)")
    }
}

/// Says whether `expected` and `given` hold the same bytes, reading every byte of `given` where
/// the lengths agree, so that the time it takes says nothing of where they differ. Their lengths
/// may differ at once: a token's length is no secret.
fn same(expected: &[u8], given: &[u8]) -> bool {
    if expected.len() != given.len() {
        return false;
    }
    let differ = (expected.iter().zip(given))
        .fold(0_u8, |differ, (one, other)| differ | black_box(one ^ other));
    black_box(differ) == 0
}

/// Says whether the call whose head is `head` names this machine's loopback address, as
/// `127.0.0.1` or `localhost` with any port or none: in one `Host` header, and in its address
/// where it gives one in full.
pub(crate) fn names_us(head: &Parts) -> bool {
    let mut hosts = head.headers.get_all(HOST).iter();
    let (Some(host), None) = (hosts.next(), hosts.next()) else {
        return false;
    };
    let in_the_address = head
        .uri
        .authority()
        .is_none_or(|authority| ours(authority.as_str()));
    in_the_address && host.to_str().is_ok_and(ours)
}

/// Says whether `host`, as a `Host` header writes it, is `127.0.0.1` or `localhost`, with a port
/// of digits or none.
fn ours(host: &str) -> bool {
    let name = match host.rsplit_once(':') {
        Some((name, port))
            if !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            name
        }
        Some(_) => return false,
        None => host,
    };
    name == "127.0.0.1" || name.eq_ignore_ascii_case("localhost")
}

/// Returns the principal that the call whose headers are `headers` states, in one
/// `munus-principal` header, as UTF-8 text.
///
/// # Errors
///
/// What the reader says of a header that is missing, given twice, empty or not UTF-8.
pub(crate) fn principal(headers: &HeaderMap) -> Result<Text, String> {
    let mut stated = headers.get_all(PRINCIPAL).iter();
    let value = match (stated.next(), stated.next()) {
        (Some(value), None) => value,
        (None, _) => {
            return Err(format!(
                "missing header `{PRINCIPAL}`: a call states the principal it is made by"
            ));
        }
        (Some(_), Some(_)) => {
            return Err(format!(
                "the header `{PRINCIPAL}` is given twice, and a call is made by one principal"
            ));
        }
    };
    let text = std::str::from_utf8(value.as_bytes())
        .map_err(|_| format!("the header `{PRINCIPAL}` is not UTF-8 text"))?;
    Text::new(text).map_err(|_| format!("the header `{PRINCIPAL}` is empty"))
}

#[cfg(test)]
mod tests {
    use super::{ours, same};

    /// A host is ours only as `127.0.0.1` or `localhost`, with a port of digits or none.
    ///
    /// Scenario: hosts as a `Host` header writes them: the two names alone, with a port, in
    /// capitals, with an empty port, a port that is no number, another name, a name that only
    /// begins with ours, and the IPv6 loopback.
    ///
    /// Expected behavior:
    /// - the two names, alone, with a port and `localhost` in capitals, are ours;
    /// - every other is not.
    #[test]
    fn a_host_is_ours_only_as_the_loopback_s_two_names_with_any_port() {
        let ours_all = [
            "127.0.0.1",
            "localhost",
            "127.0.0.1:7117",
            "localhost:0",
            "LOCALHOST:65535",
        ];
        let not_ours = [
            "127.0.0.1:",
            "localhost:http",
            "evil.example",
            "evil.example:7117",
            "127.0.0.1.evil.example",
            "localhost.evil.example:7117",
            "[::1]:7117",
            "",
        ];

        assert!(ours_all.iter().all(|host| ours(host)), "{ours_all:?}");
        assert!(!not_ours.iter().any(|host| ours(host)), "{not_ours:?}");
    }

    /// Two tokens are the same only byte for byte.
    ///
    /// Scenario: a token beside itself, beside one that differs in its first byte, in its last,
    /// beside one shorter and one longer.
    ///
    /// Expected behavior:
    /// - it is the same as itself alone.
    #[test]
    fn two_tokens_are_the_same_only_byte_for_byte() {
        let token = b"Bearer dev_0123";

        let compared = [
            &b"Bearer dev_0123"[..],
            b"bearer dev_0123",
            b"Bearer dev_0124",
            b"Bearer dev_012",
            b"Bearer dev_01234",
        ]
        .map(|given| same(token, given));

        assert_eq!(compared, [true, false, false, false, false]);
    }
}
