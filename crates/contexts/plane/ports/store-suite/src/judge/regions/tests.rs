// SPDX-License-Identifier: Apache-2.0
//! The judgment of a read by region, over answers built by hand.

use kernel::shape::ledger::{Id, Name};
use kernel::shape::seats::{Region, Seat};
use store::{Era, Read, Row};

use super::overlapping;
use crate::fixture::{EMPTY, space};

/// Returns the seat of the role `room` in space `a` at a point.
fn seat(point: &str) -> Region {
    Region::Seat(Seat {
        space: space("a"),
        role: Name("room".to_owned()),
        point: Name(point.to_owned()),
    })
}

/// Returns the numbered points of a type of the role `room` in space `a` in a range.
fn slots(within: &str, from: u64, to: u64) -> Region {
    Region::Interval {
        space: space("a"),
        role: Name("room".to_owned()),
        within: Name(within.to_owned()),
        from,
        to,
    }
}

/// Returns a read that found the facts named, each written as its id.
fn found(ids: &[&str]) -> Read {
    Read {
        era: Era(0),
        head: EMPTY,
        rows: ids
            .iter()
            .map(|id| Row {
                id: Id((*id).to_owned()),
                written: id.as_bytes().to_vec(),
            })
            .collect(),
    }
}

/// A read by region is judged by the facts whose regions the kernel says overlap it.
///
/// Scenario: four facts, one covering the seat `x`, one the prefix `x`, one the seat `xy`, and one
/// both the seat `z` and the numbered points of `r` from 1 up to 3; reads by the prefix `x`, by
/// the seat `r/3`, the interval's last point, by the seat `r/2`, and by the interval of `r` from 4
/// up to 4, which holds no seat (§3.1).
///
/// Expected behavior:
/// - the prefix `x` holds the two facts of `x` and is found where it misses one or takes the fact
///   of `xy`, whose region shares only its first letters;
/// - the seat `r/3` holds nothing, and is found where it takes the interval's fact;
/// - the seat `r/2` holds the fact of the interval and the seat `z`;
/// - the empty interval holds nothing;
/// - what is found names the read and the rows due.
#[test]
fn a_read_by_region_is_judged_by_the_facts_whose_regions_the_kernel_says_overlap_it() {
    let prefix = Region::Prefix {
        space: space("a"),
        role: Name("room".to_owned()),
        prefix: Name("x".to_owned()),
    };
    let held = [
        ("seat", vec![seat("x")]),
        ("prefix", vec![prefix.clone()]),
        ("letters", vec![seat("xy")]),
        ("both", vec![seat("z"), slots("r", 1, 3)]),
    ]
    .map(|(id, regions)| (id.to_owned(), regions));
    let judged = |ids: &[&str], asked: &Region| overlapping("the read", &found(ids), asked, &held);

    let holds = [
        judged(&["seat", "prefix"], &prefix),
        judged(&[], &seat("r/3")),
        judged(&["both"], &seat("r/2")),
        judged(&[], &slots("r", 4, 4)),
    ];
    let broken = [
        judged(&["seat"], &prefix),
        judged(&["seat", "prefix", "letters"], &prefix),
        judged(&["both"], &seat("r/3")),
    ];

    assert_eq!(holds, [Ok(()), Ok(()), Ok(()), Ok(())]);
    for found in &broken {
        let said = found.clone().unwrap_err();
        assert!(said.starts_with("the read found"), "{said}");
    }
    assert!(
        broken[0].clone().unwrap_err().contains("where 2 rows"),
        "{broken:?}"
    );
}
