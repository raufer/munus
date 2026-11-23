// SPDX-License-Identifier: Apache-2.0
//! Writers on one anchor's object, each a handle of its own on a runtime of its own, as a
//! process's would be: every call reads the object as it stands, so the second of two that read
//! one value is refused, and the server's conditions order writers at once so that nothing one
//! wrote is taken back by another. A writer that is refused tries again a bounded number of times,
//! so a fault that loses every race fails in words and never runs on.

use std::collections::BTreeSet;

use kernel::shape::ledger::{Generation, Name, Space};
use munus_anchor_object::ObjectAnchor;
use store::{Advance, Anchor, Anchored, Count, Error};

use crate::factory::{prefix, runtime, settings};

/// How many times a writer of the shared count tries one value before the test fails: far past
/// the most refusals one value met among four writers on a loaded machine.
const TRIES: u32 = 400;

/// Returns the space of the given name.
fn space(name: &str) -> Space {
    Space(Name(name.to_owned()))
}

/// Returns the advance of one count of space `a`, of the kind given, to `next`.
fn count(kind: &str, next: u64) -> Advance {
    Advance {
        counts: vec![Count {
            space: space("a"),
            kind: Name(kind.to_owned()),
            next,
        }],
        ..Advance::default()
    }
}

/// Returns the count of space `a` of the kind given, as the anchor holds it.
fn counted(held: &Anchored, kind: &str) -> u64 {
    let key = (space("a"), Name(kind.to_owned()));
    held.counts.get(&key).copied().unwrap_or_default()
}

/// Returns what the anchor under `place` holds, read on a handle opened for it.
fn read(place: &str) -> Anchored {
    runtime().block_on(async {
        let anchor = ObjectAnchor::at(&settings(place)).await.unwrap();
        anchor.read().await.unwrap()
    })
}

/// Runs `writer` on four threads, each given its number, with a handle of its own on the anchor
/// under `place` and a runtime of its own, and returns what each gave.
fn four<T: Send + 'static>(
    place: &str,
    writer: impl Fn(u64, ObjectAnchor) -> T + Send + Sync + Clone + 'static,
) -> Vec<T> {
    let threads: Vec<_> = (0..4)
        .map(|number| {
            let (place, writer) = (place.to_owned(), writer.clone());
            std::thread::spawn(move || {
                let anchor = runtime()
                    .block_on(ObjectAnchor::at(&settings(&place)))
                    .unwrap();
                writer(number, anchor)
            })
        })
        .collect();
    threads
        .into_iter()
        .map(|thread| thread.join().unwrap())
        .collect()
}

/// Of two handles that read one value, the second to advance from it is refused, and its later
/// advance takes nothing back.
///
/// Scenario: two handles opened on one new anchor's object both read space `a`'s count of tasks
/// at 0; the first advances it to 1; the second then advances it to 1, as from what it read, and
/// then advances space `b`'s generation to 1.
///
/// Expected behavior:
/// - both reads gave the count at 0;
/// - the first advance lands, and the second is refused with `AdvanceBehind`;
/// - the second's advance of `b` lands, and after it the count of tasks still stands at 1.
#[test]
fn of_two_writers_that_read_one_value_the_second_is_refused() {
    let place = prefix("two");

    let (read, landed, refused, after) = runtime().block_on(async {
        ObjectAnchor::new(&settings(&place)).await.unwrap();
        let first = ObjectAnchor::at(&settings(&place)).await.unwrap();
        let second = ObjectAnchor::at(&settings(&place)).await.unwrap();
        let read = [first.read().await, second.read().await];
        let landed = first.advance(count("task", 1)).await;
        let refused = second.advance(count("task", 1)).await;
        let beside = Advance {
            generations: vec![(space("b"), Generation(1))],
            ..Advance::default()
        };
        (read, landed, refused, second.advance(beside).await)
    });

    let read: Vec<u64> = read
        .iter()
        .map(|held| counted(held.as_ref().unwrap(), "task"))
        .collect();
    assert_eq!(read, [0, 0]);
    assert!(landed.is_ok(), "{landed:?}");
    assert_eq!(refused, Err(Error::AdvanceBehind));
    let after = after.unwrap();
    assert_eq!(after.generations.get(&space("b")), Some(&Generation(1)));
    assert_eq!(counted(&after, "task"), 1);
}

/// Writers at once on one object are ordered by the server's conditions: no value acknowledged
/// twice, none taken back.
///
/// Scenario: four threads, each with a handle of its own on one new anchor's object, each move a
/// shared count forward by one from what it last read, again when refused, at most 400 times for
/// one value, and their own count by one, twelve times each.
///
/// Expected behavior:
/// - the shared count stands at 48, and the 48 values acknowledged to the writers are each
///   distinct;
/// - each writer's own count stands at 12.
#[test]
fn writers_at_once_on_one_object_are_ordered_by_its_conditions() {
    let place = prefix("at-once");
    runtime()
        .block_on(ObjectAnchor::new(&settings(&place)))
        .unwrap();

    let acknowledged: Vec<u64> = four(&place, |number, anchor| {
        runtime().block_on(async move {
            let own = format!("own {number}");
            let mut acknowledged = Vec::new();
            for k in 1..=12 {
                let mut tried = 0;
                loop {
                    tried += 1;
                    assert!(tried <= TRIES, "writer {number} was refused {TRIES} times");
                    let shared = counted(&anchor.read().await.unwrap(), "shared");
                    let mut both = count("shared", shared + 1);
                    both.counts.extend(count(&own, k).counts);
                    match anchor.advance(both).await {
                        Ok(_) => break acknowledged.push(shared + 1),
                        Err(Error::AdvanceBehind) => {}
                        Err(error) => panic!("writer {number}'s advance answered {error:?}"),
                    }
                }
            }
            acknowledged
        })
    })
    .into_iter()
    .flatten()
    .collect();

    let held = read(&place);
    let distinct: BTreeSet<u64> = acknowledged.iter().copied().collect();
    assert_eq!(
        (counted(&held, "shared"), acknowledged.len(), distinct.len()),
        (48, 48, 48)
    );
    let owns: Vec<u64> = (0..4)
        .map(|number| counted(&held, &format!("own {number}")))
        .collect();
    assert_eq!(owns, [12, 12, 12, 12]);
}

/// Writers at once on counts of their own each land every advance: a race lost on the object is
/// read again and ruled again, and never refused for the race itself.
///
/// Scenario: four threads, each with a handle of its own on one new anchor's object, each advance
/// a count of their own by one, twenty-five times, at once on the one object.
///
/// Expected behavior:
/// - every advance of every writer lands;
/// - each writer's count stands at 25.
#[test]
fn writers_at_once_on_their_own_counts_each_land_every_advance() {
    let place = prefix("own");
    runtime()
        .block_on(ObjectAnchor::new(&settings(&place)))
        .unwrap();

    let answers: Vec<Result<(), Error>> = four(&place, |number, anchor| {
        runtime().block_on(async move {
            for k in 1..=25 {
                anchor.advance(count(&format!("own {number}"), k)).await?;
            }
            Ok(())
        })
    });

    assert_eq!(answers, [Ok(()), Ok(()), Ok(()), Ok(())]);
    let held = read(&place);
    let owns: Vec<u64> = (0..4)
        .map(|number| counted(&held, &format!("own {number}")))
        .collect();
    assert_eq!(owns, [25, 25, 25, 25]);
}
