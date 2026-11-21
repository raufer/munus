// SPDX-License-Identifier: Apache-2.0
//! What the store answers that the suite does not ask: a first entry at generation 0, a number
//! past what SQLite's integer holds in a step, a read over a window or a feed's cursor, a step or
//! a read it has not built, the calls it has not built, a read by id that stays in its space, and
//! the time a head keeps.

use std::future::ready;

use kernel::shape::ledger::{Bookmark, Grouped, Id, Measure, Name, Space, Time, Window};
use kernel::shape::seats::Region;
use munus_store_embedded::{Embedded, Memory};
use store::{
    By, Commit, Courier, Era, Error, Fact, Followers, Keys, Ledger, Operator, Read, Row, Sink,
    Supply,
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

/// A step that names a number past what SQLite's integer holds is too large, and writes nothing.
///
/// Scenario: two steps on the empty head, each of one entry: one at generation 1 and a revision
/// past the integer's largest value, which follows the empty head at a later generation; and one
/// at (1, 1) whose time is past it.
///
/// Expected behavior:
/// - each is answered `too_large`;
/// - neither entry reads back, and the head is still the empty one.
#[test]
fn a_step_that_names_a_number_past_what_sqlite_s_integer_holds_is_too_large_and_writes_nothing() {
    let store = opened("numbers");
    let past = u64::try_from(i64::MAX).unwrap() + 1;

    let answered = [
        drive(store.commit(one(at(0, 0), at(1, past), 1, "revision"))),
        drive(store.commit(one(at(0, 0), at(1, 1), past, "time"))),
    ];

    assert_eq!(answered, [Err(Error::TooLarge), Err(Error::TooLarge)]);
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

/// A step whose fact covers a prefix or an interval of seats is not built, and writes nothing.
///
/// Scenario: two steps on the empty head, each of one entry and one fact: the fact of one covers
/// the seats of the role `lock` whose point begins with `x`, and that of the other the seats of
/// the type `slot` from 0 up to 12; what overlaps either waits for the store's next change,
/// which takes it from the kernel's function (§3.1).
///
/// Expected behavior:
/// - each is answered `not_built`;
/// - no entry and no fact reads back, and the head is still the empty one.
#[test]
fn a_step_whose_fact_covers_a_prefix_or_an_interval_of_seats_is_not_built_and_writes_nothing() {
    let store = opened("prefix and interval");
    let covering = |id: &str, region: Region| {
        let mut keyed = one(at(0, 0), at(1, 1), 1, id);
        keyed.facts = vec![Fact {
            id: Id(id.to_owned()),
            written: id.as_bytes().to_vec(),
            keys: Keys {
                regions: vec![region],
                ..Keys::default()
            },
        }];
        keyed
    };
    let lock = Name("lock".to_owned());
    let prefix = Region::Prefix {
        space: space(),
        role: lock.clone(),
        prefix: Name("x".to_owned()),
    };
    let interval = Region::Interval {
        space: space(),
        role: lock,
        within: Name("slot".to_owned()),
        from: 0,
        to: 12,
    };

    let answered = [
        drive(store.commit(covering("prefix", prefix))),
        drive(store.commit(covering("interval", interval))),
    ];

    assert_eq!(answered, [Err(Error::NotBuilt), Err(Error::NotBuilt)]);
    for id in ["prefix", "interval"] {
        assert_eq!(entries(&store, id), (at(0, 0), 0), "{id}");
        let fact = drive(store.read(&space(), By::Fact(Id(id.to_owned())))).unwrap();
        assert_eq!(fact.rows, [], "{id}");
    }
}

/// The reads by a prefix, by an interval and by due time, what is due, a follower's saved cursor
/// and every call of the operator are not built.
///
/// Scenario: a store in memory asked to read by the seats of a role whose point begins with `x`,
/// by those of the type `slot` from 0 up to 12, and by a due time, for what is due, to save and
/// read a follower's cursor, and for a backup, a restore, an export and an import. The feed is
/// built, and the storage suite's group of followers holds it.
///
/// Expected behavior:
/// - each of the ten answers `not_built`.
#[test]
fn the_reads_the_courier_a_saved_cursor_and_the_operator_that_are_not_built_answer_so() {
    let store = opened("unbuilt");
    let (a, follower, lock) = (
        space(),
        Name("follower".to_owned()),
        Name("lock".to_owned()),
    );
    let prefix = Region::Prefix {
        space: space(),
        role: lock.clone(),
        prefix: Name("x".to_owned()),
    };
    let interval = Region::Interval {
        space: space(),
        role: lock,
        within: Name("slot".to_owned()),
        from: 0,
        to: 12,
    };

    let reads = [
        drive(store.read(&a, By::Region(prefix))).err(),
        drive(store.read(&a, By::Region(interval))).err(),
        drive(store.read(&a, By::Due(Time(5)))).err(),
        drive(store.due(Time(5), 10)).err(),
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

/// A feed from a cursor past what SQLite's integer holds is too old.
///
/// Scenario: a store in memory holds one step, at (1, 1); its feed is asked from the empty
/// cursor, and from cursors whose revision, or whose generation, is 2^63, which no entry can be
/// at, so they name no entry the space holds.
///
/// Expected behavior:
/// - from the empty cursor, the feed gives the one entry;
/// - from each cursor past the integer, the feed answers that the cursor is too old.
#[test]
fn a_feed_from_a_cursor_past_what_sqlite_s_integer_holds_is_too_old() {
    let store = opened("feed past");
    drive(store.commit(one(at(0, 0), at(1, 1), 1, "x"))).unwrap();

    let whole = drive(store.feed(&space(), at(0, 0), 10)).unwrap();
    let past =
        [at(1, 1 << 63), at(1 << 63, 1)].map(|cursor| drive(store.feed(&space(), cursor, 10)));

    assert!(
        matches!(&whole, store::Feed::Entries(fed) if fed.len() == 1),
        "{whole:?}"
    );
    assert_eq!(past, [Ok(store::Feed::TooOld), Ok(store::Feed::TooOld)]);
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

/// A read over a window that names a time past what SQLite's integer holds is too large.
///
/// Scenario: a store in memory read for one group of a measure at 2^63, over a rolling window of
/// that length, and over a fixed window from it and to it, each read otherwise at the time 10;
/// and once at 2^63 - 1, over a rolling window of 2^63 - 1.
///
/// Expected behavior:
/// - each of the four past the integer answers `too_large`;
/// - the one just below it sums to 0, at the head of a space with no entry.
#[test]
fn a_read_over_a_window_that_names_a_time_past_what_sqlite_s_integer_holds_is_too_large() {
    let store = opened("sums past");
    let past = Time(u64::try_from(i64::MAX).unwrap() + 1);
    let largest = Time(past.0 - 1);
    let sends = Measure {
        name: Name("sends".to_owned()),
    };
    let group = [Grouped::About(None)];
    let read = |window: Window, now: Time| drive(store.sum(&space(), &sends, &group, window, now));

    let refused = [
        read(Window::Rolling(Time(5)), past).err(),
        read(Window::Rolling(past), Time(10)).err(),
        read(
            Window::Fixed {
                from: past,
                to: Time(20),
            },
            Time(10),
        )
        .err(),
        read(
            Window::Fixed {
                from: Time(0),
                to: past,
            },
            Time(10),
        )
        .err(),
    ];
    let below = read(Window::Rolling(largest), largest).unwrap();

    assert_eq!(refused, [Some(Error::TooLarge); 4]);
    assert_eq!((below.head, below.sum), (at(0, 0), 0));
}
