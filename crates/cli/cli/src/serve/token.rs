// SPDX-License-Identifier: Apache-2.0
//! The development token: 128 random bits behind `dev_`, which every call
//! but a health check carries, made at the start.
//!
//! A start that keeps what it serves in a directory keeps its token there
//! too, in the file [`FILE`], so that a restart on the same directory gives
//! the same token: the file is made with the mode `0600`, which lets no other
//! user of the machine read it, and only where it is missing, so that two
//! starts on one directory keep one token. A start that keeps nothing makes a
//! token of its own each time.

use std::fmt;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;

use super::Storage;
use crate::Error;

/// The file of the data directory that keeps the token.
pub const FILE: &str = "token";

/// What begins every token: it says that the token is a development credential.
const PREFIX: &str = "dev_";

/// How many random bytes a token carries: 128 bits.
const BYTES: usize = 16;

/// The mode of the token's file: its owner reads and writes it, and no one else.
#[cfg(unix)]
const OWNER_ONLY: u32 = 0o600;

/// The mode of a data directory that a start makes: its owner alone enters it.
#[cfg(unix)]
const OWNER_ONLY_DIRECTORY: u32 = 0o700;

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
        let mut text = PREFIX.to_owned();
        for byte in bytes {
            for digit in [byte >> 4, byte & 0x0f] {
                text.extend(char::from_digit(u32::from(digit), 16));
            }
        }
        Self(text)
    }

    /// Returns a token made of 128 bits that the system draws at random.
    ///
    /// # Errors
    ///
    /// [`Error::Random`] when the system gives no random bytes.
    pub fn made() -> Result<Self, Error> {
        let mut bytes = [0; BYTES];
        getrandom::fill(&mut bytes).map_err(|_| Error::Random)?;
        Ok(Self::spelt(bytes))
    }

    /// Returns the token for a start that keeps what it serves in `storage`: one made for
    /// it in memory, the one kept in a directory.
    ///
    /// # Errors
    ///
    /// What [`Token::made`] and [`Token::kept`] give.
    pub fn stored(storage: &Storage) -> Result<Self, Error> {
        match storage {
            Storage::Memory => Self::made(),
            Storage::Directory(directory) => Self::kept(directory),
        }
    }

    /// Returns the token kept in `directory`, making the directory and the token, and keeping
    /// it with the mode `0600`, where either is missing.
    ///
    /// # Errors
    ///
    /// [`Error::Kept`] when the directory cannot be made or read, the token's file cannot be
    /// read or written, or it holds no token; [`Error::Random`] when a token cannot be made.
    pub fn kept(directory: &Path) -> Result<Self, Error> {
        made_directory(directory).map_err(|_| Error::Kept)?;
        let file = directory.join(FILE);
        if let Some(kept) = read_file(&file)? {
            return Ok(kept);
        }
        let token = Self::made()?;
        match keep(&file, &token) {
            Ok(()) => Ok(token),
            // Another start on the same directory kept its token first: it is the one.
            Err(failed) if failed.kind() == io::ErrorKind::AlreadyExists => {
                read_file(&file)?.ok_or(Error::Kept)
            }
            Err(_) => Err(Error::Kept),
        }
    }
}

/// Returns the token kept in `file`, none when there is no file, or [`Error::Kept`] when it
/// cannot be read or holds no token.
fn read_file(file: &Path) -> Result<Option<Token>, Error> {
    match fs::read_to_string(file) {
        Ok(text) => Token::read(text.trim_end_matches('\n'))
            .map(Some)
            .ok_or(Error::Kept),
        Err(failed) if failed.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(Error::Kept),
    }
}

/// Makes `directory` and the directories above it where they are missing, with the mode `0700`.
fn made_directory(directory: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, OWNER_ONLY_DIRECTORY);
    builder.create(directory)
}

/// Writes `token` to `file`, which must not exist, with the mode `0600`, and flushes it to the drive.
fn keep(file: &Path, token: &Token) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, OWNER_ONLY);
    let mut kept: File = options.open(file)?;
    writeln!(kept, "{}", token.as_str())?;
    kept.sync_all()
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
