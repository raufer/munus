// SPDX-License-Identifier: Apache-2.0
//! The anchor's file under kills: a child process advances and records again and again and is
//! ended with a signal it cannot catch, and the file must then hold what stood before a call or
//! what the call answered, never a part of each (`store`'s anchor, and §9, clause 2).
//!
//! The child is this test binary, started again with its test's exact name and the file's path in
//! its environment: each kill test first asks whether it is that child. It says the storage suite's
//! words of a child (`store_suite::kills::Word`), one a line, and the parent reads them back through
//! the suite's parser. Each step is one advance that names every value at the step's number and one
//! record of the step's checkpoint, so a file that held part of an advance would be seen.
//!
//! The drawn kills end the child wherever the machine happens to be, within its first steps: its
//! writes flush the file and its folder, about ten milliseconds each on a laptop, so a run that must
//! fit its time cannot aim further. Four cases are built to decide at their first kill, since a
//! drawn kill only seldom falls between the bytes of one write: each child holds itself inside its
//! fourth step and is ended there. A child that acknowledges its advance before it makes it breaks
//! the judge, as one that writes its file in place, held after half its bytes, does, and one that
//! writes its step's advance in two, held between them; the write as it ships, held after half the
//! bytes of its next file, holds, and that file is read at the hold so that the case cannot hold
//! by writing nothing. A child that opens where a kill fell between a step's advance and its record
//! records that step's checkpoint before it takes the next; a fifth case holds each child after
//! its first step's advance and before its record, so that kill after kill falls there.

mod child;
mod parent;

use std::path::{Path, PathBuf};

use store::kept::anchor as format;
use store::{Anchor, Anchored, Checkpoint};

use self::child::at_once;
use self::parent::{Tally, run, whole};
use crate::FileAnchor;

/// The variable that names the anchor's file a child opens; a process started with it is a child.
const PLACE: &str = "MUNUS_ANCHOR_CHILD_PLACE";

/// The variable that says what a child does, by [`Does::word`].
const DOES: &str = "MUNUS_ANCHOR_CHILD_DOES";

/// The drawn kills of every change.
const DRAWN: u64 = 60;

/// Names what a child does with the anchor's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    /// Advances and records through the anchor as it ships, and never holds.
    Ships,
    /// Acknowledges the advance of its fourth step before it makes it, holds there and never makes
    /// it: a case that must break.
    AcknowledgesFirst,
    /// Writes its file in place, with no file beside it and no rename, and holds inside the write
    /// of its fourth step's advance after half its bytes: a case that must break.
    WritesInPlace,
    /// Writes as the anchor ships, and holds inside the write of its fourth step's advance after
    /// half the bytes of its next file: the case that must hold where the write in place breaks.
    HoldsInItsWrite,
    /// Takes its fourth step's advance in two, the era first, and holds between the two: a case
    /// that must break, since the file then holds a part of the step, whole.
    WritesInTwo,
    /// Advances its first step after its opening and holds before that step's record, so that
    /// every kill falls between an advance and its record: the case that must hold where a child
    /// that took the next step on a checkpoint left behind would break.
    HoldsBeforeItsRecord,
}

impl Does {
    /// Every member.
    const ALL: [Self; 6] = [
        Self::Ships,
        Self::AcknowledgesFirst,
        Self::WritesInPlace,
        Self::HoldsInItsWrite,
        Self::WritesInTwo,
        Self::HoldsBeforeItsRecord,
    ];

    /// Returns the word a child is told it by.
    const fn word(self) -> &'static str {
        match self {
            Self::Ships => "ships",
            Self::AcknowledgesFirst => "acknowledges-first",
            Self::WritesInPlace => "writes-in-place",
            Self::HoldsInItsWrite => "holds-in-its-write",
            Self::WritesInTwo => "writes-in-two",
            Self::HoldsBeforeItsRecord => "holds-before-its-record",
        }
    }

    /// Returns whether its child holds inside a step and is ended only there.
    const fn holds(self) -> bool {
        match self {
            Self::Ships => false,
            Self::AcknowledgesFirst
            | Self::WritesInPlace
            | Self::HoldsInItsWrite
            | Self::WritesInTwo
            | Self::HoldsBeforeItsRecord => true,
        }
    }
}

