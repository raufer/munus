// SPDX-License-Identifier: Apache-2.0
//! A heartbeat (§1.3, §3.2): a signal that names a hold, which breaks its lease's silence where
//! its role keeps the lease alive by one. It changes no fact and takes no revision; the plane keeps
//! its last value, and when the hold it names next falls due with it.

use crate::seats::read::{self, Broken};
use crate::seats::region;
use crate::shape::ledger::{Id, Kept, Signalled, Time};
use crate::shape::parties::{Chain, Credential, Principal};
use crate::shape::seats::{Holder, Live, Role};

/// A heartbeat as its principal sends it: with its credential, naming a hold (§1.3).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Heartbeat {
    /// The credential it is sent with.
    pub credential: Credential,
    /// The hold it names.
    pub hold: Id,
}

/// Returns whether `principal`'s heartbeat breaks the lease of `live`, of `role` (§3.1, §3.2): its
/// role keeps a lease alive by a heartbeat, and the principal is the hold's registrant or, for a
/// binding, attends the seat that holds it, by the registration that `chain`, its chain at that
/// seat, holds.
#[must_use]
pub fn breaks(role: &Role, live: &Live, principal: &Principal, chain: Option<&Chain>) -> bool {
    role.keepalive
        && match &live.holder {
            Holder::Principal(holder) => holder == principal,
            Holder::Seat(seat) => {
                chain.is_some_and(|chain| region::covers(&chain.registration.region, seat))
            }
        }
}

/// Returns what the plane keeps of a heartbeat that breaks the lease of `live` at `now`: when it
/// came, and when the hold next falls due with it (§1.3, §3.2).
#[must_use]
pub fn kept(role: &Role, live: &Live, now: Time) -> Signalled {
    Signalled::Heartbeat {
        hold: live.id.clone(),
        kept: Kept {
            at: now,
            due: read::next(
                role,
                live,
                Broken {
                    beat: Some(now),
                    ..Broken::default()
                },
            ),
        },
    }
}
