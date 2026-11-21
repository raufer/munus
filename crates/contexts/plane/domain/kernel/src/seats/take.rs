// SPDX-License-Identifier: Apache-2.0
//! The take of a seat (§3.1, §3.3): who may take it, whether a place is free, and the hold it
//! begins, a registration in its taker's own name or a binding made as a seat; a take of a hold
//! its taker already has renews it, and at an agent's seat one that presents no incarnation
//! starts it again.

use alloc::vec::Vec;

use crate::seats::region::{contains, overlaps};
use crate::shape::ledger::{Bookmark, Generation, Id, Time};
use crate::shape::parties::Principal;
use crate::shape::seats::{Eligible, Ending, Hold, Holder, Live, Region, Role, Seat, Token};

/// A `take` of a seat (§3.1, §7): a registration, where the seat is an agent's and the take is
/// made in its taker's own name; a binding, where it is made as an agent's seat.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Take {
    /// The seat it takes.
    pub seat: Seat,
    /// The incarnation it presents, where it presents one (§3.3).
    pub incarnation: Option<Generation>,
}

/// Whether a principal may take a role's seat (§3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum May {
    /// It may.
    Take,
    /// It may where the seat is offered to it by `assign`.
    IfOffered,
    /// It may not.
    Not,
}

/// Returns whether `principal` may take a seat of `role` (§3.2): any principal, those the role
/// names, or, for an agent's default, its declarer, and a principal it is offered to.
#[must_use]
pub fn may(role: &Role, principal: &Principal) -> May {
    match &role.eligible {
        Eligible::Any => May::Take,
        Eligible::Declarer if role.declarer == *principal => May::Take,
        Eligible::Declarer => May::IfOffered,
        Eligible::Principals(principals) if principals.contains(principal) => May::Take,
        Eligible::Principals(_) => May::Not,
    }
}

/// Returns the units that the live holds of `holders` take.
#[must_use]
pub fn units(holders: &[Hold]) -> u32 {
    holders
        .iter()
        .map(|hold| match hold {
            Hold::Live(live) => live.units,
            Hold::Ended(_) => 0,
        })
        .sum()
}

/// Returns the holds among `holds` that take a place of `role` at `now` (§3.3, rule 2): each
/// live one, and each that lapsed less than the role's `delay` before.
#[must_use]
pub fn occupying<'a>(role: &Role, holds: &'a [Hold], now: Time) -> Vec<&'a Hold> {
    let delay = role.delay.unwrap_or_default();
    holds
        .iter()
        .filter(|hold| match hold {
            Hold::Live(_) => true,
            Hold::Ended(ended) => match ended.ending {
                Ending::Lapse(_) => now.0 < ended.ended.0.saturating_add(delay.0),
                Ending::Release | Ending::Hand(_) => false,
            },
        })
        .collect()
}

/// Returns the most units at any seat of `region` were a take of `more` units to land, over
/// the holds `occupying` the role's places but `skip` (§3.3, rule 2).
#[must_use]
pub fn depth(region: &Region, more: u32, occupying: &[&Hold], skip: Option<&Id>) -> u32 {
    let met: Vec<(&Region, u32)> = occupying
        .iter()
        .filter(|hold| Some(id(hold)) != skip)
        .map(|hold| (covered(hold), units_of(hold)))
        .filter(|(other, _)| overlaps(region, other))
        .collect();
    core::iter::once(region)
        .chain(met.iter().map(|(other, _)| *other))
        .map(|point| {
            met.iter()
                .filter(|(other, _)| contains(other, point))
                .map(|(_, units)| *units)
                .fold(more, u32::saturating_add)
        })
        .max()
        .unwrap_or(more)
}

/// Returns whether a take of `region`, of `more` units, finds a place of `role` free (§3.3,
/// rule 2): the units at its deepest seat stay within the upper end of `places`.
#[must_use]
pub fn free(
    role: &Role,
    region: &Region,
    more: u32,
    occupying: &[&Hold],
    skip: Option<&Id>,
) -> bool {
    role.places
        .upper
        .is_none_or(|upper| depth(region, more, occupying, skip) <= upper)
}

