// SPDX-License-Identifier: Apache-2.0
//! The index by overlap of regions without a store: the row each region writes, the tree an
//! interval is kept in, and SQLite's plan of each statement.

use kernel::shape::ledger::{Name, Space};
use kernel::shape::seats::{Region, Seat};
use rusqlite::Connection;
use rusqlite::types::Value;
use store::Error;

use super::{
    ALL, CLEARED, Cover, EVERY, FACT, FORKED, INTERVALS_FROM, INTERVALS_OF, PREFIX, PREFIXES_FROM,
    PREFIXES_NUMBERED, REACHING, SEAT, SEATS_FROM, SEATS_NUMBERED, STARTING, cover, fork, path,
};
use crate::followers::CURSOR;
use crate::schema;

/// The least number SQLite's integer does not hold: 2^63.
const PAST: u64 = 1 << 63;

/// Returns a name.
fn name(text: &str) -> Name {
    Name(text.to_owned())
}

/// Returns the seat of the role `room` in space `a` at a point.
fn seat(point: &str) -> Region {
    Region::Seat(Seat {
        space: Space(name("a")),
        role: name("room"),
        point: name(point),
    })
}

/// Returns the seats of the role `room` in space `a` under a prefix.
fn prefix(text: &str) -> Region {
    Region::Prefix {
        space: Space(name("a")),
        role: name("room"),
        prefix: name(text),
    }
}

/// Returns the points of the type `slot` of the role `room` in space `a` in a range.
fn slots(from: u64, to: u64) -> Region {
    Region::Interval {
        space: Space(name("a")),
        role: name("room"),
        within: name("slot"),
        from,
        to,
    }
}

/// Returns the type and number a seat's row keeps, or what its row answered.
fn seat_number(point: &str) -> Result<Option<(String, i64)>, String> {
    match cover(&seat(point)) {
        Ok(Some(Cover::Seat { numbered, .. })) => Ok(numbered),
        other => Err(format!("{other:?}")),
    }
}

/// A seat's and a prefix's row keep the number the kernel reads their text as, and none for a
/// text it reads none in, or one past 2^63.
///
/// Scenario: seats of the role `room` in space `a` at points of the type `slot` and of others:
/// a number, one with a leading zero, one with a sign, an empty one, one in another base, the
/// largest SQLite's integer holds and the one after it, a point with no `/`, and a number under
/// a type with a `/` of its own; and prefixes at a number and at a text under a number (§3.1).
///
/// Expected behavior:
/// - `slot/12` keeps `slot` and 12, `slot/0` keeps 0, and `slot/9223372036854775807` keeps
///   2^63 - 1;
/// - `slot/012`, `slot/+12`, `slot/`, `slot/0xc`, `slot/9223372036854775808` and `slot` keep
///   none;
/// - `r/2/7` keeps `r/2` and 7;
/// - every seat is kept at its point under the role `1:a4:room`;
/// - the prefix `slot/3` keeps `slot` and 3, and the prefix `slot/3/w` none.
#[test]
fn a_seat_s_and_a_prefix_s_row_keep_the_number_the_kernel_reads_their_text_as() {
    let numbered = |within: &str, at: i64| Ok(Some((within.to_owned(), at)));

    let kept = [
        "slot/12",
        "slot/0",
        "slot/9223372036854775807",
        "slot/012",
        "slot/+12",
        "slot/",
        "slot/0xc",
        "slot/9223372036854775808",
        "slot",
        "r/2/7",
    ]
    .map(seat_number);
    let row = cover(&seat("x/y"));
    let prefixes = [cover(&prefix("slot/3")), cover(&prefix("slot/3/w"))];

    assert_eq!(
        kept,
        [
            numbered("slot", 12),
            numbered("slot", 0),
            numbered("slot", i64::MAX),
            Ok(None),
            Ok(None),
            Ok(None),
            Ok(None),
            Ok(None),
            Ok(None),
            numbered("r/2", 7),
        ]
    );
    assert_eq!(
        row,
        Ok(Some(Cover::Seat {
            role: "1:a4:room".to_owned(),
            point: "x/y".to_owned(),
            numbered: None,
        }))
    );
    assert_eq!(
        prefixes,
        [
            Ok(Some(Cover::Prefix {
                role: "1:a4:room".to_owned(),
                prefix: "slot/3".to_owned(),
                numbered: Some(("slot".to_owned(), 3)),
            })),
            Ok(Some(Cover::Prefix {
                role: "1:a4:room".to_owned(),
                prefix: "slot/3/w".to_owned(),
                numbered: None,
            })),
        ]
    );
}

