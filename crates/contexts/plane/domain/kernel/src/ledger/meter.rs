// SPDX-License-Identifier: Apache-2.0
//! Meters (§1.5): the two built in, a meter the space declares with the parties that may record
//! usage against it, and who records a cost and of what amount.
//!
//! Nothing converts one meter into another unless the owner declares a rate, which this version
//! does not take: so an amount moves only what is kept on its own meter. A meter's declaration
//! is a `rule` (§6.6), and a cost is a `witness` that the admission of a cost decides; both call
//! the checks here.

use crate::shape::ledger::{Amount, Meter};
use crate::shape::parties::Party;

/// The meters built into the grammar, which need no declaration (§1.5).
pub const BUILT_IN: [&str; 2] = ["money", "tokens"];

/// Why a meter or a cost is refused, by the code of §8.1's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Refused {
    /// `undeclared_meter`: a meter neither built in nor declared.
    UndeclaredMeter,
    /// `built_in`: a declaration of a meter that is built in.
    BuiltIn,
    /// `no_power`: a cost by a party that neither held custody of the task nor is named by the
    /// meter.
    NoPower,
    /// `negative_cost`: a cost below 0.
    NegativeCost,
}

impl Refused {
    /// Returns the code a refusal carries (§8.1).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::UndeclaredMeter => "undeclared_meter",
            Self::BuiltIn => "built_in",
            Self::NoPower => "no_power",
            Self::NegativeCost => "negative_cost",
        }
    }
}

/// Which of the two a cost's record was made by, which the record says, so that a line may read
/// only the costs a witness recorded (§1.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum By {
    /// A party that held custody of the task.
    Custodian,
    /// A party the meter names, with the power to witness cost on it.
    Witness,
}

/// Returns whether `meter` is one of the two built into the grammar.
#[must_use]
pub fn built_in(meter: &Meter) -> bool {
    BUILT_IN.contains(&meter.0.0.as_str())
}

/// Holds that `meter` may be named: it is built in, or the space declares it, as `declared`
/// says (§1.5, §6.6).
///
/// # Errors
///
/// [`Refused::UndeclaredMeter`] for a meter neither built in nor declared.
pub fn named(meter: &Meter, declared: Option<&[Party]>) -> Result<(), Refused> {
    if built_in(meter) || declared.is_some() {
        Ok(())
    } else {
        Err(Refused::UndeclaredMeter)
    }
}

/// Holds that `meter` may be declared: it is not built in (§1.5).
///
/// # Errors
///
/// [`Refused::BuiltIn`] for `money` or `tokens`.
pub fn declarable(meter: &Meter) -> Result<(), Refused> {
    if built_in(meter) {
        Err(Refused::BuiltIn)
    } else {
        Ok(())
    }
}

/// Returns who records a cost made as `author` (§1.5): a party that held custody of the task,
/// as one of the seats it held it as, `held`, even after that custody ended; or else a party
/// the meter names among those that may record usage against it, `recorders`.
///
/// # Errors
///
/// [`Refused::NoPower`] for a party that is neither.
pub fn recorder(author: &Party, held: &[Party], recorders: &[Party]) -> Result<By, Refused> {
    if held.contains(author) {
        Ok(By::Custodian)
    } else if recorders.contains(author) {
        Ok(By::Witness)
    } else {
        Err(Refused::NoPower)
    }
}

/// Holds that a cost's amount may be recorded: at least 0, and never refused for its size,
/// because it has been spent (§1.5).
///
/// # Errors
///
/// [`Refused::NegativeCost`] for an amount below 0.
pub const fn spent(amount: Amount) -> Result<(), Refused> {
    if amount.0 < 0 {
        Err(Refused::NegativeCost)
    } else {
        Ok(())
    }
}
