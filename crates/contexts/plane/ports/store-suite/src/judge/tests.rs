// SPDX-License-Identifier: Apache-2.0
//! The judgments, over answers built by hand: each holds what a right store answers, and finds
//! each answer a wrong store could give.

use kernel::shape::ledger::{Bookmark, Id, Signal, Time};
use store::{Commit, Era, Error, Moved, Read, Recorded, Row};

use super::{
    chained, entry_seen_whole, equal, head, landed, moved_head, moved_signals, never_back,
    one_landed, one_revision, refused, rows, step_whole,
};
use crate::fixture::{EMPTY, at, author, entry, head_after, linked};

/// Returns a read at a head, of rows of an id and the bytes given.
fn read_of(at: Bookmark, found: &[(&str, &[u8])]) -> Read {
    Read {
        era: Era(0),
        head: at,
        rows: found
            .iter()
            .map(|(id, written)| Row {
                id: Id((*id).to_owned()),
                written: written.to_vec(),
            })
            .collect(),
    }
}

/// A commit is judged by its whole answer.
///
/// Scenario: what a store answers to a commit, a landing at a head, the head moved, signals
/// changed or a refusal, each held against what was due, and against an answer of another kind
/// or at another head.
///
/// Expected behavior:
/// - each answer due is held;
/// - a landing at another head, the head moved where a landing was due, other signals and
///   another refusal are each found;
/// - what is found says what the commit answered and what was due.
#[test]
fn a_commit_is_judged_by_its_whole_answer() {
    let heartbeat = vec![(Signal::Heartbeat, Id("t1".to_owned()))];

    let held = [
        landed(&Ok(Commit::Landed(at(1, 2))), at(1, 2)),
        moved_head(&Ok(Commit::Moved(Moved::Head { now: at(1, 3) })), at(1, 3)),
        moved_signals(
            &Ok(Commit::Moved(Moved::Signal {
                changed: heartbeat.clone(),
            })),
            heartbeat.clone(),
        ),
        refused(&Err(Error::NotNext), Error::NotNext),
    ];
    let found = [
        landed(&Ok(Commit::Landed(at(1, 3))), at(1, 2)),
        landed(&Ok(Commit::Moved(Moved::Head { now: at(1, 2) })), at(1, 2)),
        moved_signals(
            &Ok(Commit::Moved(Moved::Signal {
                changed: Vec::new(),
            })),
            heartbeat,
        ),
        refused(&Err(Error::TimeBehind), Error::NotNext),
    ];

    assert_eq!(held, [Ok(()), Ok(()), Ok(()), Ok(())]);
    assert!(found.iter().all(Result::is_err), "{found:?}");
    assert_eq!(
        found[0],
        Err("the commit answered `Landed` at (1, 3), where `Landed` at (1, 2) was due".to_owned())
    );
    assert_eq!(
        found[3],
        Err("the commit answered `time_behind`, where `not_next` was due".to_owned())
    );
}

/// Rows are judged whole, each once, in any order.
///
/// Scenario: a read that found two rows, held against the same two in the other order, against
/// one of them alone, against the two and one of them again, and against the two with other bytes
/// for one.
///
/// Expected behavior:
/// - the same rows in another order are held;
/// - a row missing, a row more and a row with other bytes are each found.
#[test]
fn rows_are_judged_whole_each_once_in_any_order() {
    let found = read_of(at(1, 1), &[("a", b"1"), ("b", b"2")]);

    let other_order = rows(&found, &[("b", b"2"), ("a", b"1")]);
    let wrong = [
        rows(&found, &[("a", b"1")]),
        rows(&found, &[("a", b"1"), ("b", b"2"), ("a", b"1")]),
        rows(&found, &[("a", b"1"), ("b", b"3")]),
    ];

    assert_eq!(other_order, Ok(()));
    assert!(wrong.iter().all(Result::is_err), "{wrong:?}");
}

/// A read is judged at the head it gives.
///
/// Scenario: a read at the head of revision 2, held against that head, and against the head of
/// revision 3 and of another generation.
///
/// Expected behavior:
/// - its own head is held;
/// - the other two are each found, and what is found names both heads.
#[test]
fn a_read_is_judged_at_the_head_it_gives() {
    let found = read_of(at(1, 2), &[]);

    let own = head(&found, at(1, 2));
    let later = head(&found, at(1, 3));
    let other = head(&found, at(2, 2));

    assert_eq!(own, Ok(()));
    assert_eq!(
        later,
        Err("a read gave the head at (1, 2), where (1, 3) was due".to_owned())
    );
    assert_eq!(
        other,
        Err("a read gave the head at (1, 2), where (2, 2) was due".to_owned())
    );
}

