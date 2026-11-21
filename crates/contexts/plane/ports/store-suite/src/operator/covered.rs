// SPDX-License-Identifier: Apache-2.0
//! What the facts of a step cover, one of each kind of region, and the reads by overlap that a
//! restore and an import must answer as the kernel's `seats::region::overlaps` says.

use kernel::shape::ledger::{Bookmark, Name, Space, Time};
use kernel::shape::seats::{Region, Seat};
use store::{By, Era, Keys, Ledger};

use crate::calls::{commit, read, which};
use crate::fixture::{author, entry, fact, next, step};
use crate::judge;

/// Returns the role every region here is of, `lock`.
fn lock() -> Name {
    Name("lock".to_owned())
}

/// Returns the seat of `lock` in `s` at the point given.
fn seat(s: &Space, point: &str) -> Region {
    Region::Seat(Seat {
        space: s.clone(),
        role: lock(),
        point: Name(point.to_owned()),
    })
}

/// Returns each fact `keyed` writes in `s`, by its id, with the regions it covers: every seat of
/// `lock`, the seat `desk`, the prefix `wing`, the interval of `room` from 3 up to 10, and none for
/// the fact that falls due.
fn covering(s: &Space) -> Vec<(String, Vec<Region>)> {
    let prefix = Region::Prefix {
        space: s.clone(),
        role: lock(),
        prefix: Name("wing".to_owned()),
    };
    let interval = Region::Interval {
        space: s.clone(),
        role: lock(),
        within: Name("room".to_owned()),
        from: 3,
        to: 10,
    };
    let every = Region::All {
        space: s.clone(),
        role: lock(),
    };
    [
        ("hold", vec![every]),
        ("seat", vec![seat(s, "desk")]),
        ("prefix", vec![prefix]),
        ("interval", vec![interval]),
        ("due", Vec::new()),
    ]
    .into_iter()
    .map(|(id, regions)| (id.to_owned(), regions))
    .collect()
}

/// Returns the regions a read by overlap asks in `s`, of each kind: a seat no fact names but by its
/// role, the seat `desk`, a seat within the interval, a seat under the prefix's own, an interval
/// inside the interval, and every seat of `lock`.
fn asked(s: &Space) -> [Region; 6] {
    [
        seat(s, "x"),
        seat(s, "desk"),
        seat(s, "room/4"),
        Region::Prefix {
            space: s.clone(),
            role: lock(),
            prefix: Name("wing/east".to_owned()),
        },
        Region::Interval {
            space: s.clone(),
            role: lock(),
            within: Name("room".to_owned()),
            from: 5,
            to: 7,
        },
        Region::All {
            space: s.clone(),
            role: lock(),
        },
    ]
}

/// Says what the facts of the step [`keyed`] commits cover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Covers {
    /// Each fact its regions of [`covering`], the last falling due at 7.
    Regions,
    /// No fact any region, nor a due time.
    Nothing,
}

/// Commits in `s`, on the head `on`, one step whose facts are those of [`covering`], each
/// covering what `covers` says; returns the head after it.
pub(super) async fn keyed<L: Ledger>(
    store: &L,
    (s, era): (&Space, Era),
    on: Bookmark,
    covers: Covers,
) -> Result<Bookmark, String> {
    let kept = covers == Covers::Regions;
    let facts = covering(s)
        .into_iter()
        .map(|(id, regions)| {
            let keys = Keys {
                due: (kept && id == "due").then_some(Time(7)),
                regions: if kept { regions } else { Vec::new() },
                ..Keys::default()
            };
            fact(&id, id.as_bytes(), keys)
        })
        .collect();
    let at = next(on);
    let name = if kept { "keyed" } else { "unkeyed" };
    let made = vec![entry(at, 3, &author("p"), name, name.as_bytes())];
    judge::landed(&commit(store, step(s, era, on, made, facts)).await, at)?;
    Ok(at)
}

/// Holds that each read by overlap of [`asked`] in `s` finds the facts of [`covering`] whose
/// regions overlap it, as the kernel says; `what` says when it was read.
pub(super) async fn covered<L: Ledger>(store: &L, s: &Space, what: &str) -> Result<(), String> {
    let held = covering(s);
    for region in asked(s) {
        let by = By::Region(region.clone());
        let named = format!("{what}, {}", which(s, &by));
        judge::overlapping(&named, &read(store, s, by).await?, &region, &held)?;
    }
    Ok(())
}
