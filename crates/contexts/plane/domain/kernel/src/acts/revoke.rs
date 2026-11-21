// SPDX-License-Identifier: Apache-2.0
//! What a `revoke` ends, by a party with the power, with its ground (§3.3, rule 4; §7, §10): one
//! case for each thing it may end.

use crate::shape::ledger::{Id, Name};

/// What a `revoke` ends, with its ground; closed. A principal and a grant are added by the
/// pieces that decide them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Revoke {
    /// A hold, by its id, which ends at the revoke's entry.
    Hold {
        /// The hold.
        hold: Id,
        /// The ground the revoke states.
        ground: Name,
    },
}
