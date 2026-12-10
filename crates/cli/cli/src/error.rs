// SPDX-License-Identifier: Apache-2.0
//! The crate's one error: a fault of the program itself, never a refusal.
//!
//! A refusal is data: an [`Output`](wire::Output) that carries it is printed
//! like any other. A fault means the program could not make an output at all,
//! and no reason of the registry names that, so it is noted on standard error
//! and the program exits with the class `1`.

use std::fmt;

/// What stopped the program before it had an output to print.
///
/// Each member is a condition, and its message names no value.
///
/// # Examples
///
/// ```
/// assert_eq!(
///     munus_cli::Error::Ended.to_string(),
///     "a leaf's thread ended without giving what it ran to",
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// A text or a line that the program made is one that the wire refuses.
    Wire(wire::Error),
    /// A value did not become JSON, or the JSON did not become a value.
    Json,
    /// No thread could be started to run a leaf.
    Thread,
    /// A leaf's thread ended without giving what it ran to.
    Ended,
    /// A stream could not be written.
    Write,
    /// The system gave no random bytes for a development token.
    Random,
    /// A development token could not be kept in its directory, or read from it.
    Kept,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wire(error) => write!(
                formatter,
                "a text or a line that the program made is one that the wire refuses: {error}"
            ),
            Self::Json => formatter
                .write_str("a value did not become JSON, or the JSON did not become a value"),
            Self::Thread => formatter.write_str("no thread could be started to run a leaf"),
            Self::Ended => {
                formatter.write_str("a leaf's thread ended without giving what it ran to")
            }
            Self::Write => formatter.write_str("a stream could not be written"),
            Self::Random => {
                formatter.write_str("the system gave no random bytes for a development token")
            }
            Self::Kept => formatter.write_str(
                "a development token could not be kept in its directory, or read from it",
            ),
        }
    }
}

impl std::error::Error for Error {}

impl From<wire::Error> for Error {
    fn from(error: wire::Error) -> Self {
        Self::Wire(error)
    }
}

impl From<serde_json::Error> for Error {
    fn from(_: serde_json::Error) -> Self {
        Self::Json
    }
}

impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        Self::Write
    }
}