/// Of writers that raced on one head, exactly one lands and each other is told where.
///
/// Scenario: four answers to commits made at once on the head of revision 2: one landing at
/// revision 3 and three told the head moved there; then two landings; a loser that was not
/// answered; a loser told of another head; and none landed.
///
/// Expected behavior:
/// - the first is held, and gives the head of revision 3;
/// - each of the others is found.
#[test]
fn of_racing_writers_exactly_one_lands_and_each_other_is_told_where() {
    let expected = at(1, 2);
    let won = Ok(Commit::Landed(at(1, 3)));
    let lost = Ok(Commit::Moved(Moved::Head { now: at(1, 3) }));
    let elsewhere = Ok(Commit::Moved(Moved::Head { now: at(1, 4) }));

    let right = one_landed(
        &[lost.clone(), won.clone(), lost.clone(), lost.clone()],
        expected,
    );
    let wrong = [
        one_landed(
            &[won.clone(), won.clone(), lost.clone(), lost.clone()],
            expected,
        ),
        one_landed(
            &[
                won.clone(),
                Err(Error::Unavailable),
                lost.clone(),
                lost.clone(),
            ],
            expected,
        ),
        one_landed(&[won, elsewhere, lost.clone(), lost.clone()], expected),
        one_landed(&[lost.clone(), lost.clone(), lost.clone(), lost], expected),
    ];

    assert_eq!(right, Ok(at(1, 3)));
    assert!(wrong.iter().all(Result::is_err), "{wrong:?}");
}

/// A whole step is seen with its facts at its end.
///
/// Scenario: reads of the workload's two facts, `steps` and `size`: none at the empty head; step
/// 3 with its size, 4, at the end of step 3; the same facts at a revision inside step 3; step 3
/// with a size that is not its own; `steps` alone; and no fact at a head past the empty one.
///
/// Expected behavior:
/// - the first gives step 0 and the second step 3;
/// - each of the others is found.
#[test]
fn a_whole_step_is_seen_with_its_facts_at_its_end() {
    let three = head_after(3);
    let inside = at(1, three.revision.0 - 1);

    let none = step_whole(&read_of(EMPTY, &[]));
    let whole = step_whole(&read_of(three, &[("steps", b"3"), ("size", b"4")]));
    let wrong = [
        step_whole(&read_of(inside, &[("steps", b"3"), ("size", b"4")])),
        step_whole(&read_of(three, &[("steps", b"3"), ("size", b"2")])),
        step_whole(&read_of(three, &[("steps", b"3")])),
        step_whole(&read_of(three, &[])),
    ];

    assert_eq!(none, Ok(0));
    assert_eq!(whole, Ok(3));
    assert!(wrong.iter().all(Result::is_err), "{wrong:?}");
}

/// An entry is seen only once its step has ended.
///
/// Scenario: reads by the id of the first entry of workload step 3, which runs from revision 6
/// to revision 9: found at the end of step 3 and later, not found at the end of step 2, found
/// inside step 3, and not found inside it.
///
/// Expected behavior:
/// - found at the end and later, and not found before, are held;
/// - found and not found inside the step are each found.
#[test]
fn an_entry_is_seen_only_once_its_step_has_ended() {
    let entry_of: &[(&str, &[u8])] = &[("s3e0", b"s3e0")];

    let held = [
        entry_seen_whole(&read_of(at(1, 9), entry_of), 3),
        entry_seen_whole(&read_of(at(1, 12), entry_of), 3),
        entry_seen_whole(&read_of(at(1, 5), &[]), 3),
    ];
    let found = [
        entry_seen_whole(&read_of(at(1, 7), entry_of), 3),
        entry_seen_whole(&read_of(at(1, 6), &[]), 3),
    ];

    assert_eq!(held, [Ok(()), Ok(()), Ok(())]);
    assert!(found.iter().all(Result::is_err), "{found:?}");
}

