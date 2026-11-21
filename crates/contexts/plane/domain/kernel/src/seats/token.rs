// SPDX-License-Identifier: Apache-2.0
//! A token at a resource (§3.3, rule 3): what a resource that keeps the largest token it has seen
//! accepts, outside the ledger. Fencing is exact inside the ledger and approximate outside it.

use crate::shape::ledger::{Generation, Revision};
use crate::shape::seats::Token;

/// What a resource keeps for a region: the largest generation of the space it has seen, and the
/// largest token of one place in that generation (§3.3, rule 3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Seen {
    /// The largest generation seen.
    pub generation: Generation,
    /// The largest token of one place seen in it.
    pub top: Option<Revision>,
}

/// Returns whether a resource that keeps `seen` accepts `shown`, and what it keeps after: it
/// refuses a token of an older generation, of either kind; it refuses a token of one place below
/// the largest it keeps; and it accepts a token that orders nothing within its generation.
#[must_use]
pub fn shown(seen: Seen, shown: Token) -> (bool, Seen) {
    if shown.generation < seen.generation {
        return (false, seen);
    }
    let seen = if shown.generation > seen.generation {
        Seen {
            generation: shown.generation,
            top: None,
        }
    } else {
        seen
    };
    match shown.revision {
        None => (true, seen),
        Some(revision) if seen.top.is_none_or(|top| revision >= top) => (
            true,
            Seen {
                generation: seen.generation,
                top: Some(revision),
            },
        ),
        Some(_) => (false, seen),
    }
}
