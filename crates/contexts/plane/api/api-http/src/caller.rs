// SPDX-License-Identifier: Apache-2.0
//! Who is calling, in development: the host a call names, the token it carries, and the principal
//! it states, which the server believes in development alone.
//!
//! A call names `127.0.0.1` or `localhost`, with any port, in its `Host` and in its address where
//! it gives one in full, so that a web page whose own name was rebound to this machine is not
//! served; neither is believed over the other. It carries `authorization: Bearer <token>`, the one
//! header, its scheme read in any case as RFC 9110 allows, and its token compared with the
//! server's by `subtle`, in a time that does not depend on where the two differ. It states its
//! principal in `munus-principal`, as UTF-8 text.

use std::fmt;

use hyper::header::{AUTHORIZATION, HOST, HeaderMap};
use hyper::http::request::Parts;
use subtle::ConstantTimeEq;
use wire::Text;

/// The header that states the principal a call is made by.
pub(crate) const PRINCIPAL: &str = "munus-principal";

/// The scheme of `authorization` that carries the token, read in any case.
const SCHEME: &[u8] = b"Bearer";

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
    /// The token's bytes.
    token: Vec<u8>,
}

impl Token {
    /// Returns the token `token`, which a call carries as `authorization: Bearer <token>`.
    #[must_use]
    pub fn new(token: &str) -> Self {
        Self {
            token: token.as_bytes().to_vec(),
        }
    }

    /// Says whether the call whose headers are `headers` carries this token, in one
    /// `authorization` header: the scheme `Bearer`, in any case, one space or more, and the token,
    /// compared by `subtle` in a time that does not depend on where the two differ.
    pub(crate) fn lets_in(&self, headers: &HeaderMap) -> bool {
        let mut given = headers.get_all(AUTHORIZATION).iter();
        let (Some(given), None) = (given.next(), given.next()) else {
            return false;
        };
        let value = given.as_bytes();
        let Some(space) = value.iter().position(|byte| *byte == b' ') else {
            return false;
        };
        let (scheme, credentials) = value.split_at(space);
        let credentials = credentials.trim_ascii_start();
        scheme.eq_ignore_ascii_case(SCHEME) && bool::from(self.token.as_slice().ct_eq(credentials))
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Token(…)")
    }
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
    use hyper::header::{AUTHORIZATION, HeaderMap, HeaderValue};

    use super::{Token, ours};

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

    /// A call is let in by the token alone, after the scheme `Bearer` in any case, in one header.
    ///
    /// Scenario: the token `dev_0123`, and calls whose `authorization` is: the scheme and the
    /// token; the scheme in lower case and in capitals; two spaces between them; the token with a
    /// character more, or one less; another scheme; the scheme with no space; the scheme alone;
    /// the token alone; the right header twice; and none.
    ///
    /// Expected behavior:
    /// - the first four are let in;
    /// - every other is not.
    #[test]
    fn a_call_is_let_in_by_the_token_alone_after_the_scheme_in_any_case() {
        let token = Token::new("dev_0123");
        let headers = |values: &[&str]| {
            let mut headers = HeaderMap::new();
            for value in values {
                headers.append(AUTHORIZATION, HeaderValue::from_str(value).unwrap());
            }
            headers
        };
        let let_in = [
            "Bearer dev_0123",
            "bearer dev_0123",
            "BEARER dev_0123",
            "Bearer  dev_0123",
        ]
        .map(|value| token.lets_in(&headers(&[value])));
        let kept_out = [
            headers(&["Bearer dev_01234"]),
            headers(&["Bearer dev_012"]),
            headers(&["Basic dev_0123"]),
            headers(&["Bearerdev_0123"]),
            headers(&["Bearer"]),
            headers(&["dev_0123"]),
            headers(&["Bearer dev_0123", "Bearer dev_0123"]),
            headers(&[]),
        ]
        .map(|headers| token.lets_in(&headers));

        assert_eq!(let_in, [true; 4]);
        assert_eq!(kept_out, [false; 8]);
    }
}