/// One read is judged at one revision.
///
/// Scenario: reads of three facts that each step moves together to its number: none at the empty
/// head; all three at 4 at the head of revision 4; two at 4 and one at 3; two rows of three; and
/// all three at 4 at the head of revision 5.
///
/// Expected behavior:
/// - the first gives step 0 and the second step 4;
/// - each of the others is found.
#[test]
fn one_read_is_judged_at_one_revision() {
    let four: &[(&str, &[u8])] = &[("f0", b"4"), ("f1", b"4"), ("f2", b"4")];

    let none = one_revision(&read_of(EMPTY, &[]), 3);
    let whole = one_revision(&read_of(at(1, 4), four), 3);
    let wrong = [
        one_revision(
            &read_of(at(1, 4), &[("f0", b"4"), ("f1", b"3"), ("f2", b"4")]),
            3,
        ),
        one_revision(&read_of(at(1, 4), &[("f0", b"4"), ("f1", b"4")]), 3),
        one_revision(&read_of(at(1, 5), four), 3),
    ];

    assert_eq!(none, Ok(0));
    assert_eq!(whole, Ok(4));
    assert!(wrong.iter().all(Result::is_err), "{wrong:?}");
}

/// A chain is whole only as it was committed, in its order.
///
/// Scenario: a chain of four entries, each naming the one before it, read back as committed;
/// then with the bytes of one changed, with two swapped, with one dropped, and with the last
/// read as other bytes that still name the entry before it; and a chain committed with an
/// entry that names the wrong one before it, read back as committed.
///
/// Expected behavior:
/// - the chain as committed is held;
/// - the changed, the swapped, the dropped and the other chain read back are each found;
/// - the chain committed with a wrong link is found.
#[test]
fn a_chain_is_whole_only_as_it_was_committed_in_its_order() {
    let names = ["e0", "e1", "e2", "e3"];
    let committed: Vec<Recorded> = names
        .iter()
        .enumerate()
        .map(|(place, name)| {
            let previous = place.checked_sub(1).map_or("none", |before| names[before]);
            entry(at(1, 1), 1, &author("p"), name, &linked(name, previous))
        })
        .collect();
    let read: Vec<Vec<u8>> = committed
        .iter()
        .map(|entry| entry.written.clone())
        .collect();
    let mut changed = read.clone();
    changed[2].push(b'!');
    let mut swapped = read.clone();
    swapped.swap(1, 2);
    let mut dropped = read.clone();
    dropped.remove(1);
    let mut other = read.clone();
    other[3] = linked("e9", "e2");
    let mut misnamed = committed.clone();
    misnamed[2].written = linked("e2", "e0");
    let misnamed_read: Vec<Vec<u8>> = misnamed.iter().map(|entry| entry.written.clone()).collect();

    let whole = chained(&committed, &read);
    let broken = [
        chained(&committed, &changed),
        chained(&committed, &swapped),
        chained(&committed, &dropped),
        chained(&committed, &other),
    ];
    let unlinked = chained(&misnamed, &misnamed_read);

    assert_eq!(whole, Ok(()));
    assert!(broken.iter().all(Result::is_err), "{broken:?}");
    assert!(unlinked.is_err(), "{unlinked:?}");
}

/// A time that runs back is found, and one that stays or moves on is held.
///
/// Scenario: the store's time read at 10 and then at 10, at 11, and at 9.
///
/// Expected behavior:
/// - 10 then 10 and 10 then 11 are held;
/// - 10 then 9 is found, and what is found names both.
#[test]
fn a_time_that_runs_back_is_found() {
    let stays = never_back(Time(10), Time(10));
    let moves = never_back(Time(10), Time(11));
    let back = never_back(Time(10), Time(9));

    assert_eq!((stays, moves), (Ok(()), Ok(())));
    assert_eq!(
        back,
        Err("the store's time ran back from 10 to 9".to_owned())
    );
}

/// Two values are judged one, and what differs is said.
///
/// Scenario: a count of 2 held against 2 and against 3.
///
/// Expected behavior:
/// - 2 against 2 is held;
/// - 2 against 3 is found, in words that name what was counted and both values.
#[test]
fn two_values_are_judged_one_and_what_differs_is_said() {
    let same = equal("the count", &2, &2);
    let other = equal("the count", &2, &3);

    assert_eq!(same, Ok(()));
    assert_eq!(other, Err("the count is 2, where 3 was due".to_owned()));
}
