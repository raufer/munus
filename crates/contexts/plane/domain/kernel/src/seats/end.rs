// SPDX-License-Identifier: Apache-2.0
//! How a hold ends (§3.2; §3.3, rule 4): by the clock, its lease's silence or its term run out,
//! or by an act, its holder's `release` or a `revoke`. Which acts end a hold, and what each names,
//! is in `acts`; how the hold reads once it has ended, and what its end records, is here.

use crate::seats::read::{self, Broken};
use crate::shape::ledger::{Id, Name, Time};
use crate::shape::seats::{Breaks, Ended, Ending, Hold, Lapse, Live, Role};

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

/// What has fallen due on a live hold of `role` by `now`: the first of its ends that has come
/// (§5): its lease's silence run out, counted from the latest of its take or renewal and what
/// `broken` holds, its last heartbeat where the role keeps the lease alive by one and its last work,
/// or by the absence of every principal from the seat that
/// holds it; or its term (§3.2). Where both have come, the earlier ends it, and at one instant the
/// lease, as the model orders them. None where neither has. The instant is `read::next`'s.
///
/// # Errors
///
/// A lease broken by presence, which waits on what tells the plane that a seat is attended.
pub fn due(
    role: &Role,
    live: &Live,
    broken: Broken,
    attended: Option<bool>,
    now: Time,
) -> Result<Option<(Time, Lapse)>, &'static str> {
    let lease = match role.lease {
        None => None,
        Some(lease) => match lease.breaks {
            Breaks::Presence if lease.silence.0 > 0 => {
                return Err("a lease broken by presence, with a silence");
            }
            Breaks::Presence => match attended {
                None => return Err("a lease broken by presence"),
                Some(false) => Some(now),
                Some(true) => None,
            },
            Breaks::Work => Some(Time(
                read::silent(role, live, broken)
                    .0
                    .saturating_add(lease.silence.0),
            ))
            .filter(|at| now.0 >= at.0),
        },
    };
    let term = read::ends(role, live).filter(|at| now.0 >= at.0);
    Ok(match (lease, term) {
        (Some(lease), Some(term)) if term < lease => Some((term, Lapse::Term)),
        (Some(lease), Some(_) | None) => Some((lease, Lapse::Lease)),
        (None, Some(term)) => Some((term, Lapse::Term)),
        (None, None) => None,
    })
}

/// Returns a live hold ended at `at`, as `ending` says (§3.3, rule 4).
#[must_use]
pub fn ended(live: &Live, at: Time, ending: Ending) -> Hold {
    let Live {
        id,
        holder,
        region,
        units,
        limit: _,
        generation,
        token: _,
        began: _,
        taken: _,
        renewed: _,
        source: _,
    } = live.clone();
    Hold::Ended(Ended {
        id,
        holder,
        region,
        units,
        generation,
        ended: at,
        ending,
    })
}

/// The word an entry states of how a hold ended (§1.1): `released` by its holder, `lapsed` by
/// its lease, `expired` by its term, `revoked`, and `generation` by a restore.
#[must_use]
pub const fn word(ending: &Ending) -> &'static str {
    match ending {
        Ending::Release => "released",
        Ending::Hand(_) => "handed",
        Ending::Lapse(Lapse::Lease) => "lapsed",
        Ending::Lapse(Lapse::Term) => "expired",
        Ending::Lapse(Lapse::Revoke) => "revoked",
        Ending::Lapse(Lapse::Source) => "source",
        Ending::Lapse(Lapse::Restore) => "generation",
    }
}