/// Runs as the child when this process was started as one; returns whether it was.
fn child() -> bool {
    let Some(place) = std::env::var_os(PLACE) else {
        return false;
    };
    let word = std::env::var(DOES).unwrap_or_default();
    let does = Does::ALL
        .into_iter()
        .find(|does| does.word() == word)
        .unwrap_or(Does::Ships);
    child::run(Path::new(&place), does);
    true
}

/// Returns the bytes of the anchor's file after step `k`'s advance on what it holds, or none where
/// the rule refuses it.
fn format_of_step(held: &Anchored, k: u64) -> Vec<u8> {
    let next = held.advanced(&child::advance(k)).ok();
    next.and_then(|next| format::written(&next).ok())
        .unwrap_or_default()
}

/// Holds a folder of a kill test's own under the system's folder for temporary files, with a new
/// anchor's file in it, and removes the folder when it is dropped.
struct Kept(PathBuf);

impl Kept {
    /// Returns the folder of the test named `test`, holding a new anchor's file, `anchor`.
    fn anchor(test: &str) -> Self {
        let word = test.trim_start_matches("kills::");
        let kept =
            Self(std::env::temp_dir().join(format!("munus-anchor-{}-{word}", std::process::id())));
        // A folder that this process's test left behind is taken over.
        let _ = std::fs::remove_dir_all(&kept.0);
        std::fs::create_dir_all(&kept.0).unwrap();
        FileAnchor::new(&kept.file()).unwrap();
        kept
    }

