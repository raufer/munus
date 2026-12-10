// SPDX-License-Identifier: Apache-2.0
//! What the clauses write: spaces, authors, entries and steps, and the workload whose steps
//! hold one to four entries each and move two facts with them.
//!
//! A space's first entry is at generation 1, after the head of a space with no entry,
//! generation 0 and revision 0: the specification's table of entry forms has a first
//! restore's own entry at generation 2 (§1.1). The bytes the plane would write of an entry
//! carry the id of the entry before it, as the plane's own carry the hash before it, so that
//! a chain written whole can be walked when it is read back.

use kernel::shape::ledger::{
    Bookmark, Generation, Grouped, Id, Measure, Name, Revision, Space, Time,
};
use kernel::shape::parties::{Author, Capacity, Party, Principal};
use kernel::shape::seats::{Region, Seat, Worked};
use kernel::shape::turn::{Item, Served};
use store::{Appended, Counts, Era, Fact, Fed, Keys, Recorded, Step};

/// The head of a space with no entry.
pub(crate) const EMPTY: Bookmark = at(0, 0);

/// Returns the space of the given name.
pub(crate) fn space(name: &str) -> Space {
    Space(Name(name.to_owned()))
}

/// Returns the id of the given text.
pub(crate) fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// Returns the bookmark of a generation and a revision.
pub(crate) const fn at(generation: u64, revision: u64) -> Bookmark {
    Bookmark {
        generation: Generation(generation),
        revision: Revision(revision),
    }
}

/// Returns the bookmark that follows a head in its generation, the first entry of a space at
/// generation 1.
pub(crate) const fn next(head: Bookmark) -> Bookmark {
    let generation = if head.generation.0 == 0 {
        1
    } else {
        head.generation.0
    };
    at(generation, head.revision.0 + 1)
}

/// Returns the seat of an agent in space `a`, at a point of the given name.
pub(crate) fn seat(point: &str) -> Seat {
    Seat {
        space: space("a"),
        role: Name("agent".to_owned()),
        point: Name(point.to_owned()),
    }
}

/// Returns the author that is a principal of the given name, acting as its own agent's seat.
pub(crate) fn author(name: &str) -> Author {
    at_seat(name, name)
}

/// Returns the author that is a principal of the given name, acting as the agent's seat at the
/// point given.
pub(crate) fn at_seat(name: &str, point: &str) -> Author {
    Author::Principal {
        principal: Principal(Name(name.to_owned())),
        seat: seat(point),
        capacity: None,
        chain: Vec::new(),
    }
}

/// Returns the author that is the scope's owner, a principal of the given name acting with no
/// seat: another author of an id and a count than the same principal at a seat.
pub(crate) fn owner(name: &str) -> Author {
    Author::Owner(Principal(Name(name.to_owned())))
}

/// Returns the author of the given name at its own agent's seat, as [`author`] does, but in the
/// capacity of another seat and under a chain of holds: the same author of an id and of a count.
pub(crate) fn in_capacity(name: &str) -> Author {
    Author::Principal {
        principal: Principal(Name(name.to_owned())),
        seat: seat(name),
        capacity: Some(Capacity::Seat(seat("held"))),
        chain: vec![Generation(3)],
    }
}

/// Returns an entry as a step writes it.
pub(crate) fn entry(
    at: Bookmark,
    time: u64,
    author: &Author,
    id: &str,
    written: &[u8],
) -> Recorded {
    Recorded {
        at,
        time: Time(time),
        author: author.clone(),
        id: Id(id.to_owned()),
        written: written.to_vec(),
        content: format!("the content of {id}").into_bytes(),
    }
}

/// Returns a fact a step moves to a state, found by the keys given.
pub(crate) fn fact(id: &str, written: &[u8], keys: Keys) -> Fact {
    Fact {
        id: Id(id.to_owned()),
        made: false,
        written: written.to_vec(),
        keys,
    }
}

/// Returns a fact a step makes at a state, found by the keys given.
pub(crate) fn made(id: &str, written: &[u8], keys: Keys) -> Fact {
    Fact {
        made: true,
        ..fact(id, written, keys)
    }
}

/// Returns a step of entries and facts on a head, which rests on no signal, adds to no measure,
/// serves nothing and is no work.
pub(crate) fn step(
    space: &Space,
    era: Era,
    expected: Bookmark,
    entries: Vec<Recorded>,
    facts: Vec<Fact>,
) -> Step {
    Step {
        space: space.clone(),
        era,
        expected,
        signals: Vec::new(),
        entries,
        facts,
        measures: Vec::new(),
        heads: Vec::new(),
        worked: None,
        turns: Vec::new(),
        values: Vec::new(),
    }
}

/// Returns entries as a right store's feed gives them back: each at its bookmark, with what was
/// written of it and its content.
pub(crate) fn fed_of<'a>(entries: impl IntoIterator<Item = &'a Recorded>) -> Vec<Fed> {
    entries
        .into_iter()
        .map(|entry| Fed {
            at: entry.at,
            written: entry.written.clone(),
            content: entry.content.clone(),
        })
        .collect()
}

/// Returns the entries of workload steps `from` to `to`, in their order.
pub(crate) fn entries_of(space: &Space, era: Era, from: u64, to: u64) -> Vec<Recorded> {
    (from..=to)
        .flat_map(|k| workload(space, era, k).entries)
        .collect()
}

