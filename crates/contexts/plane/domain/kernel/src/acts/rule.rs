// SPDX-License-Identifier: Apache-2.0
//! What a `rule` changes (§6.1, §7), one case for each change the kernel takes.

use crate::seats::declare::Declaration;
use crate::shape::ledger::Name;

/// What a `rule` changes; closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rule {
    /// It declares a role (§3.2).
    Role {
        /// The role's declared name.
        name: Name,
        /// What it states of the role.
        declaration: Declaration,
    },
}