    /// Returns the anchor's file.
    fn file(&self) -> PathBuf {
        self.0.join("anchor")
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        // A folder that cannot be removed is left to the system's own clearing.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs the kills of a test as `does` says, on a new anchor's file of its own.
fn killed(test: &'static str, does: Does, kills: u64, seed: u64) -> Result<Tally, String> {
    let kept = Kept::anchor(test);
    run(test, &kept.file(), does, kills, seed)
}

/// Drawn kills leave the anchor's file holding what stood before a call or what it answered.
///
/// Scenario: a child process advances the anchor's file, every value at the step's number in one
/// advance, and records the step's checkpoint, step after step, and is ended with a signal it
/// cannot catch, 60 times with the seed 1, each within its first three steps or, as the seed draws
/// eight of them, from its start. After each kill the file is opened on a new handle and read, and
/// the next child opens it where the last left it, taking any lock an ended one held.
///
/// Expected behavior:
/// - every kill is judged, and after each the file holds one whole step, no earlier than any
///   acknowledged and no later than the last begun;
/// - eight kills spun from the child's start;
/// - at least half the kills fell inside a step, after the child began it and before it was
///   acknowledged.
#[test]
fn drawn_kills_leave_what_stood_or_what_was_answered() {
    if child() {
        return;
    }

    let tally = killed(
        "kills::drawn_kills_leave_what_stood_or_what_was_answered",
        Does::Ships,
        DRAWN,
        1,
    );

    let tally = tally.unwrap();
    assert_eq!((tally.kills, tally.at_start), (DRAWN, 8));
    assert!(tally.inside * 2 >= DRAWN, "{tally:?}");
}

/// A child that acknowledges an advance before it makes it breaks the judge at its first kill.
///
/// Scenario: a child that takes three steps as the anchor ships, then says that the fourth step's
/// advance was acknowledged, holds there without making it, and is ended there; a case built to
/// break, which proves that the judge finds an acknowledged advance the file does not hold.
///
/// Expected behavior:
/// - the run breaks at its first kill, after the child said `acknowledged 4` and `held 4`;
/// - what it found is that the anchor holds step 3, where step 4 was acknowledged.
#[test]
fn a_child_that_acknowledges_first_breaks_the_judge() {
    if child() {
        return;
    }

    let tally = killed(
        "kills::a_child_that_acknowledges_first_breaks_the_judge",
        Does::AcknowledgesFirst,
        3,
        1,
    );

    let found = tally.unwrap_err();
    assert!(found.starts_with("kill 0 of 3"), "{found}");
    assert!(
        found.ends_with(
            "[\"begun 4\", \"acknowledged 4\", \"held 4\"]: the anchor holds step 3, where step 4 \
             was acknowledged"
        ),
        "{found}"
    );
}

/// A write in place ended inside it breaks the judge at its first kill.
///
/// Scenario: a child that writes the anchor's file in place, emptying it and writing its bytes with
/// no file beside it and no rename, takes three steps, then holds inside the write of the fourth
/// step's advance after half its bytes and is ended there; a case built to break, which proves that
/// the judge finds a file torn by a kill.
///
/// Expected behavior:
/// - the run breaks at its first kill, after the child said `held 4`;
/// - what it found is that the file, opened again, is unreadable.
#[test]
fn a_write_in_place_breaks_the_judge() {
    if child() {
        return;
    }

    let tally = killed(
        "kills::a_write_in_place_breaks_the_judge",
        Does::WritesInPlace,
        3,
        1,
    );

    let found = tally.unwrap_err();
    assert!(found.starts_with("kill 0 of 3"), "{found}");
    assert!(
        found.ends_with("\"held 4\"]: `at` answered `unreadable`"),
        "{found}"
    );
}

/// The write as it ships, ended inside its next file, leaves what stood, where a write in place
/// breaks.
///
/// Scenario: a child that writes as the anchor ships takes three steps, then holds inside the
/// write of the fourth step's advance after half the bytes of its next file and is ended there; the
/// parent reads the next file at the hold. Four children run on one file, each opening where the
/// last left it, so they hold inside steps 4, 7, 10 and 13.
///
/// Expected behavior:
/// - after each of the four kills, the file holds the step before the one held, whole;
/// - at each hold the next file held part of the held step's bytes and not all of them, so the
///   case did not hold by writing nothing;
/// - each child after the first took the held step again and acknowledged it.
#[test]
fn the_write_ended_inside_its_next_file_leaves_what_stood() {
    if child() {
        return;
    }

    let tally = killed(
        "kills::the_write_ended_inside_its_next_file_leaves_what_stood",
        Does::HoldsInItsWrite,
        4,
        1,
    );

    let tally = tally.unwrap();
    let held: Vec<(u64, bool)> = (0..4).map(|n| (4 + 3 * n, true)).collect();
    assert_eq!(tally.reached, held);
    assert_eq!(tally.kills, 4);
}

/// An advance written in two, ended between them, breaks the judge at its first kill.
///
/// Scenario: a child that takes three steps as the anchor ships, then advances its fourth step's
/// era alone, says that it holds, and is ended there before it advances the step's other values; a
/// case built to break, which proves that the judge finds a file that holds a part of a step, each
/// write of it whole.
///
/// Expected behavior:
/// - the run breaks at its first kill, after the child said `held 4`;
/// - what it found is that the anchor holds no whole step.
#[test]
fn an_advance_written_in_two_breaks_the_judge() {
    if child() {
        return;
    }

    let tally = killed(
        "kills::an_advance_written_in_two_breaks_the_judge",
        Does::WritesInTwo,
        3,
        1,
    );

    let found = tally.unwrap_err();
    assert!(found.starts_with("kill 0 of 3"), "{found}");
    assert!(
        found.contains("\"held 4\"]: the anchor holds no whole step"),
        "{found}"
    );
}

/// The judge takes a whole step, and names one of which only a part stands.
///
/// Scenario: what an anchor holds after a kill, given by hand: nothing at all; step 5's advance
/// alone, its checkpoint still step 4's; step 5 with its checkpoint; and three that are no whole
/// step: step 5 with its count of tasks still at 4, step 5 with step 3's checkpoint, and step 5
/// with a checkpoint numbered 5 whose bytes are another step's; what varies is what is held.
///
/// Expected behavior:
/// - nothing at all is step 0, and step 5 with either checkpoint is step 5;
/// - each of the other three is named as no whole step.
#[test]
fn the_judge_takes_a_whole_step_and_names_a_part_of_one() {
    let at = |k: u64| Anchored::default().advanced(&child::advance(k)).unwrap();
    let with = |k: u64, checkpoint: Checkpoint| Anchored {
        checkpoint: Some(checkpoint),
        ..at(k)
    };
    let mut behind = at(5);
    for next in behind.counts.values_mut() {
        *next = 4;
    }
    let other = Checkpoint {
        number: 5,
        signed: child::checkpoint(6).signed,
    };

    let whole_steps = [
        Anchored::default(),
        with(5, child::checkpoint(4)),
        with(5, child::checkpoint(5)),
    ]
    .map(|held| whole(&held));
    let parts = [
        Anchored {
            checkpoint: Some(child::checkpoint(4)),
            ..behind
        },
        with(5, child::checkpoint(3)),
        with(5, other),
    ]
    .map(|held| whole(&held).map_err(|found| found.starts_with("the anchor holds no whole step")));

    assert_eq!(whole_steps, [Ok(0), Ok(5), Ok(5)]);
    assert_eq!(parts, [Err(true), Err(true), Err(true)]);
}

/// A child that opens where a kill fell between a step's advance and its record records that
/// step's checkpoint before it takes another step.
///
/// Scenario: an anchor's file that holds step 1 with its checkpoint and then step 2's advance with
/// no record, as a kill between the two leaves it, made by the test with no child; a child's
/// opening is made on it.
///
/// Expected behavior:
/// - the opening answers step 2;
/// - the file then holds step 2's advance and step 2's checkpoint, and nothing of step 3.
#[test]
fn a_child_that_opens_behind_its_step_s_checkpoint_records_it_before_it_advances() {
    let kept = Kept::anchor("kills::a_child_that_opens_behind_its_step_s_checkpoint_records_it");
    let anchor = FileAnchor::at(&kept.file()).unwrap();
    let call = |done: Result<Result<Anchored, store::Error>, store::Error>| done.unwrap().unwrap();
    call(at_once(anchor.advance(child::advance(1))));
    call(at_once(anchor.record(child::checkpoint(1))));
    call(at_once(anchor.advance(child::advance(2))));

    let opened = child::resumed(&anchor);

    let step = Anchored::default().advanced(&child::advance(1)).unwrap();
    let step = step.advanced(&child::advance(2)).unwrap();
    let expected = Anchored {
        checkpoint: Some(child::checkpoint(2)),
        ..step
    };
    assert_eq!(opened, Ok(2));
    assert_eq!(call(at_once(anchor.read())), expected);
}

/// Kills in a row, each between a step's advance and its record, leave a whole step each time.
///
/// Scenario: four children on one anchor's file, each opening where the last was ended, advancing
/// its first step and holding before that step's record, and ended there; so every kill falls
/// between an advance and its record, the second and each later one on a file whose checkpoint the
/// last kill left behind its step. A child that took its step on that file without recording the
/// step it found would leave its own step beside a checkpoint two behind.
///
/// Expected behavior:
/// - all four kills are judged, each inside the step the child held, and after each the file holds
///   one whole step;
/// - the file then holds step 4's advance beside step 3's checkpoint.
#[test]
fn kills_in_a_row_between_an_advance_and_its_record_leave_a_whole_step() {
    if child() {
        return;
    }
    let test = "kills::kills_in_a_row_between_an_advance_and_its_record_leave_a_whole_step";
    let kept = Kept::anchor(test);

    let tally = run(test, &kept.file(), Does::HoldsBeforeItsRecord, 4, 1);

    let tally = tally.unwrap();
    assert_eq!((tally.kills, tally.inside), (4, 4));
    let held = at_once(FileAnchor::at(&kept.file()).unwrap().read())
        .unwrap()
        .unwrap();
    let step = (1..=4).fold(Anchored::default(), |held, k| {
        held.advanced(&child::advance(k)).unwrap()
    });
    let expected = Anchored {
        checkpoint: Some(child::checkpoint(3)),
        ..step
    };
    assert_eq!(held, expected);
}
