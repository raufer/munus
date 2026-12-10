// SPDX-License-Identifier: Apache-2.0
//! What the store's own tests write: a space, an author, and a step of one entry.

use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Revision, Space, Time};
use kernel::shape::parties::{Author, Principal};
use kernel::shape::seats::Seat;
use store::{Era, Recorded, Step};

/// Returns the space `a`.
pub fn space() -> Space {
    Space(Name("a".to_owned()))
}

/// Returns the bookmark of a generation and a revision.
pub const fn at(generation: u64, revision: u64) -> Bookmark {
    Bookmark {
        generation: Generation(generation),
        revision: Revision(revision),
    }
}

/// Returns the principal `p`, acting as the agent's seat `p` in space `a`.
pub fn author() -> Author {
    Author::Principal {
        principal: Principal(Name("p".to_owned())),
        seat: Seat {
            space: space(),
            role: Name("agent".to_owned()),
            point: Name("p".to_owned()),
        },
        capacity: None,
        chain: Vec::new(),
    }
}

/// Returns a step in space `a`, at era 0, on the head `on`, of one entry under the id given, at
/// `place` and the time given, with no fact.
pub fn one(on: Bookmark, place: Bookmark, time: u64, id: &str) -> Step {
    Step {
        space: space(),
        era: Era(0),
        expected: on,
        signals: Vec::new(),
        entries: vec![Recorded {
            at: place,
            time: Time(time),
            author: author(),
            id: Id(id.to_owned()),
            written: id.as_bytes().to_vec(),
            content: Vec::new(),
        }],
        facts: Vec::new(),
        measures: Vec::new(),
        heads: Vec::new(),
        worked: None,
        turns: Vec::new(),
        values: Vec::new(),
    }
}
