// SPDX-License-Identifier: Apache-2.0
//! What the store answers that the suite does not ask: a first entry at generation 0, a number
//! past what SQLite's integer holds, a step or a read it has not built, the groups it has not
//! built, a read by id that stays in its space, and the time a head keeps.

use std::future::ready;

use kernel::shape::ledger::{Bookmark, Id, Name, Signal, Space, Time};
use kernel::shape::seats::Region;
use munus_store_embedded::{Embedded, Memory};
use store::{
    By, Commit, Courier, Era, Error, Fact, Followers, Guard, Keys, Ledger, Operator, Read, Row,
    Sink, Supply,
};

use crate::factory::{Backward, drive};
use crate::fixture::{at, one, space};

/// Returns a handle on a new store in memory under the name given.
fn opened(name: &str) -> Embedded<Backward> {
    Memory::new(name, Backward::default())
        .unwrap()
        .open()
        .unwrap()
}

/// Returns what a read of the entries under an id found: the head and how many rows.
fn entries(store: &Embedded<Backward>, id: &str) -> (Bookmark, usize) {
    let read: Read = drive(store.read(&space(), By::Entry(Id(id.to_owned())))).unwrap();
    (read.head, read.rows.len())
}

/// Bytes that go nowhere and come from nowhere, for the operator's calls.
struct Nowhere;

impl Sink for Nowhere {
    fn write(&mut self, _: &[u8]) -> impl Future<Output = Result<(), Error>> + Send {
        ready(Ok(()))
    }
}

