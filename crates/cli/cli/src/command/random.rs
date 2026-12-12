// SPDX-License-Identifier: Apache-2.0
//! The one source of random bytes the program draws from: a server's token and its drafts' names,
//! a session's turn nonce, and an act's id. It is the system's device of random bytes, which Linux
//! and macOS draw from the generator their kernels seed; on a system with no such device a draw
//! fails, as [`Error::Random`], a fault of the program, and nothing falls back to a weaker source.

use std::fs::File;
use std::io::Read as _;

use wire::Text;

use crate::Error;

/// The system's device of random bytes.
const DEVICE: &str = "/dev/urandom";

/// How many random bytes an act's id carries: 128 bits.
const ID_BYTES: usize = 16;

/// How many random bytes a session's turn nonce carries: 64 bits.
const NONCE_BYTES: usize = 8;

/// A source of random bytes: the system's in the program, and a test's own where it answers
/// otherwise.
pub trait Random: Send + Sync {
    /// Fills `bytes` with bytes drawn at random.
    ///
    /// # Errors
    ///
    /// [`Error::Random`] when the source gives none.
    fn fill(&self, bytes: &mut [u8]) -> Result<(), Error>;
}

/// The system's device of random bytes, `/dev/urandom`.
///
/// # Examples
///
/// ```
/// use munus_cli::{Random, SystemRandom};
///
/// let mut bytes = [0; 16];
/// SystemRandom.fill(&mut bytes)?;
/// # Ok::<(), munus_cli::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemRandom;

impl Random for SystemRandom {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), Error> {
        File::open(DEVICE)
            .and_then(|mut device| device.read_exact(bytes))
            .map_err(|_| Error::Random)
    }
}

/// Returns `N` bytes drawn from `random`.
///
/// # Errors
///
/// [`Error::Random`] when the source gives none.
pub(crate) fn drawn<const N: usize>(random: &dyn Random) -> Result<[u8; N], Error> {
    let mut bytes = [0; N];
    random.fill(&mut bytes)?;
    Ok(bytes)
}

/// Returns `bytes` spelt as lower-case hexadecimal digits, two to a byte.
pub(crate) fn digits(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 0x0f])
        .filter_map(|digit| char::from_digit(u32::from(digit), 16))
        .collect()
}

/// Returns a new act's id: 128 bits drawn from `random`, as 32 lower-case hexadecimal digits (§9,
/// clause 3).
///
/// # Errors
///
/// [`Error::Random`] when the source gives none.
///
/// # Examples
///
/// ```
/// let id = munus_cli::act_id(&munus_cli::SystemRandom)?;
/// assert_eq!(id.as_str().len(), 32);
/// # Ok::<(), munus_cli::Error>(())
/// ```
pub fn act_id(random: &dyn Random) -> Result<Text, Error> {
    Ok(Text::new(&digits(&drawn::<ID_BYTES>(random)?))?)
}

/// Returns a session's turn nonce: 64 bits drawn from `random`, as 16 lower-case hexadecimal digits.
///
/// # Errors
///
/// [`Error::Random`] when the source gives none.
pub(crate) fn nonce(random: &dyn Random) -> Result<String, Error> {
    Ok(digits(&drawn::<NONCE_BYTES>(random)?))
}
