// SPDX-License-Identifier: Apache-2.0
//! The journeys: each a short scenario of an agent fleet's use with its expected outcome, run
//! through a driver, under nothing or under each fault it is written for, and mapped to the
//! invariants it holds. [`JOURNEYS`] lists every journey written.

mod expiry;

use crate::driver::{Answer, Driver, Fault};
use crate::invariant::Invariant;

/// A journey: its name, what it says, the invariants it holds, what it runs under, and its steps.
#[derive(Clone, Copy, Debug)]
pub struct Journey {
    /// Its name, as the scoreboard writes it.
    pub word: &'static str,
    /// What happens in it, and what must come of it.
    pub says: &'static str,
    /// The invariants it holds.
    pub holds: &'static [Invariant],
    /// What it runs under: nothing, and each fault it is written for.
    pub under: &'static [Under],
    /// Its steps, through a fresh driver, under one of [`Journey::under`].
    pub run: fn(&mut dyn Driver, Under) -> Came,
}

/// What a run of a journey is made under.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Under {
    /// No fault.
    Nothing,
    /// One fault, armed where the journey says.
    Fault(Fault),
}

impl Under {
    /// Returns its name, as the scoreboard writes it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Nothing => "nothing",
            Self::Fault(fault) => fault.word(),
        }
    }
}

/// What a run of a journey came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Came {
    /// Every step came as the journey expects: it holds each invariant it is mapped to.
    Held,
    /// A step came otherwise than the journey expects: it breaks each invariant it is mapped to.
    Broke {
        /// The step, in the journey's words.
        step: &'static str,
        /// What came, and what was due.
        what: String,
    },
    /// The driver cannot make a step, or inject the fault: the run says nothing of the
    /// invariants.
    NotBuilt {
        /// The step, in the journey's words.
        step: &'static str,
        /// What the driver cannot do, in its words.
        what: String,
    },
}

/// Every journey written, in the kit's order.
pub const JOURNEYS: &[Journey] = &[expiry::JOURNEY];

/// Returns what a call that must be done gave; else what the run came to at `step`: not built
/// where the driver cannot make it, and broke where the implementation did not do it.
///
/// # Errors
///
/// [`Came::NotBuilt`] or [`Came::Broke`], where the call was not done.
pub fn done<T: core::fmt::Debug>(step: &'static str, answer: Answer<T>) -> Result<T, Came> {
    match answer {
        Answer::Done(value) => Ok(value),
        Answer::NotBuilt(what) => Err(Came::NotBuilt { step, what }),
        other @ (Answer::Refused(_) | Answer::Unsure | Answer::Failed(_)) => Err(Came::Broke {
            step,
            what: format!("{other:?} where it was due to be done"),
        }),
    }
}
