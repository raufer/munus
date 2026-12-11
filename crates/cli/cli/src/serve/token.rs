// SPDX-License-Identifier: Apache-2.0
//! The development token: 128 random bits behind `dev_`, which every call
//! but a health check carries, made at the start. Where a start keeps it is
//! `data`'s.

use std::fmt;
use std::fs::File;
use std::io::Read as _;

use crate::Error;

/// What begins every token: it says that the token is a development credential.
const PREFIX: &str = "dev_";

/// How many random bytes a token carries: 128 bits.
const BYTES: usize = 16;

/// The system's device of random bytes, which Linux and macOS draw from their own generator, the
/// one their kernels seed.
const RANDOM: &str = "/dev/urandom";

/// A development token: `dev_` and 32 lower-case hexadecimal digits.
///
/// It is printed at the start, so a caller can carry it; its `Debug` form
/// hides it, so that no note of a fault carries it.
///
/// # Examples
///
/// ```
/// let token = munus_cli::serve::Token::read("dev_0123456789abcdef0123456789abcdef").ok_or("a token")?;
/// assert_eq!(format!("{token:?}"), "Token(dev_…)");
/// assert!(munus_cli::serve::Token::read("dev_0123").is_none());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl fmt::Debug for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Token({PREFIX}…)")
    }
}

impl Token {
    /// The pattern of a token, as a JSON Schema states it.
    pub const PATTERN: &'static str = "^dev_[0-9a-f]{32}$";

    /// Returns the token that `text` spells, or none when it is not one.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let digits = text.strip_prefix(PREFIX)?;
        let spelt = digits.len() == 2 * BYTES
            && digits
                .chars()
                .all(|digit| digit.is_ascii_digit() || ('a'..='f').contains(&digit));
        spelt.then(|| Self(text.to_owned()))
    }

    /// Returns the token as it is spelt.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the token that `bytes` spell, each byte as two hexadecimal digits.
    fn spelt(bytes: [u8; BYTES]) -> Self {
        Self(format!("{PREFIX}{}", digits(&bytes)))
    }

    /// Returns a token made of 128 bits that the system draws at random, read from its
    /// device of random bytes.
    ///
    /// # Errors
    ///
    /// [`Error::Random`] when the system gives no random bytes.
    pub fn made() -> Result<Self, Error> {
        Ok(Self::spelt(drawn()?))
    }
}

/// Returns `N` bytes that the system draws at random, read from its device of random bytes.
///
/// # Errors
///
/// [`Error::Random`] when the system gives no random bytes.
pub(super) fn drawn<const N: usize>() -> Result<[u8; N], Error> {
    let mut bytes = [0; N];
    File::open(RANDOM)
        .and_then(|mut device| device.read_exact(&mut bytes))
        .map_err(|_| Error::Random)?;
    Ok(bytes)
}

/// Returns `bytes` spelt as lower-case hexadecimal digits, two to a byte.
pub(super) fn digits(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 0x0f])
        .filter_map(|digit| char::from_digit(u32::from(digit), 16))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::Token;

    /// A token is `dev_` and 32 lower-case hexadecimal digits, and nothing else reads as one.
    ///
    /// Scenario: sixteen bytes from 0 to 255 spelt as a token, and a table of texts read as
    /// one: that token; the same in capitals; one digit fewer; one more; a letter that is no
    /// hexadecimal digit; and the digits without `dev_`.
    ///
    /// Expected behavior:
    /// - the bytes are spelt `dev_00112233445566778899aabbccddeeff`;
    /// - that text reads back as the same token;
    /// - none of the other texts reads as a token.
    #[test]
    fn a_token_is_dev_and_32_hexadecimal_digits_and_nothing_else_reads_as_one() {
        let spelt = Token::spelt([
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
            0xee, 0xff,
        ]);
        assert_eq!(spelt.as_str(), "dev_00112233445566778899aabbccddeeff");
        assert_eq!(Token::read(spelt.as_str()), Some(spelt));
        for text in [
            "dev_00112233445566778899AABBCCDDEEFF",
            "dev_00112233445566778899aabbccddeef",
            "dev_00112233445566778899aabbccddeeff0",
            "dev_00112233445566778899aabbccddeefg",
            "00112233445566778899aabbccddeeff",
        ] {
            assert_eq!(Token::read(text), None, "{text}");
        }
    }
}
