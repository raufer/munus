// SPDX-License-Identifier: Apache-2.0
//! Regions (§3.1): the one function that says whether two regions overlap, held to a table of
//! known answers and to the laws of `laws` over every pair of a set of regions; and each law
//! shown to catch a function that breaks it.

use munus_kernel::seats::region::{contains, covers, overlaps};
use munus_kernel::shape::ledger::{Name, Space};
use munus_kernel::shape::seats::{Region, Seat};

use crate::seats::laws;

/// A seat of `role` at `point` in the space `space`.
fn seat(space: &str, role: &str, point: &str) -> Seat {
    Seat {
        space: Space(Name(space.to_owned())),
        role: Name(role.to_owned()),
        point: Name(point.to_owned()),
    }
}

/// The region of one seat.
fn one(space: &str, role: &str, point: &str) -> Region {
    Region::Seat(seat(space, role, point))
}

/// The seats under `prefix`.
fn under(space: &str, role: &str, prefix: &str) -> Region {
    Region::Prefix {
        space: Space(Name(space.to_owned())),
        role: Name(role.to_owned()),
        prefix: Name(prefix.to_owned()),
    }
}

/// The points of `within` from `from` up to and not including `to`.
fn range(space: &str, role: &str, within: &str, from: u64, to: u64) -> Region {
    Region::Interval {
        space: Space(Name(space.to_owned())),
        role: Name(role.to_owned()),
        within: Name(within.to_owned()),
        from,
        to,
    }
}

/// Every seat of `role`.
fn every(space: &str, role: &str) -> Region {
    Region::All {
        space: Space(Name(space.to_owned())),
        role: Name(role.to_owned()),
    }
}

/// The points of paths a region or a seat names in the laws.
const POINTS: [&str; 8] = ["x", "x/y", "x/y/z", "xy", "x/z", "r1", "r1/03", "r2/9/a"];

/// The spaces the universe holds.
const SPACES: [&str; 2] = ["a", "b"];
/// The roles the universe holds.
const ROLES: [&str; 2] = ["lock", "room"];
/// The interval types the laws name.
const TYPES: [&str; 2] = ["r1", "r2"];

/// Every seat a region of the laws can share or hold: each space, role and point, the numbered points
/// of each type from 0 to 7, one written with a leading zero, and a point under each of them.
fn universe() -> Vec<Seat> {
    let mut points: Vec<String> = POINTS.iter().map(|point| (*point).to_owned()).collect();
    for within in TYPES {
        points.extend((0..8).map(|at| format!("{within}/{at}")));
    }
    let deeper: Vec<String> = points.iter().map(|point| format!("{point}/w")).collect();
    points.extend(deeper);
    SPACES
        .iter()
        .flat_map(|space| {
            let points = &points;
            ROLES
                .iter()
                .flat_map(move |role| points.iter().map(move |point| seat(space, role, point)))
        })
        .collect()
}

/// The ranges of an interval the laws are held over: empty, of one point, of two that meet or
/// touch, and the whole of the numbered points.
const RANGES: [(u64, u64); 8] = [
    (0, 0),
    (0, 1),
    (1, 2),
    (1, 3),
    (2, 4),
    (3, 4),
    (0, 8),
    (6, 8),
];

/// Every region the laws are held over: in the space `a` and the role `room`, each seat and each
/// prefix of a point of `POINTS` or a numbered point, each interval of `RANGES` of each type, and
/// every seat; and beside them a region of each kind in another space or role.
fn regions() -> Vec<Region> {
    let mut points: Vec<String> = POINTS.iter().map(|point| (*point).to_owned()).collect();
    for within in TYPES {
        points.extend((0..8).map(|at| format!("{within}/{at}")));
    }
    let mut regions: Vec<Region> = points.iter().map(|point| one("a", "room", point)).collect();
    regions.extend(points.iter().map(|point| under("a", "room", point)));
    for within in TYPES {
        regions.extend(
            RANGES
                .iter()
                .map(|(from, to)| range("a", "room", within, *from, *to)),
        );
    }
    regions.extend([
        every("a", "room"),
        one("b", "room", "x"),
        one("a", "lock", "x"),
        under("a", "lock", "x"),
        range("b", "room", "r1", 0, 8),
        every("b", "room"),
        every("a", "lock"),
    ]);
    regions
}

