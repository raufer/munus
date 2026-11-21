// SPDX-License-Identifier: Apache-2.0
//! The laws of regions (§3.1), each a plain function over two regions, or a region and a seat,
//! that says what broke. Each states its terms itself: which seats a region holds is read off
//! the text here, over a universe of seats that names every point a case can draw, and never
//! asked of the kernel's functions, which each law takes as an argument so that a wrong one can
//! be shown to break it.

use munus_kernel::shape::ledger::{Name, Space};
use munus_kernel::shape::seats::{Region, Seat};

/// Whether two regions overlap, as a function under a law.
pub type Overlaps = fn(&Region, &Region) -> bool;

/// Whether one region holds every seat of another, as a function under a law.
pub type Contains = fn(&Region, &Region) -> bool;

/// Whether a region covers a seat, as a function under a law.
pub type Covers = fn(&Region, &Seat) -> bool;

/// Returns the space and the role a region is of, read off its fields.
fn home(region: &Region) -> (&Space, &Name) {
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

/// Returns whether `seat` is one of `region`'s, by the text (§3.1): the seat itself; a point
/// that is the prefix or begins with it and a `/`; a point that is the interval's type, a `/`,
/// and a number from its first up to and not including its last, in decimal with no leading
/// zero; any seat of the role.
pub fn holds(region: &Region, seat: &Seat) -> bool {
    if home(region) != (&seat.space, &seat.role) {
        return false;
    }
    let point = seat.point.0.as_str();
    match region {
        Region::Seat(own) => own.point == seat.point,
        Region::Prefix {
            space: _,
            role: _,
            prefix,
        } => point == prefix.0 || point.starts_with(&format!("{}/", prefix.0)),
        Region::Interval {
            space: _,
            role: _,
            within,
            from,
            to,
        } => (*from..*to).any(|at| point == format!("{}/{at}", within.0)),
        Region::All { space: _, role: _ } => true,
    }
}

/// Overlap is the sharing of a seat: two regions overlap exactly where some seat of `universe`
/// is one of each.
pub fn shares(overlaps: Overlaps, a: &Region, b: &Region, universe: &[Seat]) -> Result<(), String> {
    let shared = universe.iter().any(|seat| holds(a, seat) && holds(b, seat));
    if overlaps(a, b) == shared {
        Ok(())
    } else {
        Err(format!(
            "overlap: {a:?} and {b:?} share a seat: {shared}; they are said to overlap: {}",
            !shared
        ))
    }
}

/// One region contains another exactly where the other holds a seat of `universe` and every seat
/// of `universe` it holds is one of the first.
pub fn within(
    contains: Contains,
    outer: &Region,
    inner: &Region,
    universe: &[Seat],
) -> Result<(), String> {
    let mut held = universe.iter().filter(|seat| holds(inner, seat)).peekable();
    let some = held.peek().is_some();
    let every = held.all(|seat| holds(outer, seat));
    if contains(outer, inner) == (some && every) {
        Ok(())
    } else {
        Err(format!(
            "containment: {outer:?} holds every seat of {inner:?}: {}; it is said to contain it: {}",
            some && every,
            !(some && every)
        ))
    }
}

/// Overlap is symmetric.
pub fn symmetric(overlaps: Overlaps, a: &Region, b: &Region) -> Result<(), String> {
    if overlaps(a, b) == overlaps(b, a) {
        Ok(())
    } else {
        Err(format!("symmetry: {a:?} and {b:?} overlap one way only"))
    }
}

/// What a region contains, it overlaps.
pub fn contained(
    overlaps: Overlaps,
    contains: Contains,
    a: &Region,
    b: &Region,
) -> Result<(), String> {
    if !contains(a, b) || overlaps(a, b) {
        Ok(())
    } else {
        Err(format!(
            "containment: {a:?} contains {b:?} and does not overlap it"
        ))
    }
}

/// A region covers a seat exactly where it overlaps the region of that seat alone.
pub fn covered(
    overlaps: Overlaps,
    covers: Covers,
    region: &Region,
    seat: &Seat,
) -> Result<(), String> {
    if covers(region, seat) == overlaps(region, &Region::Seat(seat.clone())) {
        Ok(())
    } else {
        Err(format!(
            "cover: {region:?} covers {seat:?} otherwise than it overlaps it"
        ))
    }
}

/// Nothing overlaps across spaces or roles.
pub fn apart(overlaps: Overlaps, a: &Region, b: &Region) -> Result<(), String> {
    if home(a) == home(b) || !overlaps(a, b) {
        Ok(())
    } else {
        Err(format!(
            "apart: {a:?} and {b:?} are of two spaces or roles and overlap"
        ))
    }
}