/// An interval's row keeps its first and last numbers and its fork, an empty one writes none, and
/// one past 2^63 is too large.
///
/// Scenario: intervals of the type `slot`: from 3 up to 8; from 5 up to 5 and from 6 up to 5;
/// from 0 up to 2^63 - 1; from 0 up to 2^63; and from 2^63 up to 2^63 + 1; and every seat of the
/// role (§3.1).
///
/// Expected behavior:
/// - from 3 up to 8 is kept with first 3, last 7 and fork 4;
/// - the two that hold no seat write none;
/// - from 0 up to 2^63 - 1 is kept with first 0, last 2^63 - 2 and fork 0;
/// - the two that name 2^63 answer `too_large`;
/// - every seat is kept by its role alone.
#[test]
fn an_interval_s_row_keeps_its_first_and_last_numbers_and_its_fork() {
    let room = || "1:a4:room".to_owned();
    let slot = |first, last, fork| {
        Ok(Some(Cover::Interval {
            role: room(),
            within: "slot".to_owned(),
            fork,
            first,
            last,
        }))
    };

    let rows = [
        cover(&slots(3, 8)),
        cover(&slots(5, 5)),
        cover(&slots(6, 5)),
        cover(&slots(0, PAST - 1)),
        cover(&slots(0, PAST)),
        cover(&slots(PAST, PAST + 1)),
    ];
    let every = cover(&Region::All {
        space: Space(name("a")),
        role: name("room"),
    });

    assert_eq!(
        rows,
        [
            slot(3, 7, 4),
            Ok(None),
            Ok(None),
            slot(0, i64::MAX - 1, 0),
            Err(Error::TooLarge),
            Err(Error::TooLarge),
        ]
    );
    assert_eq!(every, Ok(Some(Cover::Every { role: room() })));
}

/// Returns the number of trailing zero bits of a node, 63 for 0, the top of the tree.
fn level(node: i64) -> u32 {
    if node == 0 { 63 } else { node.trailing_zeros() }
}

/// An interval forks at the number within it with the most trailing zero bits, which is above or
/// at each number it holds.
///
/// Scenario: every interval from `low` to `high` within 0 to 70, and intervals at the edges of the
/// tree: around its root 2^62, at the last two numbers below 2^63, from 0 and from 1 to the
/// largest, and around a power of two.
///
/// Expected behavior:
/// - each fork is within its interval, and no number of the interval has more trailing zero bits;
/// - each number the interval holds is its fork or has its fork on its path;
/// - the edges fork at 2^62, 2^63 - 2, 0, 2^62, 8, 8 and 8.
#[test]
fn an_interval_forks_at_its_highest_node_which_is_on_the_path_of_each_number_it_holds() {
    for low in 0..=70_i64 {
        for high in low..=70 {
            let at = fork(low, high);
            assert!(low <= at && at <= high, "{low} to {high}: {at}");
            assert!(
                (low..=high).all(|each| level(each) <= level(at)),
                "{low} to {high}"
            );
            for each in low..=high {
                assert!(
                    at == each || path(each).contains(&at),
                    "{low} to {high}: {each}"
                );
            }
        }
    }
    let root = 1_i64 << 62;
    let edges = [
        fork(root - 1, root + 1),
        fork(i64::MAX - 1, i64::MAX),
        fork(0, i64::MAX),
        fork(1, i64::MAX),
        fork(7, 8),
        fork(8, 9),
        fork(8, 8),
    ];

    assert_eq!(edges, [root, i64::MAX - 1, 0, root, 8, 8, 8]);
}

/// Returns how a read of the numbers from `low` to `high` reaches an interval from `first` to
/// `last`: at its fork between them, or at its fork on the path above `low` and left of it, or on
/// the path above `high` and right of it; none where it does not.
fn reach(first: i64, last: i64, (low, high): (i64, i64)) -> Option<(&'static str, i64)> {
    let at = fork(first, last);
    if low <= at && at <= high {
        Some(("between", at))
    } else if at < low && path(low).contains(&at) && last >= low {
        Some(("left", at))
    } else if at > high && path(high).contains(&at) && first <= high {
        Some(("right", at))
    } else {
        None
    }
}

