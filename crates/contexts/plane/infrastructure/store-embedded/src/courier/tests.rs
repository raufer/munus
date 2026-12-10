// SPDX-License-Identifier: Apache-2.0
//! The due list without the storage suite: SQLite's plan of each of its statements, and a keep
//! whose move of a due time fails, which keeps nothing.

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Revision, Signal, Space, Time};
use kernel::shape::parties::{Author, Plane};
use rusqlite::Connection;
use store::{Beside, Commit, Courier, Due, Era, Error, Fact, Kept, Keys, Ledger, Recorded, Step};

use super::{DUE, DUE_AFTER, DUE_IN_SPACE, MOVED, MOVES};
use crate::cover::tests::{plan, searched};
use crate::{Clock, Memory, schema};

/// A clock that always reads 1.
pub(crate) struct Still;

impl Clock for Still {
    fn now(&self) -> Time {
        Time(1)
    }
}

/// Returns what a call of the store answers, polled until it does: every call answers at its
/// first poll.
pub(crate) fn answered<T>(call: impl Future<Output = T>) -> T {
    let mut call = pin!(call);
    loop {
        if let Poll::Ready(answer) = call.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            return answer;
        }
    }
}

/// Returns the space `a`.
pub(crate) fn space() -> Space {
    Space(Name("a".to_owned()))
}

/// Returns the bookmark of generation 1 at revision 1.
const fn first() -> Bookmark {
    Bookmark {
        generation: Generation(1),
        revision: Revision(1),
    }
}

/// Every statement of the due list is a search by the index it is written for, and none scans or
/// sorts.
///
/// Scenario: SQLite's plan of the read of what falls due in every space, of the read by due time
/// in one space, of the move of a fact's due time by a signal, and of the check that the fact has
/// moved since the signal was decided, on a database with the store's schema made. What is held is the table, the index and the columns each step searches by, the
/// step that reads the entry of a fact's last move, and that no step scans or sorts in a temporary
/// b-tree.
///
/// Expected behavior:
/// - no step of any plan is a scan, and none sorts in a temporary b-tree;
/// - what falls due in every space is one search of `fact_due` on `due`, the index covering it;
/// - what falls due after an item is one search of the same index on the due time, the space and
///   the id together, its key, and on `due`, in the index's own order, with no sort;
/// - the read by due time is one search of `fact_space_due` on `space` and `due`;
/// - the move is a search of `fact` by its primary key on `space` and `id`, then a subquery that
///   searches `entry` by its primary key on `space` and `revision` for the bookmark it was decided
///   at, then a correlated subquery that searches `entry` the same way for the fact's last move;
/// - the check is a search of `fact` by its primary key, then the correlated subquery for the
///   fact's last move, then the subquery for the bookmark it was decided at, each by `entry`'s.
#[test]
fn every_statement_of_the_due_list_is_a_search_by_the_index_it_is_written_for() {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();
    let key = |table: &str, index: &str, columns: &[&str]| {
        let searching: Vec<String> = columns.iter().map(ToString::to_string).collect();
        Some((table.to_owned(), index.to_owned(), searching))
    };
    let written = [
        (DUE, vec![key("fact", "fact_due", &["due"])]),
        (
            DUE_AFTER,
            vec![key("fact", "fact_due", &["(due,space,id)", "due"])],
        ),
        (
            DUE_IN_SPACE,
            vec![key("fact", "fact_space_due", &["space", "due"])],
        ),
        (
            MOVES,
            vec![
                key("fact", "PRIMARY KEY", &["space", "id"]),
                None,
                key("entry", "PRIMARY KEY", &["space", "revision"]),
                None,
                key("entry", "PRIMARY KEY", &["space", "revision"]),
            ],
        ),
        (
            MOVED,
            vec![
                key("fact", "PRIMARY KEY", &["space", "id"]),
                None,
                key("entry", "PRIMARY KEY", &["space", "revision"]),
                None,
                key("entry", "PRIMARY KEY", &["space", "revision"]),
            ],
        ),
    ];

    for (query, due) in written {
        let steps = plan(&connection, query);
        let wasted: Vec<&String> = steps
            .iter()
            .filter(|step| step.starts_with("SCAN") || step.contains("TEMP B-TREE"))
            .collect();
        let found: Vec<_> = steps.iter().map(|step| searched(step)).collect();
        assert_eq!(wasted, Vec::<&String>::new(), "{query}");
        assert_eq!(found, due, "{query}: {steps:?}");
    }
    let covering = [plan(&connection, DUE), plan(&connection, DUE_AFTER)];
    assert_eq!(
        covering,
        [
            ["SEARCH fact USING COVERING INDEX fact_due (due<?)"],
            ["SEARCH fact USING COVERING INDEX fact_due ((due,space,id)>(?,?,?) AND due<?)"]
        ]
    );
    let moves = plan(&connection, MOVES);
    assert_eq!(
        (moves[1].as_str(), moves[3].as_str()),
        ("SCALAR SUBQUERY 2", "CORRELATED SCALAR SUBQUERY 1")
    );
}

