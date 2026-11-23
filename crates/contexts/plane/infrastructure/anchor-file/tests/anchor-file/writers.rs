// SPDX-License-Identifier: Apache-2.0
//! Two writers on one anchor's file, each a handle of its own as a process's would be: every call
//! reads the file as it stands, so the second of two that read one value is refused, and the lock
//! orders writers at once so that nothing one wrote is taken back by another.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use kernel::shape::ledger::{Generation, Name, Space};
use munus_anchor_file::FileAnchor;
use store::{Advance, Anchor, Anchored, Count, Error};

use crate::{Folder, answered, made};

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

/// Of two handles that read one value, the second to advance from it is refused, and its later
/// advance takes nothing back.
///
/// Scenario: two handles opened on one new anchor's file both read space `a`'s count of tasks at
/// 0; the first advances it to 1; the second then advances it to 1, as from what it read, and then
/// advances space `b`'s generation to 1.
///
/// Expected behavior:
/// - both reads gave the count at 0;
/// - the first advance lands, and the second is refused with `AdvanceBehind`;
/// - the second's advance of `b` lands, and after it the count of tasks still stands at 1.
#[test]
fn of_two_writers_that_read_one_value_the_second_is_refused() {
    let folder = Folder::new("two");
    let (path, first) = made(&folder, "anchor");
    let second = FileAnchor::at(&path).unwrap();
    let read = [answered(first.read()), answered(second.read())];

    let landed = answered(first.advance(count("task", 1)));
    let refused = answered(second.advance(count("task", 1)));
    let beside = Advance {
        generations: vec![(space("b"), Generation(1))],
        ..Advance::default()
    };
    let after = answered(second.advance(beside));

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

/// Writers at once on one file are ordered by its lock: no value acknowledged twice, none taken
/// back.
///
/// Scenario: four threads, each with a handle of its own on one new anchor's file, each move a
/// shared count forward by one from what it last read, again when refused, at most 400 times for
/// one value, and their own count by one, twelve times each.
///
/// Expected behavior:
/// - the shared count stands at 48, and the 48 values acknowledged to the writers are each distinct;
/// - each writer's own count stands at 12.
#[test]
fn writers_at_once_on_one_file_are_ordered_by_its_lock() {
    let folder = Folder::new("at-once");
    let (path, _) = made(&folder, "anchor");
    let path = Arc::new(path);

    let writers: Vec<_> = (0..4)
        .map(|writer| {
            let path: Arc<PathBuf> = Arc::clone(&path);
            std::thread::spawn(move || {
                let anchor = FileAnchor::at(&path).unwrap();
                let own = format!("own {writer}");
                let mut acknowledged = Vec::new();
                for k in 1..=12 {
                    let mut tried = 0;
                    loop {
                        tried += 1;
                        assert!(tried <= TRIES, "writer {writer} was refused {TRIES} times");
                        let shared = counted(&answered(anchor.read()).unwrap(), "shared");
                        let mut both = count("shared", shared + 1);
                        both.counts.extend(count(&own, k).counts);
                        match answered(anchor.advance(both)) {
                            Ok(_) => break acknowledged.push(shared + 1),
                            Err(Error::AdvanceBehind) => {}
                            Err(error) => panic!("an advance answered {error:?}"),
                        }
                    }
                }
                acknowledged
            })
        })
        .collect();
    let acknowledged: Vec<u64> = writers
        .into_iter()
        .flat_map(|writer| writer.join().unwrap())
        .collect();

    let held = answered(FileAnchor::at(&path).unwrap().read()).unwrap();
    let distinct: BTreeSet<u64> = acknowledged.iter().copied().collect();
    assert_eq!(
        (counted(&held, "shared"), acknowledged.len(), distinct.len()),
        (48, 48, 48)
    );
    let owns: Vec<u64> = (0..4)
        .map(|writer| counted(&held, &format!("own {writer}")))
        .collect();
    assert_eq!(owns, [12, 12, 12, 12]);
}