/// Returns the bytes the plane would write of an entry: its id, and the id of the entry before.
pub(crate) fn linked(id: &str, previous: &str) -> Vec<u8> {
    format!("entry {id} after {previous}").into_bytes()
}

/// Returns the party every fact of the workload names.
pub(crate) fn party() -> Party {
    Party::Seat(seat("workload"))
}

/// Returns how many entries step `k` of the workload holds: one to four.
pub(crate) const fn size(k: u64) -> u64 {
    k % 4 + 1
}

/// Returns the revision of the last entry of workload step `k`, 0 before the first.
pub(crate) fn ends(k: u64) -> u64 {
    (1..=k).map(size).sum()
}

/// Returns the head after workload step `k`, the empty head before the first.
pub(crate) fn head_after(k: u64) -> Bookmark {
    if k == 0 { EMPTY } else { at(1, ends(k)) }
}

/// Returns the ids of the entries of workload step `k`, in their order.
pub(crate) fn ids(k: u64) -> Vec<String> {
    (0..size(k)).map(|i| format!("s{k}e{i}")).collect()
}

/// Returns workload step `k`, from 1, on the head of step `k - 1`: its entries, each linked to
/// the one before; the facts `steps` and `size`, which say `k` and its size and name the
/// workload's party; and one to the measure `steps`, for that party. It serves nothing and is no
/// work, so that a store that keeps neither yet runs every clause of the workload.
pub(crate) fn workload(space: &Space, era: Era, k: u64) -> Step {
    let before = head_after(k.saturating_sub(1));
    // The first step's first entry follows no entry: step 0 is no step, and has no ids.
    let mut previous = if k <= 1 {
        "none".to_owned()
    } else {
        ids(k - 1)
            .last()
            .cloned()
            .unwrap_or_else(|| "none".to_owned())
    };
    let mut entries = Vec::new();
    let mut place = before;
    for id in ids(k) {
        place = next(place);
        entries.push(entry(
            place,
            k,
            &author(&format!("a{}", k % 3)),
            &id,
            &linked(&id, &previous),
        ));
        previous = id;
    }
    let keys = || Keys {
        parties: vec![party()],
        ..Keys::default()
    };
    let mut step = step(
        space,
        era,
        before,
        entries,
        vec![
            fact("steps", k.to_string().as_bytes(), keys()),
            fact("size", size(k).to_string().as_bytes(), keys()),
        ],
    );
    step.measures = vec![Appended {
        measure: measure(),
        group: grouped(),
        amount: 1,
    }];
    step
}

/// Returns the seat whose head each carrying step serves, and that its new fact is keyed at.
pub(crate) fn carrier() -> Seat {
    seat("carrier")
}

/// Returns the id of the hold each carrying step is work under, which no fact of the workload is.
pub(crate) fn worked_under() -> Id {
    id("worked under")
}

/// Returns what carrying step `k` serves: the new fact it makes.
pub(crate) fn served_by(k: u64) -> Served {
    Served {
        seat: carrier(),
        word: Item::Task,
        fact: id(&format!("c{k}")),
    }
}

/// Returns the group each carrying step's new fact counts in, of [`measure`].
pub(crate) fn carried() -> Vec<Grouped> {
    vec![Grouped::Party(Party::Seat(carrier()))]
}

/// Returns carrying step `k`: workload step `k` that also serves one item to the carrier's head,
/// is work under one hold at the time `k`, and makes one new fact, keyed at the carrier's seat and
/// counting in one group.
pub(crate) fn carrying(space: &Space, era: Era, k: u64) -> Step {
    let mut step = workload(space, era, k);
    let item = served_by(k);
    let keys = Keys {
        regions: vec![Region::Seat(carrier())],
        counts: vec![Counts {
            measure: measure(),
            group: carried(),
            once: item.fact.clone(),
            since: Time(k),
        }],
        ..Keys::default()
    };
    step.facts
        .push(fact(&item.fact.0, k.to_string().as_bytes(), keys));
    step.heads = vec![item];
    step.worked = Some(Worked {
        hold: worked_under(),
        at: Time(k),
        due: None,
    });
    step
}

/// Returns the measure each workload step appends one to, `steps`.
pub(crate) fn measure() -> Measure {
    Measure {
        name: Name("steps".to_owned()),
    }
}

/// Returns the group of [`measure`] each workload step appends to: the workload's party.
pub(crate) fn grouped() -> Vec<Grouped> {
    vec![Grouped::Party(party())]
}

/// How many facts each step of the wide workload moves.
pub(crate) const WIDE: usize = 50;

/// Returns the party the wide workload's facts name.
pub(crate) fn wide_party() -> Party {
    Party::Seat(seat("wide"))
}

/// Returns step `k`, from 1, of the wide workload: one entry, and every one of its facts moved
/// to `k`.
pub(crate) fn wide(space: &Space, era: Era, k: u64) -> Step {
    let before = if k <= 1 { EMPTY } else { at(1, k - 1) };
    let written = k.to_string();
    let facts = (0..WIDE)
        .map(|f| {
            let keys = Keys {
                parties: vec![wide_party()],
                ..Keys::default()
            };
            fact(&format!("f{f}"), written.as_bytes(), keys)
        })
        .collect();
    let name = format!("wide{k}");
    let made = entry(next(before), k, &author("p"), &name, name.as_bytes());
    step(space, era, before, vec![made], facts)
}

#[cfg(test)]
mod tests;