/// Each way a read reaches an interval of the tree is taken by an interval of the storage suite's
/// fixed set.
///
/// Scenario: the intervals of the suite's clause on the read by region that reach a number each
/// way the tree allows, read by a seat of the set within them: `r1` from 0 up to 8, forked at
/// nought, read at 1; `r1` from 2^62 up to 2^63 - 1, forked at the root, read at 2^63 - 2; `r1`
/// from 2 up to 2^62 + 2, forked at the root, read at 3; and `r1` from 1 up to 3, read at 2,
/// which forks between. Nought is left of every other number and no number is left of it, so
/// no read reaches an interval at nought from the right.
///
/// Expected behavior:
/// - the first is reached from the left at nought;
/// - the second from the left at the root, 2^62;
/// - the third from the right at the root;
/// - the fourth between, at 2.
#[test]
fn each_way_a_read_reaches_an_interval_is_taken_by_an_interval_of_the_suite_s_fixed_set() {
    let root = 1_i64 << 62;
    let top = i64::MAX - 1;

    let reached = [
        reach(0, 7, (1, 1)),
        reach(root, top, (top, top)),
        reach(2, root + 1, (3, 3)),
        reach(1, 2, (2, 2)),
    ];

    assert_eq!(
        reached,
        [
            Some(("left", 0)),
            Some(("left", root)),
            Some(("right", root)),
            Some(("between", 2))
        ]
    );
}

/// The path to a number runs from 0 down each level to its parent, and holds no node it is not
/// under.
///
/// Scenario: the path to 0, to the root 2^62, to 6, to 1, and to the largest number, 2^63 - 1.
///
/// Expected behavior:
/// - 0 has none above it, and the root only 0;
/// - 6 has 0, then each power of two from 2^62 down to 8, then 4;
/// - 1 and 2^63 - 1 each have 63 nodes, ending at 2 and at 2^63 - 2.
#[test]
fn the_path_to_a_number_runs_from_0_down_each_level_to_its_parent() {
    let root = 1_i64 << 62;
    let mut six = vec![0];
    six.extend((3..=62).rev().map(|power| 1_i64 << power));
    six.push(4);

    let (one, largest) = (path(1), path(i64::MAX));

    assert_eq!((path(0), path(root)), (Vec::new(), vec![0]));
    assert_eq!(path(6), six);
    assert_eq!(
        (one.len(), one.last(), largest.len(), largest.last()),
        (63, Some(&2), 63, Some(&(i64::MAX - 1)))
    );
}

