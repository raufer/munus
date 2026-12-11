// SPDX-License-Identifier: Apache-2.0
//! Where a start keeps its store and its anchor, through a disk that the test answers: each step
//! that writes in the data directory failed in turn, as a full volume or quota fails it, or for
//! another cause; and what a store that fails is, by where it is kept.

use std::cell::Cell;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use cli::serve::Storage;
use cli::{Error, Unstarted};
use store::MemoryAnchor;
use store_embedded::Memory;

use super::super::clock::Hands;
use super::disk::Unsaid;
use super::{Disk, Locked, Place, directory, unserved};

/// A step of a start that writes in its data directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Making the anchor.
    Anchor,
    /// Making the ledger's draft.
    Ledger,
    /// Moving the draft to the ledger's place.
    Moved,
    /// Flushing the directory.
    Flushed,
    /// Opening the ledger, which writes its log.
    Opened,
}

/// What the volume says when the start asks it whether it has room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Volume {
    /// That it has room.
    Room,
    /// That it has none.
    Full,
}

/// An empty data directory whose disk fails one step, saying `said` where the step says a cause,
/// on a volume with room or with none; every other step goes as on a disk with room.
struct Failing {
    /// The step that fails.
    step: Step,
    /// What the system says of it, where the step says a cause.
    said: ErrorKind,
    /// What the volume says when the start asks it.
    volume: Volume,
    /// Whether the start asked the volume.
    asked: Cell<bool>,
}

impl Failing {
    /// Returns the failure of `step` where it is the one that fails.
    fn at(&self, step: Step) -> io::Result<()> {
        if step == self.step {
            Err(self.said.into())
        } else {
            Ok(())
        }
    }
}

impl Disk for Failing {
    type Anchor = MemoryAnchor;

    fn lock(&self, _: &Path) -> io::Result<Locked> {
        Ok(Locked(None))
    }

    fn holds(&self, _: &Path) -> io::Result<bool> {
        Ok(false)
    }

    fn anchor_at(&self, _: &Path) -> Result<MemoryAnchor, Unsaid> {
        Err(Unsaid)
    }

    fn anchor_made(&self, _: &Path) -> Result<MemoryAnchor, Unsaid> {
        self.at(Step::Anchor).map_err(|_| Unsaid)?;
        Ok(MemoryAnchor::new())
    }

    fn remove(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn ledger_made(&self, _: &Path, _: &Hands) -> Result<(), Unsaid> {
        self.at(Step::Ledger).map_err(|_| Unsaid)
    }

    fn moved(&self, _: &Path, _: &Path) -> io::Result<()> {
        self.at(Step::Moved)
    }

    fn flushed(&self, _: &Path) -> io::Result<()> {
        self.at(Step::Flushed)
    }

    fn ledger_at(&self, _: &Path, hands: Hands) -> Result<Place, Unsaid> {
        self.at(Step::Opened).map_err(|_| Unsaid)?;
        Memory::new("kept", hands)
            .map(Place::Memory)
            .map_err(|_| Unsaid)
    }

    fn room(&self, _: &Path) -> io::Result<()> {
        self.asked.set(true);
        match self.volume {
            Volume::Room => Ok(()),
            Volume::Full => Err(ErrorKind::StorageFull.into()),
        }
    }
}

/// Returns what a start on an empty data directory comes to where `step` fails, saying `said`
/// where it says a cause, on `volume`; and whether it asked the volume.
fn kept(step: Step, said: ErrorKind, volume: Volume) -> (Option<Error>, bool) {
    let disk = Failing {
        step,
        said,
        volume,
        asked: Cell::new(false),
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let came = runtime.block_on(directory(&disk, Path::new("kept"), Hands::System));
    (came.err(), disk.asked.get())
}

/// Each step that writes in the data directory is a full volume where the system says the volume
/// or the quota is full, or, saying nothing the start can read, where the volume says so when
/// asked; and a store or an anchor not opened otherwise.
///
/// Scenario: a start on an empty data directory whose disk fails one step in turn: making the
/// anchor, making the ledger's draft and opening the ledger, which say no cause, each on a volume
/// with no room and on one with room; and moving the draft and flushing the directory, which say
/// theirs: a full volume, a full quota, and no permission on a volume with no room.
///
/// Expected behavior:
/// - each step that says no cause is `Unstarted::Full` on the volume with no room, and
///   `Unstarted::Unopened` on the one with room, the volume asked each time;
/// - each step that says a full volume or quota is `Unstarted::Full`, the volume not asked;
/// - each step that says another cause is `Unstarted::Unopened`, the volume not asked, though it
///   has no room.
#[test]
fn each_step_that_writes_is_a_full_volume_where_the_volume_or_the_step_says_so() {
    let full = Some(Error::Unstarted(Unstarted::Full));
    let unopened = Some(Error::Unstarted(Unstarted::Unopened));
    let cases = [
        (Step::Anchor, ErrorKind::Other, Volume::Full, (full, true)),
        (
            Step::Anchor,
            ErrorKind::Other,
            Volume::Room,
            (unopened, true),
        ),
        (Step::Ledger, ErrorKind::Other, Volume::Full, (full, true)),
        (
            Step::Ledger,
            ErrorKind::Other,
            Volume::Room,
            (unopened, true),
        ),
        (Step::Opened, ErrorKind::Other, Volume::Full, (full, true)),
        (
            Step::Opened,
            ErrorKind::Other,
            Volume::Room,
            (unopened, true),
        ),
        (
            Step::Moved,
            ErrorKind::StorageFull,
            Volume::Room,
            (full, false),
        ),
        (
            Step::Moved,
            ErrorKind::QuotaExceeded,
            Volume::Room,
            (full, false),
        ),
        (
            Step::Moved,
            ErrorKind::PermissionDenied,
            Volume::Full,
            (unopened, false),
        ),
        (
            Step::Flushed,
            ErrorKind::StorageFull,
            Volume::Room,
            (full, false),
        ),
        (
            Step::Flushed,
            ErrorKind::QuotaExceeded,
            Volume::Room,
            (full, false),
        ),
        (
            Step::Flushed,
            ErrorKind::PermissionDenied,
            Volume::Full,
            (unopened, false),
        ),
    ];

    let came: Vec<(Option<Error>, bool)> = cases
        .iter()
        .map(|(step, said, volume, _)| kept(*step, *said, *volume))
        .collect();

    let expected: Vec<(Option<Error>, bool)> = cases.iter().map(|case| case.3).collect();
    assert_eq!(came, expected);
}

/// A store that fails is a fault of the program in memory, and in a data directory a full volume
/// where the volume says so, and else what the step's own failure says.
///
/// Scenario: a space not made, `Unstarted::Unmade`, where the start keeps what it serves in
/// memory, on a volume it would call full; and in the directory `kept`, on a volume with room
/// and on one with none.
///
/// Expected behavior:
/// - in memory, it is `Unstarted::Unrun`;
/// - in the directory, it is `Unstarted::Unmade` with room, and `Unstarted::Full` with none.
#[test]
fn a_store_that_fails_is_a_fault_in_memory_and_in_a_directory_its_volume_s_or_its_own() {
    let directory = Storage::Directory(PathBuf::from("kept"));

    let in_memory = unserved(&Storage::Memory, Unstarted::Unmade, || true);
    let with_room = unserved(&directory, Unstarted::Unmade, || false);
    let with_none = unserved(&directory, Unstarted::Unmade, || true);

    assert_eq!(in_memory, Unstarted::Unrun);
    assert_eq!((with_room, with_none), (Unstarted::Unmade, Unstarted::Full));
}
