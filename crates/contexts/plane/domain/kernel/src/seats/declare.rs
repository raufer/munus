// SPDX-License-Identifier: Apache-2.0
//! One declaration (§3.2): a role as its `rule` states it, and the defaults where it states
//! none.

use alloc::vec::Vec;

use crate::shape::ledger::{Name, Time};
use crate::shape::parties::Principal;
use crate::shape::seats::{Eligible, Lands, Lease, OnFull, Places, Role};

/// What a `rule` that declares a role states of it (§3.2): each field it names, and none for
/// a field it leaves to its default.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Declaration {
    /// Whether its seats are its keys, as `scope: key` says: an agent (§3.1).
    pub keys: bool,
    /// Who may take it.
    pub eligible: Option<Eligible>,
    /// How many units the holds that cover one seat may take.
    pub places: Option<Places>,
    /// The norms a holder has while it holds.
    pub carries: Vec<Name>,
    /// The silence after which a hold lapses, and what breaks it.
    pub lease: Option<Lease>,
    /// The time after which a hold ends, counted from its take.
    pub term: Option<Time>,
    /// How long a place that lapsed stays unavailable.
    pub delay: Option<Time>,
}

/// `places` where a role states none: a single place, the range from 1 to 1 (§3.1, §3.2).
pub const ONE_PLACE: Places = Places {
    lower: 1,
    upper: Some(1),
};

/// Returns the role `name` that `declaration` declares, by `declarer`, with the defaults of
/// §3.2 for each field it leaves out: one place; for an agent, eligible to its declarer and to
/// whom it or the owner offers, and else to any principal; a take that lands at once; and a
/// take refused when no place is free.
#[must_use]
pub fn role(name: Name, declaration: &Declaration, declarer: Principal) -> Role {
    let eligible = declaration.eligible.clone().unwrap_or(if declaration.keys {
        Eligible::Declarer
    } else {
        Eligible::Any
    });
    Role {
        name,
        declarer,
        keys: declaration.keys,
        eligible,
        carries: declaration.carries.clone(),
        places: declaration.places.unwrap_or(ONE_PLACE),
        on_full: OnFull::Refuse,
        lands: Lands::Take,
        lease: declaration.lease,
        term: declaration.term,
        delay: declaration.delay,
        cooloff: None,
    }
}