/// Returns SQLite's plan of a statement on a database with the store's schema, a line for each
/// step.
pub(crate) fn plan(connection: &Connection, query: &str) -> Vec<String> {
    let mut statement = connection
        .prepare(&format!("EXPLAIN QUERY PLAN {query}"))
        .unwrap();
    let keys = statement.parameter_count();
    statement
        .query_map(
            rusqlite::params_from_iter(std::iter::repeat_n(Value::Null, keys)),
            |row| row.get(3),
        )
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// Returns the table, the index and the columns a step of a plan searches by, in their order and
/// each once, from SQLite's words `SEARCH <table> USING [COVERING] INDEX <index> (<column>=? AND
/// …)` or `… USING PRIMARY KEY (…)`; none for a step that searches nothing.
pub(crate) fn searched(step: &str) -> Option<(String, String, Vec<String>)> {
    let rest = step.strip_prefix("SEARCH ")?;
    let (table, rest) = rest.split_once(" USING ")?;
    let rest = rest.strip_prefix("COVERING ").unwrap_or(rest);
    let (index, rest) = rest.split_once(" (")?;
    let index = index.strip_prefix("INDEX ").unwrap_or(index);
    let mut columns: Vec<String> = Vec::new();
    for term in rest.strip_suffix(')')?.split(" AND ") {
        let column = term.split(['=', '<', '>']).next()?.to_owned();
        if !columns.contains(&column) {
            columns.push(column);
        }
    }
    Some((table.to_owned(), index.to_owned(), columns))
}

/// Every statement of the index is a search by the index it is written for, on the columns it is
/// written for, and none scans.
///
/// Scenario: SQLite's plan of each statement that reads what a fact covers, finds a fact by its
/// id, clears a fact's rows, and reads a follower's cursor, on a database with the store's schema
/// made. What is held is the table, the index and the columns each step searches by, and that no
/// step scans; not the rest of the plan's words. The reads of the intervals of a type, and of a
/// type in a range of texts, are held by the test after this one.
///
/// Expected behavior:
/// - no step of any plan is a scan;
/// - each plan's one step searches its table on every column of the index that the statement
///   constrains, by the index it is written for: the role's every seat, a seat's point, a seat's
///   number, a prefix's text, a prefix's number, an interval's type and fork with its first or
///   its last number, or the primary key.
#[test]
fn every_statement_of_the_index_is_a_search_by_the_index_it_is_written_for() {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();
    let [seats, prefixes, intervals] = ALL;
    let [no_seat, no_prefix, no_interval, no_every] = CLEARED;
    let key = |table: &str, index: &str, columns: &[&str]| {
        let columns = columns.iter().map(|column| (*column).to_owned()).collect();
        Some((table.to_owned(), index.to_owned(), columns))
    };
    let role = ["space", "role"];
    let point = ["space", "role", "point"];
    let numbered = ["space", "role", "within", "number"];
    let text = ["space", "role", "prefix"];
    let forked = ["space", "role", "within", "fork"];
    let reaching = ["space", "role", "within", "fork", "last"];
    let starting = ["space", "role", "within", "fork", "first"];
    let fact = ["space", "fact"];
    let written = [
        (EVERY, key("cover_every", "cover_every_role", &role)),
        (SEAT, key("cover_seat", "cover_seat_point", &point)),
        (SEATS_FROM, key("cover_seat", "cover_seat_point", &point)),
        (
            SEATS_NUMBERED,
            key("cover_seat", "cover_seat_number", &numbered),
        ),
        (PREFIX, key("cover_prefix", "cover_prefix_prefix", &text)),
        (
            PREFIXES_FROM,
            key("cover_prefix", "cover_prefix_prefix", &text),
        ),
        (
            PREFIXES_NUMBERED,
            key("cover_prefix", "cover_prefix_number", &numbered),
        ),
        (
            REACHING,
            key("cover_interval", "cover_interval_last", &reaching),
        ),
        (
            STARTING,
            key("cover_interval", "cover_interval_first", &starting),
        ),
        (
            FORKED,
            key("cover_interval", "cover_interval_first", &forked),
        ),
        (seats, key("cover_seat", "cover_seat_point", &role)),
        (prefixes, key("cover_prefix", "cover_prefix_prefix", &role)),
        (
            intervals,
            key("cover_interval", "cover_interval_first", &role),
        ),
        (FACT, key("fact", "PRIMARY KEY", &["space", "id"])),
        (no_seat, key("cover_seat", "PRIMARY KEY", &fact)),
        (no_prefix, key("cover_prefix", "PRIMARY KEY", &fact)),
        (no_interval, key("cover_interval", "PRIMARY KEY", &fact)),
        (no_every, key("cover_every", "PRIMARY KEY", &fact)),
        (CURSOR, key("cursor", "PRIMARY KEY", &["space", "follower"])),
    ];

    for (query, due) in written {
        let steps = plan(&connection, query);
        let scans: Vec<&String> = steps
            .iter()
            .filter(|step| step.starts_with("SCAN"))
            .collect();
        let found: Vec<_> = steps.iter().map(|step| searched(step)).collect();
        assert_eq!(scans, Vec::<&String>::new(), "{query}");
        assert_eq!(found, [due], "{query}: {steps:?}");
    }
}

/// The reads of the intervals of a type, and of a type in a range of texts, search by either of
/// the two indexes of `cover_interval`, on its space, its role and its type.
///
/// Scenario: SQLite's plan of the two reads, on a database with the store's schema made. They
/// constrain only the columns that both of `cover_interval`'s indexes open with, so either index
/// is as good and SQLite may take either from one release to the next; what is held is that the
/// one it takes is one of the two, and the columns it searches by.
///
/// Expected behavior:
/// - each plan's one step searches `cover_interval` by one of its two indexes, on its space, its
///   role and its type.
#[test]
fn the_reads_of_an_interval_s_type_search_by_either_of_its_two_indexes() {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();
    let either = ["cover_interval_first", "cover_interval_last"];
    let within = ["space", "role", "within"].map(str::to_owned).to_vec();

    for query in [INTERVALS_OF, INTERVALS_FROM] {
        let steps = plan(&connection, query);
        let found: Vec<_> = steps
            .iter()
            .map(|step| {
                searched(step).map(|(table, index, columns)| {
                    (table, either.contains(&index.as_str()), columns)
                })
            })
            .collect();
        let due = Some(("cover_interval".to_owned(), true, within.clone()));
        assert_eq!(found, [due], "{query}: {steps:?}");
    }
}
