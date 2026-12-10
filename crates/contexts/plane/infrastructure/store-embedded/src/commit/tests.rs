// SPDX-License-Identifier: Apache-2.0
//! What a commit writes that no call of the port reads back yet: each entry's content, a fact's
//! rows by party and its due time, what a step adds to a measure and how far a seat's head has
//! advanced. Each is read from its table, so that a step that leaves one out is seen. And the two
//! points inside the commit: a fault after the check of the era, and what each point sees.

mod carried;

use kernel::shape::ledger::{
    Bookmark, Generation, Grouped, Id, Measure, Name, Revision, Space, Time,
};
use kernel::shape::parties::{Author, Party, Plane};
use kernel::shape::seats::Seat;
use kernel::shape::turn::{Item, Served};
use rusqlite::Connection;
use store::{Appended, Commit, Era, Error, Fact, Keys, Recorded, Step};

use super::{commit, committed};
use crate::schema;

/// The head of a space with no entry.
const EMPTY: Bookmark = Bookmark {
    generation: Generation(0),
    revision: Revision(0),
};

/// Returns the bookmark of generation 1 at a revision.
const fn at(revision: u64) -> Bookmark {
    Bookmark {
        generation: Generation(1),
        revision: Revision(revision),
    }
}

/// Returns the seat of the agent at `x` in space `a`.
fn seat() -> Seat {
    Seat {
        space: Space(Name("a".to_owned())),
        role: Name("agent".to_owned()),
        point: Name("x".to_owned()),
    }
}

/// Returns a step by the plane in space `a` on the head `on`, of one entry under `id` with the
/// content given, which moves the fact `f` onto the seat, adds 3 to the measure `cost` for it and
/// serves `f` to its head.
fn step(on: Bookmark, id: &str, content: &[u8]) -> Step {
    let party = Party::Seat(seat());
    Step {
        space: Space(Name("a".to_owned())),
        era: Era(0),
        expected: on,
        signals: Vec::new(),
        entries: vec![Recorded {
            at: at(on.revision.0 + 1),
            time: Time(1),
            author: Author::Plane(Plane),
            id: Id(id.to_owned()),
            written: id.as_bytes().to_vec(),
            content: content.to_vec(),
        }],
        facts: vec![Fact {
            id: Id("f".to_owned()),
            made: false,
            written: id.as_bytes().to_vec(),
            keys: Keys {
                parties: vec![party.clone()],
                ..Keys::default()
            },
        }],
        measures: vec![Appended {
            measure: Measure {
                name: Name("cost".to_owned()),
            },
            group: vec![Grouped::Party(party)],
            amount: 3,
        }],
        heads: vec![Served {
            seat: seat(),
            word: Item::Task,
            fact: Id("f".to_owned()),
        }],
        worked: None,
        turns: Vec::new(),
        values: Vec::new(),
    }
}

