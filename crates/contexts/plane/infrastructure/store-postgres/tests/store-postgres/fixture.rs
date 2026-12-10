// SPDX-License-Identifier: Apache-2.0
//! What the store's own tests write: the space `a`, the agent `p`, and steps of entries named by
//! their ids, each at the next revision of generation 1.

use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Revision, Space, Time};
use kernel::shape::parties::{Author, Principal};
use kernel::shape::seats::Seat;
use store::{Era, Fact, Keys, Recorded, Step};

/// Returns a name of the kernel.
pub fn name(text: &str) -> Name {
    Name(text.to_owned())
}

/// Returns the space the tests write.
pub fn home() -> Space {
    Space(name("a"))
}

/// Returns the bookmark at revision `revision` of generation 1, or the empty head at 0.
pub const fn head(revision: u64) -> Bookmark {
    let generation = if revision == 0 { 0 } else { 1 };
    Bookmark {
        generation: Generation(generation),
        revision: Revision(revision),
    }
}

/// Returns the seat of `role` at `point` in the space the tests write.
pub fn seat(role: &str, point: &str) -> Seat {
    Seat {
        space: home(),
        role: name(role),
        point: name(point),
    }
}

/// Returns a step at era 0 on the head at revision `after`, of an entry for each id given, each at
/// the next revision and the time 1, written as its id, by the agent `p`.
pub fn step(after: u64, ids: &[&str]) -> Step {
    let entries = (after + 1..).zip(ids).map(|(revision, id)| Recorded {
        at: head(revision),
        time: Time(1),
        author: Author::Principal {
            principal: Principal(name("p")),
            seat: seat("agent", "p"),
            capacity: None,
            chain: Vec::new(),
        },
        id: Id((*id).to_owned()),
        written: id.as_bytes().to_vec(),
        content: b"content".to_vec(),
    });
    Step {
        space: home(),
        era: Era(0),
        expected: head(after),
        signals: Vec::new(),
        entries: entries.collect(),
        facts: Vec::new(),
        measures: Vec::new(),
        heads: Vec::new(),
        worked: None,
        turns: Vec::new(),
        values: Vec::new(),
    }
}

/// Returns a fact under `id`, written as `written`, found by the keys given.
pub fn fact(id: &str, written: &str, keys: Keys) -> Fact {
    Fact {
        id: Id(id.to_owned()),
        made: false,
        written: written.as_bytes().to_vec(),
        keys,
    }
}
