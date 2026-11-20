// SPDX-License-Identifier: Apache-2.0
//! Seats and holds (§3): roles, seats, the two holds a hold of a seat can be, and what a
//! holder shows outside the ledger.

use alloc::vec::Vec;

use crate::shape::ledger::{Generation, Id, Name, Revision, Space, Time};
use crate::shape::parties::{Party, Principal};

/// A role at one point of its scope: an address, `<space>/<role>/<point>` (§3.1). It exists
/// from the moment its role is declared.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Seat {
    /// The space.
    pub space: Space,
    /// The declared role.
    pub role: Name,
    /// The point: a key, a scope with a rulebook, or a point of a footprint.
    pub point: Name,
}

/// A role's declaration, in the fields that have a plain value (§3.2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Role {
    /// Its declared name.
    pub name: Name,
    /// How many units the holds that cover one seat may take.
    pub places: Places,
    /// What a take meets when no place is free.
    pub on_full: OnFull,
    /// When a take lands.
    pub lands: Lands,
    /// The silence after which a hold lapses, and what breaks it; none for `none`.
    pub lease: Option<Lease>,
    /// The time after which a hold ends, counted from its take.
    pub term: Option<Time>,
    /// How long a place that lapsed stays unavailable.
    pub delay: Option<Time>,
    /// How long a former holder must leave the place open.
    pub cooloff: Option<Time>,
}

/// `places`: the range of units, from the lower end the role needs to the upper end the count
/// never exceeds (§3.1). `any` is the range from 0 with no upper end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Places {
    /// How many units the role needs; below it the seat reads as vacant.
    pub lower: u32,
    /// What the count never exceeds; none for `any`.
    pub upper: Option<u32>,
}

/// `on_full`: what a take meets when no place is free (§3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OnFull {
    /// The take is refused.
    Refuse,
    /// The take waits at a gate.
    Gate,
}

/// `lands`: when a take lands (§3.2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lands {
    /// At once.
    Take,
    /// Only on an offer from the named party.
    Appoint(Party),
    /// At once, with the seat's powers gated until the named ask closes for it.
    Confirm(Id),
    /// Only for the party that a recorded draw names.
    Lot,
}

/// A lease: a silence, and what breaks it (§3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Lease {
    /// The silence after which the hold lapses.
    pub silence: Time,
    /// What breaks the silence.
    pub breaks: Breaks,
}

/// What breaks a lease's silence (§3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Breaks {
    /// The holder's presence: a registration's heartbeat, or a principal attending the seat.
    Presence,
    /// Work under the hold: an admitted act that names it as its capacity or its custody.
    Work,
}

/// The seats a registration or a binding covers, of one role (§3.1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Region {
    /// One seat.
    Seat(Seat),
    /// Every seat whose point begins with these whole segments.
    Prefix {
        /// The space.
        space: Space,
        /// The role.
        role: Name,
        /// The segments.
        prefix: Name,
    },
    /// Every seat whose point lies between two, both included.
    Interval {
        /// The space.
        space: Space,
        /// The role.
        role: Name,
        /// The first point.
        from: Name,
        /// The last point.
        to: Name,
    },
    /// Every seat of the role.
    All {
        /// The space.
        space: Space,
        /// The role.
        role: Name,
    },
}

/// Who holds: a principal holds a registration of an agent's seats, and an agent's seat holds
/// a binding of any other seat (§3.1). Custody of a task is the task's own (§4.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Holder {
    /// A principal: the hold is a registration.
    Principal(Principal),
    /// An agent's seat: the hold is a binding.
    Seat(Seat),
}

/// A hold of a seat: a registration or a binding, in its position (§3.1, §3.3).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Hold {
    /// It is live.
    Live(Live),
    /// It has ended, by its holder's act or by a lapse.
    Ended(Ended),
}

/// A hold that is live (§3.3).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Live {
    /// The hold's id.
    pub id: Id,
    /// Its holder.
    pub holder: Holder,
    /// The seats it covers.
    pub region: Region,
    /// The units it takes.
    pub units: u32,
    /// Its generation; a registration's is its incarnation.
    pub generation: Generation,
    /// When its take began it.
    pub began: Time,
    /// When its lease's silence was last broken.
    pub renewed: Time,
    /// What it was made for, where it names one: an enactment, a grant or a task.
    pub source: Option<Id>,
}

/// A hold that has ended (§3.3, rule 4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ended {
    /// The hold's id.
    pub id: Id,
    /// Its holder when it ended.
    pub holder: Holder,
    /// The seats it covered.
    pub region: Region,
    /// The units it took, which a lapse keeps unavailable for the role's `delay`.
    pub units: u32,
    /// Its last generation.
    pub generation: Generation,
    /// When it ended.
    pub ended: Time,
    /// How it ended.
    pub ending: Ending,
}

/// How a hold ended (§3.2, §3.3, rule 4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ending {
    /// By its holder's `release`.
    Release,
    /// By its holder's `hand`, once the successor took.
    Hand(Holder),
    /// Otherwise than by its holder's own act.
    Lapse(Lapse),
}

/// What made a hold lapse (§3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lapse {
    /// Its lease's silence ran out.
    Lease,
    /// Its term ran out.
    Term,
    /// A `revoke`, from a party with the power.
    Revoke,
    /// The end of its source.
    Source,
    /// A restore, which advanced the space's generation.
    Restore,
}

/// What a holder shows at a resource (§3.3, rule 3): the space's generation, and the revision
/// of the latest take of one place in its chain; none where the token orders nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Token {
    /// The space's generation.
    pub generation: Generation,
    /// The revision that orders it, or none where its hold was of more places.
    pub revision: Option<Revision>,
}

/// **footprint**: a region of one type of resource, such as the files under a path (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Footprint {
    /// The type of resource, a declared name.
    pub resource: Name,
    /// The region of it.
    pub region: Name,
}

/// **card**: an agent's signed description of itself (§12), in what the plane reads of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Card {
    /// Whether a repeated hand is safe (§8.4, rule 9).
    pub repeat_safe: bool,
    /// Whether its runtimes share state; a pool needs them not to (§3.4).
    pub shared_state: bool,
    /// The wait its door states for a reply (§8.4, rule 2).
    pub wait: Time,
}

/// **door**: how the plane reaches a runtime; only a registration has one (§3.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Door {
    /// The registration whose door it is.
    pub registration: Id,
    /// Where it is reached.
    pub address: Name,
}

/// **brief**: what a new holder is handed (§3.3, rule 5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Brief {
    /// What is open at the seat, with what has been said about it.
    pub open: Vec<Id>,
    /// What ended since anything was last shown there.
    pub ended: Vec<Id>,
    /// What the seat is itself owed.
    pub owed: Vec<Id>,
}

/// **offer**: what one party makes to another, which moves nothing until it is taken (§3.3,
/// rule 1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Offer {
    /// The party that offers.
    pub by: Party,
    /// The party it is made to.
    pub to: Party,
    /// What is offered: a task or a hold.
    pub of: Id,
}

/// **collision**: a take that meets a live hold whose region overlaps its own, on a role with
/// counted places (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Collision {
    /// The region the take would cover.
    pub region: Region,
    /// The live hold it meets.
    pub hold: Id,
}