/// Returns every row a query of the store's tables finds, each as text.
fn table(connection: &Connection, query: &str) -> Vec<String> {
    let mut statement = connection.prepare(query).unwrap();
    statement
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// A step keeps its content, its rows by party, its measure and its seat's head in its commit.
///
/// Scenario: two steps of the plane on one fact, each of one entry with content, each naming the
/// fact's party, adding 3 to a measure for the seat and advancing the seat's head (§1.4, §4.6),
/// committed on a schema in memory and read from the tables, which no call of the port reads.
///
/// Expected behavior:
/// - both land, at revisions 1 and 2;
/// - each entry's content is kept apart, under its revision;
/// - the fact has one row by party, the seat's kept form;
/// - the measure has one row for each step, by its group's kept form, at its step's time;
/// - the seat's head has advanced twice.
#[test]
fn a_step_keeps_its_content_its_rows_by_party_its_measure_and_its_seat_s_head_in_its_commit() {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();

    let first = commit(&mut connection, &step(EMPTY, "one", b"first content"));
    let second = commit(&mut connection, &step(at(1), "two", b"second content"));

    assert_eq!(
        (first, second),
        (Ok(Commit::Landed(at(1))), Ok(Commit::Landed(at(2))))
    );
    assert_eq!(
        table(
            &connection,
            "SELECT revision || ' ' || CAST(content AS TEXT) FROM content ORDER BY revision"
        ),
        ["1 first content", "2 second content"]
    );
    assert_eq!(
        table(&connection, "SELECT fact || ' ' || party FROM fact_party"),
        ["f seat(1:a5:agent1:x)"]
    );
    assert_eq!(
        table(
            &connection,
            "SELECT revision || ' ' || measure || ' ' || grouped || ' ' || time || ' ' || amount
             FROM appended ORDER BY revision"
        ),
        [
            "1 cost 1*party(seat(1:a5:agent1:x)) 1 3",
            "2 cost 1*party(seat(1:a5:agent1:x)) 1 3"
        ]
    );
    assert_eq!(
        table(&connection, "SELECT seat || ' ' || advanced FROM seat_head"),
        ["1:a5:agent1:x 2"]
    );
}

/// A fact keeps the due time of its last state, and none once a step moves it with none.
///
/// Scenario: three steps of the plane on the fact `f`: the first makes it due at 9, the second
/// moves it due at 4, and the third moves it with no due time (§8.2), committed on a schema in
/// memory and read from the table of facts, since the read by due time is not built.
///
/// Expected behavior:
/// - each lands, at revisions 1, 2 and 3;
/// - after each, the fact's due time is 9, then 4, then none.
#[test]
fn a_fact_keeps_the_due_time_of_its_last_state_and_none_once_moved_with_none() {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();
    let due = |connection: &Connection| -> Option<i64> {
        connection
            .query_row("SELECT due FROM fact WHERE id = 'f'", [], |row| row.get(0))
            .unwrap()
    };
    let moved = |on: Bookmark, id: &str, due: Option<u64>| {
        let mut moved = step(on, id, b"");
        moved.facts[0].keys.due = due.map(Time);
        moved
    };

    let mut landed = Vec::new();
    let mut kept = Vec::new();
    for (on, id, when) in [
        (EMPTY, "one", Some(9)),
        (at(1), "two", Some(4)),
        (at(2), "three", None),
    ] {
        landed.push(commit(&mut connection, &moved(on, id, when)));
        kept.push(due(&connection));
    }

    assert_eq!(
        landed,
        [
            Ok(Commit::Landed(at(1))),
            Ok(Commit::Landed(at(2))),
            Ok(Commit::Landed(at(3)))
        ]
    );
    assert_eq!(kept, [Some(9), Some(4), None]);
}

/// A fact keeps the revision of the step that last moved it.
///
/// Scenario: three steps of the plane on a schema in memory: the first makes the fact `f`, the
/// second moves no fact, and the third moves `f` again (§1.2); read from the table of facts, since
/// no call of the port reads a fact's revision yet.
///
/// Expected behavior:
/// - each lands, at revisions 1, 2 and 3;
/// - after each, the fact's revision is 1, then 1, then 3.
#[test]
fn a_fact_keeps_the_revision_of_the_step_that_last_moved_it() {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();
    let revision = |connection: &Connection| -> i64 {
        connection
            .query_row("SELECT revision FROM fact WHERE id = 'f'", [], |row| {
                row.get(0)
            })
            .unwrap()
    };
    let mut still = step(at(1), "two", b"");
    still.facts.clear();

    let kept: Vec<_> = [step(EMPTY, "one", b""), still, step(at(2), "three", b"")]
        .iter()
        .map(|made| (commit(&mut connection, made), revision(&connection)))
        .collect();

    let landed = |revision| Ok(Commit::Landed(at(revision)));
    assert_eq!(kept, [(landed(1), 1), (landed(2), 1), (landed(3), 3)]);
}

/// What a step adds to a measure stands at the time of its last entry, under its last revision.
///
/// Scenario: a step of the plane of two entries, at the times 3 and 5, that adds 3 to a measure
/// for the seat, committed on a schema in memory and read from the table of what steps append
/// (§1.4): the kernel stamps an appended amount with the time of its step's last entry.
///
/// Expected behavior:
/// - it lands at revision 2;
/// - its amount is kept once, under revision 2 and at the time 5.
#[test]
fn what_a_step_adds_to_a_measure_stands_at_the_time_of_its_last_entry() {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();
    let mut two = step(EMPTY, "one", b"");
    two.entries[0].time = Time(3);
    let mut later = step(at(1), "two", b"").entries;
    later[0].time = Time(5);
    two.entries.append(&mut later);

    let landed = commit(&mut connection, &two);

    assert_eq!(landed, Ok(Commit::Landed(at(2))));
    assert_eq!(
        table(
            &connection,
            "SELECT revision || ' ' || time || ' ' || amount FROM appended"
        ),
        ["2 5 3"]
    );
}

/// A fault inside the commit after the check of the era writes nothing, and the step lands after.
///
/// Scenario: on a schema in memory, a fault is injected at the point inside the commit, after the
/// check of the era: once into a step of the plane on the empty head, after it has written a row
/// of the space's head in the commit's transaction; once into a step of another era; and once
/// into a step on a moved head. Then the first step is committed with no fault (§9, clause 2).
///
/// Expected behavior:
/// - the faulted step answers `unavailable`, and no entry, content or head is kept;
/// - the step of another era answers `stale_era`, and the fault is never reached;
/// - the step on a moved head reaches the fault, and answers `unavailable`;
/// - the step committed after lands at revision 1.
#[test]
fn a_fault_inside_the_commit_after_the_check_of_the_era_writes_nothing() {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();
    let mut stale = step(EMPTY, "one", b"content");
    stale.era = Era(1);
    let mut reached = Vec::new();

    let faulted = committed(
        &mut connection,
        &step(EMPTY, "one", b"content"),
        |inside| {
            inside
                .execute(
                    "INSERT INTO head (space, generation, revision, time) VALUES ('a', 1, 9, 1)",
                    [],
                )
                .unwrap();
            Err(Error::Unavailable)
        },
        |_| Ok(()),
    );
    let kept = table(
        &connection,
        "SELECT 'entry' FROM entry UNION ALL SELECT 'content' FROM content
         UNION ALL SELECT 'head' FROM head",
    );
    let stale = committed(
        &mut connection,
        &stale,
        |_| {
            reached.push("stale");
            Err(Error::Unavailable)
        },
        |_| Ok(()),
    );
    let moved = committed(
        &mut connection,
        &step(at(4), "one", b""),
        |_| {
            reached.push("moved");
            Err(Error::Unavailable)
        },
        |_| Ok(()),
    );
    let after = commit(&mut connection, &step(EMPTY, "one", b"content"));

    assert_eq!(
        (faulted, kept),
        (Err(Error::Unavailable), Vec::<String>::new())
    );
    assert_eq!(stale, Err(Error::StaleEra));
    assert_eq!((moved, reached), (Err(Error::Unavailable), vec!["moved"]));
    assert_eq!(after, Ok(Commit::Landed(at(1))));
}

/// The first point of a commit sees nothing of its step, and the second its rows with the head
/// not moved.
///
/// Scenario: on a schema in memory, a step of the plane lands on the empty head; a second, on its
/// head, is committed with both points inside the commit reading, in the commit's transaction,
/// the ids of the entries and the revision of the space's head (§9, clause 2).
///
/// Expected behavior:
/// - at the point after the check of the era, the entries are the first step's alone and the
///   head stands at revision 1;
/// - at the point after the step's rows, the entries are both steps' and the head still stands
///   at revision 1;
/// - the second step then lands at revision 2.
#[test]
fn the_first_point_of_a_commit_sees_nothing_of_its_step_and_the_second_its_rows_before_the_head() {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();
    commit(&mut connection, &step(EMPTY, "one", b"")).unwrap();
    let seen = |open: &Connection| {
        [
            table(open, "SELECT id FROM entry ORDER BY revision"),
            table(open, "SELECT CAST(revision AS TEXT) FROM head"),
        ]
    };
    let (mut inside, mut written) = (Vec::new(), Vec::new());

    let landed = committed(
        &mut connection,
        &step(at(1), "two", b""),
        |open| {
            inside.extend(seen(open));
            Ok(())
        },
        |open| {
            written.extend(seen(open));
            Ok(())
        },
    );

    assert_eq!(inside, [vec!["one"], vec!["1"]]);
    assert_eq!(written, [vec!["one", "two"], vec!["1"]]);
    assert_eq!(landed, Ok(Commit::Landed(at(2))));
}
