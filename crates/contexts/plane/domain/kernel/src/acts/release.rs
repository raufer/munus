// SPDX-License-Identifier: Apache-2.0
//! What a `release` ends, by its holder (§3.3, rule 4; §7): one case for each thing it may end.

use crate::shape::ledger::Id;

/// What a `release` ends; closed. A task is added by the section on saying, which ends one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Release {
    /// A hold its author holds, by its id (§3.3, rule 4).
    Hold(Id),
}