impl Supply for Nowhere {
    fn read(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, Error>> + Send {
        ready(Ok(None))
    }
}

/// A space's first entry may be at generation 0, as the port's text lets it follow the empty
/// head.
///
/// Scenario: a step on the head of a space with no entry, generation 0 and revision 0, whose one
/// entry is at generation 0 and revision 1: in the same generation at the next revision (§1.1).
///
/// Expected behavior:
/// - it lands at (0, 1);
/// - the entry reads back under its id at that head.
#[test]
fn a_space_s_first_entry_may_be_at_generation_0_as_the_port_s_text_lets_it_follow_the_empty_head() {
    let store = opened("generation 0");

    let landed = drive(store.commit(one(at(0, 0), at(0, 1), 1, "x"))).unwrap();

    assert_eq!(landed, Commit::Landed(at(0, 1)));
    assert_eq!(entries(&store, "x"), (at(0, 1), 1));
}

/// A step that names a number past what SQLite's integer holds is not built, and writes nothing.
///
/// Scenario: two steps on the empty head, each of one entry: one at generation 1 and a revision
/// past the integer's largest value, which follows the empty head at a later generation; and one
/// at (1, 1) whose time is past it.
///
/// Expected behavior:
/// - each is answered `not_built`;
/// - neither entry reads back, and the head is still the empty one.
#[test]
fn a_step_that_names_a_number_past_what_sqlite_s_integer_holds_is_not_built_and_writes_nothing() {
    let store = opened("numbers");
    let past = u64::try_from(i64::MAX).unwrap() + 1;

    let answered = [
        drive(store.commit(one(at(0, 0), at(1, past), 1, "revision"))),
        drive(store.commit(one(at(0, 0), at(1, 1), past, "time"))),
    ];

    assert_eq!(answered, [Err(Error::NotBuilt), Err(Error::NotBuilt)]);
    assert_eq!(entries(&store, "revision"), (at(0, 0), 0));
    assert_eq!(entries(&store, "time"), (at(0, 0), 0));
}

/// At a later generation an entry takes a later revision, and never the same or an earlier one.
///
/// Scenario: two spaces whose heads stand at (1, 2), after two entries; on each, steps of one
/// entry at generation 2 and the revision before the head's, the head's own, the next one, and
/// one forty past it (§1.1).
///
/// Expected behavior:
/// - in each space the first two entries land at (1, 1) and (1, 2);
/// - at (2, 1) and at (2, 2) each is refused as not next, and writes nothing;
/// - at (2, 3) it lands in the first space, and at (2, 42) in the second.
#[test]
fn at_a_later_generation_an_entry_takes_a_later_revision_and_never_the_same_or_an_earlier_one() {
    let store = opened("later generation");
    let b = Space(Name("b".to_owned()));
    let in_space = |home: &Space, on, place, id| {
        let mut made = one(on, place, 1, id);
        made.space = home.clone();
        made
    };
    for home in [space(), b.clone()] {
        let first = drive(store.commit(in_space(&home, at(0, 0), at(1, 1), "first")));
        let second = drive(store.commit(in_space(&home, at(1, 1), at(1, 2), "second")));
        assert_eq!(
            (first, second),
            (Ok(Commit::Landed(at(1, 1))), Ok(Commit::Landed(at(1, 2))))
        );
    }

    let refused = [
        drive(store.commit(in_space(&space(), at(1, 2), at(2, 1), "earlier"))),
        drive(store.commit(in_space(&space(), at(1, 2), at(2, 2), "same"))),
    ];
    let next = drive(store.commit(in_space(&space(), at(1, 2), at(2, 3), "next")));
    let past = drive(store.commit(in_space(&b, at(1, 2), at(2, 42), "past")));

    assert_eq!(refused, [Err(Error::NotNext), Err(Error::NotNext)]);
    assert_eq!(entries(&store, "earlier"), (at(2, 3), 0));
    assert_eq!(entries(&store, "same"), (at(2, 3), 0));
    assert_eq!(next, Ok(Commit::Landed(at(2, 3))));
    assert_eq!(past, Ok(Commit::Landed(at(2, 42))));
}

/// A step that rests on a signal, or whose fact carries a region or a due time, is not built, and
/// writes nothing.
///
/// Scenario: three steps on the empty head, each of one entry: one that rests on a heartbeat;
/// one whose fact covers every seat of a role; one whose fact falls due at a time.
///
/// Expected behavior:
/// - each is answered `not_built`;
/// - no entry reads back, and the head is still the empty one.
#[test]
fn a_step_that_rests_on_a_signal_or_whose_fact_carries_a_region_or_a_due_time_is_not_built() {
    let store = opened("keys");
    let mut resting = one(at(0, 0), at(1, 1), 1, "resting");
    resting.signals = vec![Guard {
        signal: Signal::Heartbeat,
        about: Id("t".to_owned()),
        at: Time(1),
    }];
    let keyed = |id: &str, keys: Keys| {
        let mut keyed = one(at(0, 0), at(1, 1), 1, id);
        keyed.facts = vec![Fact {
            id: Id("f".to_owned()),
            written: b"f".to_vec(),
            keys,
        }];
        keyed
    };
    let region = Keys {
        regions: vec![Region::All {
            space: space(),
            role: Name("lock".to_owned()),
        }],
        ..Keys::default()
    };
    let due = Keys {
        due: Some(Time(5)),
        ..Keys::default()
    };

    let answered = [
        drive(store.commit(resting)),
        drive(store.commit(keyed("region", region))),
        drive(store.commit(keyed("due", due))),
    ];

    assert_eq!(
        answered,
        [
            Err(Error::NotBuilt),
            Err(Error::NotBuilt),
            Err(Error::NotBuilt)
        ]
    );
    for id in ["resting", "region", "due"] {
        assert_eq!(entries(&store, id), (at(0, 0), 0), "{id}");
    }
}

/// The reads by region and by due time, and every call of the courier, of followers and of the
/// operator, are not built.
///
/// Scenario: a store in memory asked to read by every seat of a role and by a due time, for what
/// is due, for a feed, to save and read a cursor, and for a backup, a restore, an export and an
/// import.
///
/// Expected behavior:
/// - each of the ten answers `not_built`.
#[test]
fn the_reads_by_region_and_by_due_time_and_the_courier_followers_and_operator_are_not_built() {
    let store = opened("unbuilt");
    let (a, follower) = (space(), Name("follower".to_owned()));
    let every = Region::All {
        space: space(),
        role: Name("lock".to_owned()),
    };

    let reads = [
        drive(store.read(&a, By::Region(every))).err(),
        drive(store.read(&a, By::Due(Time(5)))).err(),
        drive(store.due(Time(5), 10)).err(),
        drive(store.feed(&a, at(0, 0), 10)).err(),
        drive(store.save(&follower, &a, at(0, 0))).err(),
        drive(store.cursor(&follower, &a)).err(),
    ];
    let operator = [
        drive(store.backup(&mut Nowhere)).err(),
        drive(store.restore(&mut Nowhere, Era(1))).err(),
        drive(store.export(&mut Nowhere)).err(),
        drive(store.import(&mut Nowhere, Era(1))).err(),
    ];

    assert_eq!(reads, [Some(Error::NotBuilt); 6]);
    assert_eq!(operator, [Some(Error::NotBuilt); 4]);
}

/// A read by id answers what its own space holds under the id, and nothing of another space.
///
/// Scenario: two spaces, `a` and `b`, each with an entry under the id `x` and the fact `f`, each
/// written with its space's name (§9, clause 1).
///
/// Expected behavior:
/// - each step lands at (1, 1), each space counting its own revisions;
/// - a read of the entries under `x` in each space finds its own entry alone;
/// - a read of the fact `f` in each space finds its own state alone.
#[test]
fn a_read_by_id_answers_what_its_own_space_holds_under_the_id_and_nothing_of_another() {
    let store = opened("spaces");
    let b = Space(Name("b".to_owned()));
    let mut landed = Vec::new();
    for (home, written) in [(space(), "in a"), (b.clone(), "in b")] {
        let mut made = one(at(0, 0), at(1, 1), 1, "x");
        made.space = home;
        made.entries[0].written = written.as_bytes().to_vec();
        made.facts = vec![Fact {
            id: Id("f".to_owned()),
            written: written.as_bytes().to_vec(),
            keys: Keys::default(),
        }];
        landed.push(drive(store.commit(made)));
    }

    let found = |home: &Space, by: By| -> Vec<Row> { drive(store.read(home, by)).unwrap().rows };
    let row = |written: &str, id: &str| Row {
        id: Id(id.to_owned()),
        written: written.as_bytes().to_vec(),
    };

    assert_eq!(
        landed,
        [Ok(Commit::Landed(at(1, 1))), Ok(Commit::Landed(at(1, 1)))]
    );
    assert_eq!(
        found(&space(), By::Entry(Id("x".to_owned()))),
        [row("in a", "x")]
    );
    assert_eq!(found(&b, By::Entry(Id("x".to_owned()))), [row("in b", "x")]);
    assert_eq!(
        found(&space(), By::Fact(Id("f".to_owned()))),
        [row("in a", "f")]
    );
    assert_eq!(found(&b, By::Fact(Id("f".to_owned()))), [row("in b", "f")]);
}

/// The head keeps the time of the step's last entry, so a later step may not go behind it.
///
/// Scenario: a step of two entries at the times 5 and 7, and then a step on its head of one
/// entry at 6, behind the last entry but not the first (§1.1).
///
/// Expected behavior:
/// - the first lands at (1, 2);
/// - the second is refused as `time_behind`, and writes nothing.
#[test]
fn the_head_keeps_the_time_of_the_step_s_last_entry_so_a_later_step_may_not_go_behind_it() {
    let store = opened("last time");
    let mut two = one(at(0, 0), at(1, 1), 5, "five");
    let mut seven = one(at(1, 1), at(1, 2), 7, "seven").entries;
    two.entries.append(&mut seven);

    let landed = drive(store.commit(two));
    let behind = drive(store.commit(one(at(1, 2), at(1, 3), 6, "six")));

    assert_eq!(landed, Ok(Commit::Landed(at(1, 2))));
    assert_eq!(behind, Err(Error::TimeBehind));
    assert_eq!(entries(&store, "six"), (at(1, 2), 0));
}
