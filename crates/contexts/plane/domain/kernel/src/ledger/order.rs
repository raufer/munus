// SPDX-License-Identifier: Apache-2.0
//! The place each entry takes in the order (§1.1): the next after the head, one after another
//! within a step; a restore's, one generation on and past every revision issued; and a token
//! or a cursor of an earlier generation than the head's, which is refused (§9, clause 4).
//!
//! A bookmark is ordered by the generation first and then the revision, so the pair never
//! decreases (P8). The ledger's time is the time each decider is given: the store's clock, which
//! never runs back (§1.1), stamps it.

use crate::shape::ledger::{Bookmark, Generation, Revision};

/// Returns the place in the order after `at`: the one an entry takes when the answers were read
/// at `at`, or when the entry before it in its step took `at` (§1.1).
#[must_use]
pub const fn next(at: Bookmark) -> Bookmark {
    Bookmark {
        generation: at.generation,
        revision: Revision(at.revision.0.saturating_add(1)),
    }
}

/// Returns the place a restore's own entry takes (§1.1, §9, clause 4): the space's generation
/// one on from that of `head`, the head the space had before the restore, and the revision after
/// every one issued before it, `highest`, which can stand past the head the restore rewinds to.
#[must_use]
pub const fn restored(head: Bookmark, highest: Revision) -> Bookmark {
    let issued = if highest.0 > head.revision.0 {
        highest
    } else {
        head.revision
    };
    Bookmark {
        generation: Generation(head.generation.0.saturating_add(1)),
        revision: Revision(issued.0.saturating_add(1)),
    }
}

/// Returns whether a token or a cursor of the generation `shown` is older than the space's
/// head, and so refused (§9, clause 4).
#[must_use]
pub const fn older(shown: Generation, head: Bookmark) -> bool {
    shown.0 < head.generation.0
}
