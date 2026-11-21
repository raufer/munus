// SPDX-License-Identifier: Apache-2.0
//! Work under a hold (§3.2): an admitted act that names a hold as its capacity or its custody.
//! It breaks the silence of a lease that presence does not break, as a heartbeat does where the
//! role keeps the lease alive by one, and it changes no fact: the plane keeps when it came, and
//! when the hold next falls due with it.

use crate::seats::read::{self, Broken};
use crate::shape::ledger::Time;
use crate::shape::seats::{Live, Role, Worked};

/// Returns what the plane keeps of work under `live`, of `role`, at `now`: when it came, and when
/// the hold next falls due with it, its lease's silence counted from `now`, the latest of its
/// times, or its term where that comes first (§3.2, §5).
#[must_use]
pub fn kept(role: &Role, live: &Live, now: Time) -> Worked {
    Worked {
        hold: live.id.clone(),
        at: now,
        due: read::next(
            role,
            live,
            Broken {
                work: Some(now),
                ..Broken::default()
            },
        ),
    }
}
