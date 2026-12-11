// SPDX-License-Identifier: Apache-2.0
//! A held clock, as a client moves it in development: the time it is moved to, and the time it
//! holds after.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Natural, expect};

/// A move of a server's held clock, in development: the time, in the store's seconds, that it is
/// moved to (§1.1).
///
/// A held clock moves forward alone: a time that is not after the one it holds moves nothing, so
/// that a move sent again is answered as the first was. The time travels as a [`Natural`], a
/// string.
///
/// # Examples
///
/// ```
/// use munus_wire::{Advance, Natural};
///
/// let advance = Advance::new(Natural::from(120));
/// let line = serde_json::to_string(&advance)?;
/// assert_eq!(line, r#"{"to":"120"}"#);
/// assert_eq!(serde_json::from_str::<Advance>(&line)?, advance);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Advance {
    /// The time the clock is moved to, in the store's seconds.
    pub to: Natural,
}

/// How a move's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Advance")]
struct AdvanceFields {
    /// The time the clock is moved to.
    to: Natural,
}

expect::own_object!(Advance, fields AdvanceFields, "a move of the clock, which is a JSON object");

impl Advance {
    /// Returns the move of the clock to `to`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Advance, Natural};
    ///
    /// assert_eq!(Advance::new(Natural::from(60)).to.get(), 60);
    /// ```
    #[must_use]
    pub const fn new(to: Natural) -> Self {
        Self { to }
    }
}

/// What a server's held clock answers a move, once the courier's loop has passed at the time it
/// holds: that time, in the store's seconds (§1.1, §8.2).
///
/// It is the time moved to, or the time the clock held already where the move named none after
/// it. It travels as a [`Natural`], a string.
///
/// # Examples
///
/// ```
/// use munus_wire::{Advanced, Natural};
///
/// let advanced = Advanced::new(Natural::from(120));
/// let line = serde_json::to_string(&advanced)?;
/// assert_eq!(line, r#"{"now":"120"}"#);
/// assert_eq!(serde_json::from_str::<Advanced>(&line)?, advanced);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Advanced {
    /// The time the clock holds, in the store's seconds.
    pub now: Natural,
}

/// How a moved clock's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Advanced")]
struct AdvancedFields {
    /// The time the clock holds.
    now: Natural,
}

expect::own_object!(Advanced, fields AdvancedFields, "what a held clock answers, which is a JSON object");

impl Advanced {
    /// Returns the answer of a held clock that holds `now`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Advanced, Natural};
    ///
    /// assert_eq!(Advanced::new(Natural::from(60)).now.get(), 60);
    /// ```
    #[must_use]
    pub const fn new(now: Natural) -> Self {
        Self { now }
    }
}
