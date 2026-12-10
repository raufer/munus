// SPDX-License-Identifier: Apache-2.0
//! The space the driver opens: its name and owner, the role `agent` whose seats are keys, and the
//! seat and principal of an agent by its name. The lines of §6.7 that stand are the machine's
//! defaults.

use kernel::acts::Stated;
use kernel::acts::rule::Rule;
use kernel::seats::declare::Declaration;
use kernel::shape::ledger::{Name, Space};
use kernel::shape::parties::Principal;
use kernel::shape::seats::{Eligible, Seat};

/// The principal that owns the space.
pub(super) const OWNER: &str = "owner";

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
