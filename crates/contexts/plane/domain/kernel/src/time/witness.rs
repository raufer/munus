// SPDX-License-Identifier: Apache-2.0
//! Who may let a gated act pass by an approval (§5, §6.1, §6.3): for a rule's gate, any one of the
//! parties the rule names as its witnesses, or the scope's owner where it names none, and never the
//! act's author's principal; one such record lets it pass. An act that waits on a judged clause, a
//! set or its author's `apply` passes by none.

use crate::shape::act::Waits;
use crate::shape::parties::{Author, Principal};

/// Why an approval of an act that still waits is refused, by the code of §8.1's table, in its
/// order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Refused {
    /// `not_distinct`: its witness is the act's author's principal (§6.3).
    NotDistinct,
    /// `no_power`: its witness is none whose record would let the act pass (§5).
    NoPower,
}

impl Refused {
    /// Returns the code a refusal carries (§8.1).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NotDistinct => "not_distinct",
            Self::NoPower => "no_power",
        }
    }
}

/// Returns whether `witness` may approve a gated act by `by` that waits on `waits`, where `owner`
/// is the scope's owner (§5): refused `not_distinct` where it is the act's author's principal, and
/// then `no_power` where it is none of the witnesses the act's gate names, or, where the gate names
/// none, not the owner, and for an act that waits on anything but an approval. It reads no state
/// of the act, so that whose comes before what state (§8.1): only the act's author and its
/// witnesses may see a gated act (§5).
///
/// # Errors
///
/// The [`Refused`] that comes first in §8.1's order for an approval.
pub fn may(
    by: &Author,
    waits: &Waits,
    witness: &Principal,
    owner: Option<&Principal>,
) -> Result<(), Refused> {
    if author(by) == Some(witness) {
        return Err(Refused::NotDistinct);
    }
    let named = match waits {
        Waits::Approval(witnesses) if witnesses.is_empty() => owner == Some(witness),
        Waits::Approval(witnesses) => witnesses.contains(witness),
        Waits::Judged(_) | Waits::Set(_) | Waits::Apply => false,
    };
    if named { Ok(()) } else { Err(Refused::NoPower) }
}

/// Returns the principal of an act's author: none for the plane.
const fn author(author: &Author) -> Option<&Principal> {
    match author {
        Author::Principal {
            principal,
            seat: _,
            capacity: _,
            chain: _,
        }
        | Author::Owner(principal) => Some(principal),
        Author::Plane(_) => None,
    }
}
