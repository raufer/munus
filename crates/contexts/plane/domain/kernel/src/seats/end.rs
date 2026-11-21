// SPDX-License-Identifier: Apache-2.0
//! How a hold ends by an act (§3.3, rule 4; §7): what a holder's `release` and a `revoke` of a
//! hold state.

use crate::shape::ledger::{Id, Name};

/// A `release` of a hold, by its holder (§3.3, rule 4; §7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Release {
    /// The hold it ends.
    pub hold: Id,
}

/// A `revoke` of a hold, by a party with the power, which states its ground (§3.3, rule 4; §7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Revoke {
    /// The hold it ends.
    pub hold: Id,
    /// The ground it states.
    pub ground: Name,
}
