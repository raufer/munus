// SPDX-License-Identifier: Apache-2.0
//! Regions (§3.1): the seats a registration or a binding covers, of one role, and the one
//! function that says whether two regions overlap.
//!
//! A region is one seat, the seats under a prefix by whole segments of a path, an interval of
//! numbered points within an exact type, or every seat of its role. Regions of two spaces or of
//! two roles never meet. An interval runs from its first point up to and not including its last,
//! as the model's does, and holds no seat where the two are equal; a seat lies in it where its
//! point is the interval's type, a `/`, and a number in decimal with no leading zero, which is the
//! form this kernel reads where the specification and the kit say none. [`overlaps`] is what the
//! store's index by overlap of regions answers by, in every adapter (§3.3, rule 2).

use crate::shape::ledger::{Name, Space};
use crate::shape::seats::{Match, Region, Role, Seat};

/// What a region covers within its space and role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part<'a> {
    /// One point.
    Point(&'a Name),
    /// A point and every point under it by whole segments.
    Under(&'a Name),
    /// The numbered points of one type, from the first up to and not including the last.
    Range(&'a Name, u64, u64),
    /// Every point.
    Every,
}

/// Returns the region a take of `seat` covers under its role's `match` (§3.1): the seat itself
/// where regions are exact, and the seat with every seat under its point where they match by
/// prefix. A take of an interval names its interval, which no take of a seat is.
#[must_use]
pub fn taken(role: &Role, seat: &Seat) -> Region {
    match role.matching {
        Match::Exact | Match::Interval => Region::Seat(seat.clone()),
        Match::Prefix => Region::Prefix {
            space: seat.space.clone(),
            role: seat.role.clone(),
            prefix: seat.point.clone(),
        },
    }
}

/// Returns whether `region` is that of exactly `seat`: the region a take of `seat` covers, the
/// seat itself where regions are exact and the seat with every seat under its point where they
/// match by prefix ([`taken`]). Of the holds that cover a seat, an act is made under the one of
/// exactly that seat first, whatever its role's `match` (§2; §3.1).
#[must_use]
pub fn exactly(region: &Region, seat: &Seat) -> bool {
    match region {
        Region::Seat(own) => own == seat,
        Region::Prefix {
            space,
            role,
            prefix,
        } => *space == seat.space && *role == seat.role && *prefix == seat.point,
        Region::Interval {
            space: _,
            role: _,
            within: _,
            from: _,
            to: _,
        }
        | Region::All { space: _, role: _ } => false,
    }
}

/// Returns the space and the role a region is of.
#[must_use]
pub const fn of(region: &Region) -> (&Space, &Name) {
    match region {
        Region::Seat(seat) => (&seat.space, &seat.role),
        Region::Prefix {
            space,
            role,
            prefix: _,
        }
        | Region::Interval {
            space,
            role,
            within: _,
            from: _,
            to: _,
        }
        | Region::All { space, role } => (space, role),
    }
}

/// Returns what a region covers within its space and role.
const fn part(region: &Region) -> Part<'_> {
    match region {
        Region::Seat(seat) => Part::Point(&seat.point),
        Region::Prefix {
            space: _,
            role: _,
            prefix,
        } => Part::Under(prefix),
        Region::Interval {
            space: _,
            role: _,
            within,
            from,
            to,
        } => Part::Range(within, *from, *to),
        Region::All { space: _, role: _ } => Part::Every,
    }
}

/// Returns whether `region` covers `seat` (§3.1): it is that seat; the seat's point is the prefix
/// or lies under it by whole segments; the point is a number of the interval's type in its range;
/// or the region is every seat of the seat's role.
#[must_use]
pub fn covers(region: &Region, seat: &Seat) -> bool {
    contains(region, &Region::Seat(seat.clone()))
}

/// Returns whether every seat of `inner` is a seat of `outer`, where `inner` holds a seat at all.
#[must_use]
pub fn contains(outer: &Region, inner: &Region) -> bool {
    if of(outer) != of(inner) || empty(part(inner)) {
        return false;
    }
    match (part(outer), part(inner)) {
        (Part::Every, Part::Point(_) | Part::Under(_) | Part::Range(..) | Part::Every) => true,
        (Part::Point(outer), Part::Point(inner)) => outer == inner,
        (Part::Point(point), Part::Range(within, from, to)) => {
            to == from.saturating_add(1) && numbered(point, within) == Some(from)
        }
        (Part::Under(prefix), Part::Point(point) | Part::Under(point)) => {
            under(&point.0, &prefix.0)
        }
        (Part::Under(prefix), Part::Range(within, from, to)) => {
            under(&within.0, &prefix.0)
                || (to == from.saturating_add(1) && numbered(prefix, within) == Some(from))
        }
        (Part::Range(within, from, to), Part::Point(point)) => in_range(point, within, from, to),
        (Part::Range(within, from, to), Part::Range(inner, inner_from, inner_to)) => {
            within == inner && from <= inner_from && inner_to <= to
        }
        (Part::Point(_) | Part::Under(_) | Part::Range(..), Part::Every)
        | (Part::Point(_) | Part::Range(..), Part::Under(_)) => false,
    }
}

/// Returns whether two regions share a seat (§3.1; §3.3, rules 2 and 3): of one space and one
/// role, every seat of it; one seat in the other; a prefix under the other; an interval whose
/// type lies under a prefix, or one of whose points is the prefix; or two intervals of one type
/// whose ranges meet.
#[must_use]
pub fn overlaps(a: &Region, b: &Region) -> bool {
    if of(a) != of(b) || empty(part(a)) || empty(part(b)) {
        return false;
    }
    match (part(a), part(b)) {
        (Part::Every, _) | (_, Part::Every) => true,
        (Part::Point(_), _) => contains(b, a),
        (_, Part::Point(_)) => contains(a, b),
        (Part::Under(one), Part::Under(other)) => {
            under(&one.0, &other.0) || under(&other.0, &one.0)
        }
        (Part::Under(prefix), Part::Range(within, from, to))
        | (Part::Range(within, from, to), Part::Under(prefix)) => {
            under(&within.0, &prefix.0) || in_range(prefix, within, from, to)
        }
        (Part::Range(within, from, to), Part::Range(other, other_from, other_to)) => {
            within == other && from < other_to && other_from < to
        }
    }
}

/// Returns whether `point` names a number of the type `within` from `from` up to and not
/// including `to`.
fn in_range(point: &Name, within: &Name, from: u64, to: u64) -> bool {
    numbered(point, within).is_some_and(|at| from <= at && at < to)
}

/// Returns whether a region holds no seat: an interval that runs up to its own first point.
const fn empty(part: Part<'_>) -> bool {
    match part {
        Part::Range(_, from, to) => from >= to,
        Part::Point(_) | Part::Under(_) | Part::Every => false,
    }
}

/// Returns whether `point` is `prefix`, or lies under it by whole segments of a path.
fn under(point: &str, prefix: &str) -> bool {
    point
        .strip_prefix(prefix)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Returns the number a seat's point names within the type `within`: the type, a `/`, and the
/// number in decimal with no leading zero; none for a point of any other form, and none for a
/// number past the largest a `u64` holds. It is the one reading of a numbered point, which a
/// store's index takes too.
///
/// # Examples
///
/// ```
/// use munus_kernel::seats::region::numbered;
/// use munus_kernel::shape::ledger::Name;
///
/// let slot = Name("slot".to_owned());
/// assert_eq!(numbered(&Name("slot/12".to_owned()), &slot), Some(12));
/// assert_eq!(numbered(&Name("slot/012".to_owned()), &slot), None);
/// assert_eq!(numbered(&Name("slot/+12".to_owned()), &slot), None);
/// assert_eq!(numbered(&Name("slot/".to_owned()), &slot), None);
/// ```
#[must_use]
pub fn numbered(point: &Name, within: &Name) -> Option<u64> {
    let digits = point.0.strip_prefix(within.0.as_str())?.strip_prefix('/')?;
    let canonical = !digits.is_empty()
        && digits.bytes().all(|byte| byte.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'));
    if canonical { digits.parse().ok() } else { None }
}