/// Returns the holders of the holds a full take meets, in their order (§3.3, rule 1).
#[must_use]
pub fn met(region: &Region, occupying: &[&Hold], skip: Option<&Id>) -> Vec<Holder> {
    let mut holders: Vec<Holder> = occupying
        .iter()
        .filter(|hold| Some(id(hold)) != skip && overlaps(region, covered(hold)))
        .map(|hold| holder(hold).clone())
        .collect();
    holders.sort();
    holders
}

/// Returns the live hold among `holds` that `holder` already has of `region`, which a take of it
/// renews or starts again (§3.3, rule 1).
#[must_use]
pub fn own<'a>(holds: &'a [Hold], holder: &Holder, region: &Region) -> Option<&'a Live> {
    holds.iter().find_map(|hold| match hold {
        Hold::Live(live) if live.holder == *holder && live.region == *region => Some(live),
        Hold::Live(_) | Hold::Ended(_) => None,
    })
}

/// Returns whether a hold of `role` is of one place when it begins: the upper end of the
/// `places` in force then is 1 (§3.3, rule 3; P1).
#[must_use]
pub const fn one_place(role: &Role) -> bool {
    matches!(role.places.upper, Some(1))
}

/// Returns whether a live hold was of one place when it began, by the upper end of `places` it
/// keeps from then, whatever its role says now (§3.3, rule 3).
#[must_use]
pub const fn began_alone(live: &Live) -> bool {
    matches!(live.limit, Some(1))
}

/// Returns the hold of one unit that a take of `region` begins for `holder`, a registration for
/// a principal and a binding for a seat: its generation is one more than the holds begun at the
/// region (§3.3, rule 3), and its token the space's generation with, for a hold of one place,
/// the revision of the take's entry, `at`.
#[must_use]
pub fn begun(
    id: Id,
    holder: Holder,
    region: impl Into<Region>,
    role: &Role,
    begun_before: u64,
    at: Bookmark,
    now: Time,
) -> Hold {
    Hold::Live(Live {
        id,
        holder,
        region: region.into(),
        units: 1,
        limit: role.places.upper,
        generation: Generation(begun_before.saturating_add(1)),
        token: Token {
            generation: at.generation,
            revision: one_place(role).then_some(at.revision),
        },
        began: now,
        taken: at.revision,
        renewed: now,
        source: None,
    })
}

/// Returns a hold renewed by a take that changes no generation (§3.3, rule 1): its lease's
/// silence starts again at `now`, and nothing else moves.
#[must_use]
pub fn renewed(live: &Live, now: Time) -> Hold {
    moved(live, now, live.generation, live.token)
}

/// Returns a registration started again by its principal's take that presents no incarnation
/// (§3.3): one generation more, and a token fixed by this take's entry, `at`, where it was of one
/// place when it began; its term still counts from its first take.
#[must_use]
pub fn started(live: &Live, at: Bookmark, now: Time) -> Hold {
    let token = Token {
        generation: at.generation,
        revision: live.token.revision.map(|_| at.revision),
    };
    moved(
        live,
        now,
        Generation(live.generation.0.saturating_add(1)),
        token,
    )
}

/// Returns `live` as a take that begins nothing leaves it: renewed at `renewed`, at
/// `generation`, showing `token`, and else as it was.
fn moved(live: &Live, renewed: Time, generation: Generation, token: Token) -> Hold {
    let Live {
        id,
        holder,
        region,
        units,
        limit,
        generation: _,
        token: _,
        began,
        taken,
        renewed: _,
        source,
    } = live.clone();
    Hold::Live(Live {
        id,
        holder,
        region,
        units,
        limit,
        generation,
        token,
        began,
        taken,
        renewed,
        source,
    })
}

/// A hold's id.
const fn id(hold: &Hold) -> &Id {
    match hold {
        Hold::Live(live) => &live.id,
        Hold::Ended(ended) => &ended.id,
    }
}

/// The region a hold covers.
const fn covered(hold: &Hold) -> &Region {
    match hold {
        Hold::Live(live) => &live.region,
        Hold::Ended(ended) => &ended.region,
    }
}

/// The units a hold takes.
const fn units_of(hold: &Hold) -> u32 {
    match hold {
        Hold::Live(live) => live.units,
        Hold::Ended(ended) => ended.units,
    }
}

/// A hold's holder.
const fn holder(hold: &Hold) -> &Holder {
    match hold {
        Hold::Live(live) => &live.holder,
        Hold::Ended(ended) => &ended.holder,
    }
}
