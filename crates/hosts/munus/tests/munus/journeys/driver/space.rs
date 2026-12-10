// SPDX-License-Identifier: Apache-2.0
//! The space the driver opens: its name and owner, the role `agent` whose seats are keys, the
//! lines of §6.7 that stand, and the seat and principal of an agent by its name.

use kernel::acts::Stated;
use kernel::acts::rule::Rule;
use kernel::seats::declare::Declaration;
use kernel::shape::ledger::{Name, Space, Time};
use kernel::shape::parties::Principal;
use kernel::shape::rules::{Bound, Line, Share};
use kernel::shape::seats::{Eligible, Seat};
use machine::Standing;

/// The principal that owns the space.
pub(super) const OWNER: &str = "owner";

/// The length of a day, in seconds.
const DAY: u64 = 86_400;

/// The space.
pub(super) fn space() -> Space {
    Space(Name("kit".to_owned()))
}

/// The principal named `who`.
pub(super) fn principal(who: &str) -> Principal {
    Principal(Name(who.to_owned()))
}

/// The seat of the role `agent` at `point`.
pub(super) fn seat(point: &str) -> Seat {
    Seat {
        space: space(),
        role: Name("agent".to_owned()),
        point: Name(point.to_owned()),
    }
}

/// The owner's declaration of the role `agent`: its seats are its keys, any principal eligible.
pub(super) fn declare() -> Stated {
    Stated::Rule(Rule::Role {
        name: Name("agent".to_owned()),
        declaration: Declaration {
            keys: Some(true),
            eligible: Some(Eligible::Any),
            places: None,
            carries: Vec::new(),
            lease: None,
            term: None,
            delay: None,
            matching: None,
            keepalive: None,
        },
    })
}

/// The lines of §6.7 that a send meets, each at its default.
pub(super) fn lines() -> Vec<Standing> {
    let per = |count, window| Bound::PerWindow {
        count,
        window: Time(window),
    };
    let half = Share::new(1, 2).map(Bound::Share);
    [
        ("hops", Some(Bound::Count(4))),
        ("repeats", Some(Bound::Length(Time(DAY)))),
        ("rate", Some(per(30, 3_600))),
        ("burst", Some(per(10, 60))),
        ("limit for a pair", Some(per(20, DAY))),
        ("unattended", Some(Bound::Count(20))),
        ("gated", Some(Bound::Count(100))),
        ("share", half),
    ]
    .into_iter()
    .filter_map(|(guard, bound)| {
        bound.map(|bound| Standing {
            guard: Name(guard.to_owned()),
            line: Line { bound },
        })
    })
    .collect()
}