/// Two regions overlap as the table of known answers says, both ways.
///
/// Scenario: a table of pairs of regions with whether they share a seat, read off §3.1 by hand
/// and run in the reference model where it runs them: a seat with itself and another; a seat
/// under a prefix and beside it by characters only; nested and sibling prefixes; intervals that
/// meet, that touch at an end, that are empty, and of two types; a seat numbered with a leading
/// zero; an interval under a prefix and one of whose points is a prefix; every seat of a role;
/// and each kind across two spaces and two roles. What varies is the pair.
///
/// Expected behavior:
/// - `overlaps` gives each pair the table's answer, in either order.
#[test]
fn two_regions_overlap_as_the_table_of_known_answers_says() {
    let cases = [
        (one("a", "lock", "x"), one("a", "lock", "x"), true),
        (one("a", "lock", "x"), one("a", "lock", "y"), false),
        (one("a", "lock", "x/y"), under("a", "lock", "x"), true),
        (one("a", "lock", "xy"), under("a", "lock", "x"), false),
        (one("a", "lock", "x"), under("a", "lock", "x"), true),
        (under("a", "lock", "x"), under("a", "lock", "x/y/z"), true),
        (under("a", "lock", "x/y"), under("a", "lock", "x/z"), false),
        (
            range("a", "room", "r1", 10, 12),
            range("a", "room", "r1", 11, 13),
            true,
        ),
        (
            range("a", "room", "r1", 10, 12),
            range("a", "room", "r1", 12, 13),
            false,
        ),
        (
            range("a", "room", "r1", 10, 12),
            range("a", "room", "r2", 10, 12),
            false,
        ),
        (
            range("a", "room", "r1", 5, 5),
            range("a", "room", "r1", 0, 9),
            false,
        ),
        (
            one("a", "room", "r1/11"),
            range("a", "room", "r1", 10, 12),
            true,
        ),
        (
            one("a", "room", "r1/12"),
            range("a", "room", "r1", 10, 12),
            false,
        ),
        (
            one("a", "room", "r1/011"),
            range("a", "room", "r1", 10, 12),
            false,
        ),
        (
            one("a", "room", "r1/9"),
            range("a", "room", "r1", 10, 12),
            false,
        ),
        (
            under("a", "room", "r1"),
            range("a", "room", "r1", 10, 12),
            true,
        ),
        (
            under("a", "room", "r1/11"),
            range("a", "room", "r1", 10, 12),
            true,
        ),
        (
            under("a", "room", "r1/13"),
            range("a", "room", "r1", 10, 12),
            false,
        ),
        (every("a", "lock"), one("a", "lock", "x"), true),
        (every("a", "lock"), range("a", "lock", "r1", 3, 3), false),
        (every("a", "lock"), one("a", "other", "x"), false),
        (one("a", "lock", "x"), one("b", "lock", "x"), false),
        (under("a", "lock", "x"), under("a", "room", "x"), false),
        (every("a", "lock"), every("b", "lock"), false),
    ];
    for (a, b, expected) in cases {
        assert_eq!(overlaps(&a, &b), expected, "{a:?} and {b:?}");
        assert_eq!(overlaps(&b, &a), expected, "{b:?} and {a:?}");
    }
}

/// The laws of overlap hold on every pair of regions.
///
/// Scenario: every pair of 71 regions: seats, prefixes of paths and of numbered points,
/// intervals of the types `r1` and `r2` (empty, of one point, meeting, touching, whole) and every
/// seat, in the space `a` and the role `room`, with one of each kind in another space or role;
/// against a universe that holds every seat they can share or hold, and with each of its seats
/// (§3.1).
///
/// Expected behavior:
/// - two regions overlap exactly where a seat of the universe is one of each, and one contains
///   the other exactly where every seat of the other is one of its own, by the text's reading
///   of which seats a region holds;
/// - overlap is symmetric, what one region contains it overlaps, and nothing overlaps across
///   spaces or roles;
/// - a region covers a seat exactly where it overlaps that seat's region.
#[test]
fn the_laws_of_overlap_hold_on_every_pair_of_regions() {
    let (universe, regions) = (universe(), regions());
    for a in &regions {
        for b in &regions {
            let held = [
                laws::shares(overlaps, a, b, &universe),
                laws::within(contains, a, b, &universe),
                laws::symmetric(overlaps, a, b),
                laws::contained(overlaps, contains, a, b),
                laws::apart(overlaps, a, b),
            ];
            for law in held {
                assert_eq!(law, Ok(()));
            }
        }
        for at in &universe {
            assert_eq!(laws::covered(overlaps, covers, a, at), Ok(()));
        }
    }
}

/// An overlap that counts an interval's last point is broken by the law of sharing, and one
/// that ignores the role by the law of regions apart.
///
/// Scenario: two wrong functions under the laws: one that reads an interval as including its
/// last point, given intervals that touch at an end; one that compares points alone, given the
/// same seat of two roles (§3.1).
///
/// Expected behavior:
/// - the law of sharing finds the first;
/// - the law of regions apart finds the second.
#[test]
fn a_wrong_overlap_is_found_by_the_law_it_breaks() {
    fn inclusive(a: &Region, b: &Region) -> bool {
        match (a, b) {
            (
                Region::Interval {
                    within, from, to, ..
                },
                Region::Interval {
                    within: other,
                    from: other_from,
                    to: other_to,
                    ..
                },
            ) => within == other && from <= other_to && other_from <= to,
            _ => overlaps(a, b),
        }
    }
    fn by_point(a: &Region, b: &Region) -> bool {
        match (a, b) {
            (Region::Seat(one), Region::Seat(other)) => one.point == other.point,
            _ => overlaps(a, b),
        }
    }
    let universe = universe();
    let (first, next) = (
        range("a", "room", "r1", 1, 3),
        range("a", "room", "r1", 3, 5),
    );
    assert!(laws::shares(inclusive, &first, &next, &universe).is_err());
    let (lock, room) = (one("a", "lock", "x"), one("a", "room", "x"));
    assert!(laws::apart(by_point, &lock, &room).is_err());
}