/// Returns the step in `a` at era 0 of one entry of the plane at (1, 1), on the empty head, which
/// makes the facts given.
fn made(facts: Vec<Fact>) -> Step {
    Step {
        space: space(),
        era: Era(0),
        expected: Bookmark {
            generation: Generation(0),
            revision: Revision(0),
        },
        signals: Vec::new(),
        entries: vec![Recorded {
            at: first(),
            time: Time(1),
            author: Author::Plane(Plane),
            id: Id("made".to_owned()),
            written: b"made".to_vec(),
            content: Vec::new(),
        }],
        facts,
        values: Vec::new(),
        measures: Vec::new(),
        heads: Vec::new(),
        worked: None,
        turns: Vec::new(),
    }
}

/// A keep whose move of a due time fails keeps no value, since the two are one transaction.
///
/// Scenario: a store in memory holds a fact due at 10, made by a step at (1, 1), and a heartbeat
/// about it whose value states no due time. The handle's connection is given a temporary trigger
/// that refuses any change of a fact's due time, and a heartbeat stating 20, decided at (1, 1), is
/// kept; then the trigger is dropped and the same heartbeat is kept again.
///
/// Expected behavior:
/// - the keep with the trigger answers `unavailable`;
/// - after it, the heartbeat's last value is still the first, and the fact is still due at 10;
/// - once the trigger is dropped, the keep lands: the value is the new one and the fact is due at
///   20.
#[test]
fn a_keep_whose_move_of_a_due_time_fails_keeps_no_value() {
    let place = Memory::new("a keep whose move fails", Still).unwrap();
    let store = place.open().unwrap();
    let (s, f) = (space(), Id("f".to_owned()));
    let step = made(vec![Fact {
        id: f.clone(),
        written: b"f".to_vec(),
        keys: Keys {
            due: Some(Time(10)),
            ..Keys::default()
        },
    }]);
    assert_eq!(answered(store.commit(step)), Ok(Commit::Landed(first())));
    let value = |at: u64, due: Option<u64>| Kept {
        at: Time(at),
        value: b"beat".to_vec(),
        due: due.map(Time),
    };
    let beat = Signal::Heartbeat;
    answered(store.keep(&s, beat, &f, value(5, None), first())).unwrap();
    let due_at = |at: u64| {
        vec![Due {
            space: space(),
            about: f.clone(),
            at: Time(at),
        }]
    };
    store
        .connection()
        .execute_batch(
            "CREATE TEMP TRIGGER held BEFORE UPDATE OF due ON fact
                 BEGIN SELECT RAISE(ABORT, 'held'); END;",
        )
        .unwrap();

    let refused = answered(store.keep(&s, beat, &f, value(6, Some(20)), first()));
    let kept = answered(store.signal(&s, beat, &f));
    let listed = answered(store.due(Time(100), None, 10));
    store
        .connection()
        .execute_batch("DROP TRIGGER held;")
        .unwrap();
    let landed = answered(store.keep(&s, beat, &f, value(6, Some(20)), first()));

    assert_eq!(refused, Err(Error::Unavailable));
    assert_eq!((kept, listed), (Ok(Some(value(5, None))), Ok(due_at(10))));
    assert_eq!(landed, Ok(()));
    assert_eq!(
        (
            answered(store.signal(&s, beat, &f)),
            answered(store.due(Time(100), None, 10))
        ),
        (Ok(Some(value(6, Some(20)))), Ok(due_at(20)))
    );
}

/// What is due, asked with the largest limit a machine has, gives every item.
///
/// Scenario: a store in memory holds three facts of one step, due at 30, 10 and 20, and the due
/// list is asked by 100 with `usize::MAX` as its limit, past what SQLite's integer holds, which
/// the store reads as that integer's largest.
///
/// Expected behavior:
/// - it gives the three items, the earliest first.
#[test]
fn what_is_due_asked_with_the_largest_limit_a_machine_has_gives_every_item() {
    let place = Memory::new("the largest limit", Still).unwrap();
    let store = place.open().unwrap();
    let fact = |id: &str, due: u64| Fact {
        id: Id(id.to_owned()),
        written: id.as_bytes().to_vec(),
        keys: Keys {
            due: Some(Time(due)),
            ..Keys::default()
        },
    };
    let step = made(vec![fact("f3", 30), fact("f1", 10), fact("f2", 20)]);
    assert_eq!(answered(store.commit(step)), Ok(Commit::Landed(first())));
    let item = |id: &str, at: u64| Due {
        space: space(),
        about: Id(id.to_owned()),
        at: Time(at),
    };

    let listed = answered(store.due(Time(100), None, usize::MAX));

    assert_eq!(
        listed,
        Ok(vec![item("f1", 10), item("f2", 20), item("f3", 30)])
    );
}
