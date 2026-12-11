// SPDX-License-Identifier: Apache-2.0
//! The calls the one write makes, in their order, over a file system kept in memory that keeps
//! each call: what no kill of a process can see, a flush left out or made after its rename, is held
//! here.

use std::collections::{BTreeMap, VecDeque};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use store::kept::anchor as format;
use store::{Advance, Anchored, Cause, Code, Era, Error};

use super::{Paths, changed, found, held, made, opened, placed, sorted};
use crate::disk::Disk;
use crate::unopened::Unopened;

/// What a file system in memory shares with its locks: each call made, and each file's bytes.
#[derive(Default)]
struct Kept {
    /// Each call made, in its order, as a line.
    calls: Vec<String>,
    /// Each file's bytes, by its path.
    files: BTreeMap<PathBuf, Vec<u8>>,
    /// What each coming call of the lock answers before it is taken, in their order.
    locks: VecDeque<ErrorKind>,
    /// A call, by its verb, that fails, and what it answers.
    failing: Option<(&'static str, ErrorKind)>,
}

/// A file system in memory that keeps each call made of it.
#[derive(Clone, Default)]
struct Recording(Arc<Mutex<Kept>>);

/// A lock of the file system in memory, which keeps its giving back among the calls.
struct Held(Recording, String);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.call(format!("unlock {}", self.1));
    }
}

impl Recording {
    /// Returns what it keeps, to read or to change.
    fn kept(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps a call.
    fn call(&self, call: String) {
        self.kept().calls.push(call);
    }

    /// Returns the calls made so far, and forgets them.
    fn calls(&self) -> Vec<String> {
        std::mem::take(&mut self.kept().calls)
    }

    /// Answers the call `verb` as the file system was set to fail it, where it was.
    fn answered(&self, verb: &str) -> io::Result<()> {
        match self.kept().failing {
            Some((failing, kind)) if failing == verb => Err(io::Error::from(kind)),
            Some(_) | None => Ok(()),
        }
    }
}

/// Returns a path's last part, which every call is kept by.
fn name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

impl Disk for Recording {
    type Lock = Held;
    type Writing = (PathBuf, Vec<u8>);

    fn resolve(&self, path: &Path) -> io::Result<PathBuf> {
        self.call(format!("resolve {}", path.display()));
        Ok(Path::new("/real").join(path))
    }

    fn exists(&self, path: &Path) -> io::Result<bool> {
        self.call(format!("exists {}", name(path)));
        Ok(self.kept().files.contains_key(path))
    }

    fn lock(&self, path: &Path) -> io::Result<Held> {
        self.call(format!("lock {}", name(path)));
        self.answered("lock")?;
        match self.kept().locks.pop_front() {
            Some(kind) => Err(io::Error::from(kind)),
            None => Ok(Held(self.clone(), name(path))),
        }
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.call(format!("read {}", name(path)));
        let bytes = self.kept().files.get(path).cloned();
        bytes.ok_or_else(|| io::Error::from(ErrorKind::NotFound))
    }

    fn create(&self, path: &Path) -> io::Result<(PathBuf, Vec<u8>)> {
        self.call(format!("create {}", name(path)));
        self.answered("create")?;
        Ok((path.to_owned(), Vec::new()))
    }

    fn write(&self, file: &mut (PathBuf, Vec<u8>), bytes: &[u8]) -> io::Result<()> {
        self.call(format!("write {}", name(&file.0)));
        self.answered("write")?;
        file.1.extend_from_slice(bytes);
        Ok(())
    }

    fn sync(&self, file: &(PathBuf, Vec<u8>)) -> io::Result<()> {
        self.call(format!("sync {}", name(&file.0)));
        self.answered("sync")?;
        self.kept().files.insert(file.0.clone(), file.1.clone());
        Ok(())
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.call(format!("rename {} {}", name(from), name(to)));
        self.answered("rename")?;
        let mut kept = self.kept();
        let moved = kept
            .files
            .remove(from)
            .ok_or_else(|| io::Error::from(ErrorKind::NotFound))?;
        kept.files.insert(to.to_owned(), moved);
        Ok(())
    }

    fn sync_folder(&self, folder: &Path) -> io::Result<()> {
        self.call(format!("sync folder {}", folder.display()));
        self.answered("sync folder")
    }
}

/// Returns a file system in memory that holds a new anchor's file, the paths of it, and the calls
/// its making made.
fn with_a_new_anchor() -> (Recording, Paths, Vec<String>) {
    let disk = Recording::default();
    let paths = placed(&disk, Path::new("data/anchor")).unwrap();
    made(&disk, &paths).unwrap();
    let calls = disk.calls();
    (disk, paths, calls)
}

/// Returns the advance of the era alone.
fn to_era(era: u64) -> Advance {
    Advance {
        era: Some(Era(era)),
        ..Advance::default()
    }
}

/// Returns calls written as lines.
fn lines(calls: &[&str]) -> Vec<String> {
    calls.iter().map(|call| (*call).to_owned()).collect()
}

/// The calls that write a file whole, after the lock and before it is given back.
const WRITES: [&str; 6] = [
    "create anchor.next",
    "write anchor.next",
    "sync anchor.next",
    "rename anchor.next anchor",
    "sync folder /real/data",
    "unlock anchor.lock",
];

/// An advance reads the file under the lock, then writes it whole by a new file, flushed, renamed
/// over it, and the folder flushed, before it gives the lock back.
///
/// Scenario: a file system in memory that keeps each call, holding a new anchor's file made at
/// `data/anchor`, whose folder resolves to `/real/data`; the anchor is advanced to era 1.
///
/// Expected behavior:
/// - the making resolved the folder, took the lock, found nothing at the file's path, and wrote it
///   whole in the same calls as an advance does;
/// - the advance took the lock, read the file, created, wrote and flushed `anchor.next`, renamed it
///   over `anchor`, flushed the folder and gave the lock back, in that order;
/// - it answered era 1, and the file then holds era 1.
#[test]
fn an_advance_writes_the_file_whole_by_a_new_file_flushed_and_renamed() {
    let (disk, paths, making) = with_a_new_anchor();

    let answer = changed(&disk, &paths, |held| held.advanced(&to_era(1)));

    let mut made = lines(&["resolve data", "lock anchor.lock", "exists anchor"]);
    made.extend(lines(&WRITES));
    assert_eq!(making, made);
    let mut advanced = lines(&["lock anchor.lock", "read anchor"]);
    advanced.extend(lines(&WRITES));
    assert_eq!(disk.calls(), advanced);
    let one = Anchored {
        era: Era(1),
        ..Anchored::default()
    };
    assert_eq!(answer, Ok(one.clone()));
    assert_eq!(held(&disk, &paths), Ok(one));
}

/// A refused advance reads the file under the lock and writes nothing.
///
/// Scenario: a file system in memory holding a new anchor's file; the anchor is advanced to era 0,
/// at which it stands.
///
/// Expected behavior:
/// - the advance is refused with `AdvanceBehind`;
/// - its calls are the lock, the read and the lock given back, and nothing else;
/// - the file holds what it held.
#[test]
fn a_refused_advance_reads_under_the_lock_and_writes_nothing() {
    let (disk, paths, _) = with_a_new_anchor();

    let answer = changed(&disk, &paths, |held| held.advanced(&to_era(0)));

    assert_eq!(answer, Err(Error::AdvanceBehind));
    assert_eq!(
        disk.calls(),
        lines(&["lock anchor.lock", "read anchor", "unlock anchor.lock"])
    );
    assert_eq!(held(&disk, &paths), Ok(Anchored::default()));
}

/// A lock whose wait a signal cut short is taken again, and one that fails otherwise writes nothing.
///
/// Scenario: a file system in memory holding a new anchor's file, whose lock answers once that the
/// wait was interrupted and then is taken; and then, for a second advance, answers once that the
/// lock file cannot be opened.
///
/// Expected behavior:
/// - the first advance takes the lock again and lands era 1;
/// - the second is answered `Unusable`, unopenable, named by the system's `PermissionDenied`: no
///   wait clears it; it asked the lock once and nothing else;
/// - the file then holds era 1.
#[test]
fn a_lock_cut_short_by_a_signal_is_taken_again_and_no_other_failure_is() {
    let (disk, paths, _) = with_a_new_anchor();
    disk.kept().locks.push_back(ErrorKind::Interrupted);

    let first = changed(&disk, &paths, |held| held.advanced(&to_era(1)));
    let first_calls = disk.calls();
    disk.kept().locks.push_back(ErrorKind::PermissionDenied);
    let second = changed(&disk, &paths, |held| held.advanced(&to_era(2)));

    let one = Anchored {
        era: Era(1),
        ..Anchored::default()
    };
    assert_eq!(first, Ok(one.clone()));
    assert_eq!(
        first_calls.get(..3),
        Some(lines(&["lock anchor.lock", "lock anchor.lock", "read anchor"]).as_slice())
    );
    let denied = Cause::Unopenable(Code::System(ErrorKind::PermissionDenied));
    assert_eq!(second, Err(Error::Unusable(denied)));
    assert_eq!(disk.calls(), lines(&["lock anchor.lock"]));
    assert_eq!(held(&disk, &paths), Ok(one));
}

/// A new anchor is not made where anything is, nor an advance made where the file is gone.
///
/// Scenario: a file system in memory holding a new anchor's file; a second making at its path, and
/// then, with the file taken away, an advance and a read.
///
/// Expected behavior:
/// - the second making is refused as unavailable, having written nothing;
/// - the advance on the gone file is refused as unusable, unopenable, named by the system's
///   `NotFound`, and makes no file;
/// - the read is refused the same.
#[test]
fn nothing_is_made_where_a_file_is_and_no_file_is_made_where_it_is_gone() {
    let (disk, paths, _) = with_a_new_anchor();

    let again = made(&disk, &paths);
    let again_calls = disk.calls();
    disk.kept().files.remove(&paths.file);
    let advanced = changed(&disk, &paths, |held| held.advanced(&to_era(1)));
    let read = held(&disk, &paths);

    assert_eq!(again, Err(Unopened::Anchor(Error::Unavailable)));
    assert_eq!(
        again_calls,
        lines(&["lock anchor.lock", "exists anchor", "unlock anchor.lock"])
    );
    let gone = Err(Error::Unusable(Cause::Unopenable(Code::System(
        ErrorKind::NotFound,
    ))));
    assert_eq!(advanced, gone);
    assert!(!disk.kept().files.contains_key(&paths.file));
    assert_eq!(read, gone);
}

/// An anchor opened at a path follows its links once, and refuses a file at another format.
///
/// Scenario: a file system in memory whose every path resolves under `/real`; an anchor made at
/// `data/anchor` is opened at `link`, which resolves to `/real/link`; and the file is then put at
/// format 2, its hash whole, and opened again.
///
/// Expected behavior:
/// - the paths found are the resolved file's, with its lock and next file beside it;
/// - opening the anchor at format 1 takes and gives back the lock, then reads the file;
/// - at format 2 it is refused with the version it holds and the one it reads.
#[test]
fn an_anchor_is_opened_where_its_links_lead_and_not_at_another_format() {
    let (disk, paths, _) = with_a_new_anchor();

    let linked = found(&disk, Path::new("link")).unwrap();
    disk.calls();
    let open = opened(&disk, &paths);
    let open_calls = disk.calls();
    let at_two = format::written_at(2, &Anchored::default()).unwrap();
    disk.kept().files.insert(paths.file.clone(), at_two);
    let refused = opened(&disk, &paths);

    let real = Path::new("/real");
    assert_eq!(
        linked,
        Paths {
            file: real.join("link"),
            folder: real.to_owned(),
            lock: real.join("link.lock"),
            next: real.join("link.next"),
        }
    );
    assert_eq!(open, Ok(()));
    assert_eq!(
        open_calls,
        lines(&["lock anchor.lock", "unlock anchor.lock", "read anchor"])
    );
    assert_eq!(refused, Err(Unopened::Version { holds: 2, reads: 1 }));
}

/// Making an anchor's file names a volume with no room at whatever call says so, and answers any
/// other failure as unavailable.
///
/// Scenario: a file system in memory; an anchor's file made at `data/anchor` while one call fails
/// in turn: taking the lock, making the next file, writing it, flushing it, renaming it and
/// flushing the folder; each with no room on the volume, with the quota spent, and with no
/// permission. What varies is the call and its answer.
///
/// Expected behavior:
/// - each call that answers no room or a spent quota makes the making answer `Unopened::Full`;
/// - each that answers no permission makes it answer `Unopened::Anchor` with `unavailable`.
#[test]
fn making_an_anchor_names_a_full_volume_at_whatever_call_says_so() {
    let verbs = ["lock", "create", "write", "sync", "rename", "sync folder"];
    let kinds = [
        ErrorKind::StorageFull,
        ErrorKind::QuotaExceeded,
        ErrorKind::PermissionDenied,
    ];

    let answered: Vec<Result<(), Unopened>> = verbs
        .iter()
        .flat_map(|verb| kinds.map(|kind| (*verb, kind)))
        .map(|failing| {
            let disk = Recording::default();
            disk.kept().failing = Some(failing);
            let paths = placed(&disk, Path::new("data/anchor")).unwrap();
            made(&disk, &paths)
        })
        .collect();

    let each = [
        Err(Unopened::Full),
        Err(Unopened::Full),
        Err(Unopened::Anchor(Error::Unavailable)),
    ];
    let expected: Vec<Result<(), Unopened>> = verbs.iter().flat_map(|_| each.clone()).collect();
    assert_eq!(answered, expected);
}

/// A kind of failure the file system answers, with the cause it is sorted into.
type Sorting = (ErrorKind, fn(Code) -> Cause);

/// Every kind of failure the file system answers is sorted: unavailable where time clears it, and
/// else unusable for its cause, named by the kind.
///
/// Scenario: every kind the anchor sorts by name, and three it sorts as any other: a failure of no
/// kind the system names, too many links, and a stale handle on a network file system; each run
/// through the sorter.
///
/// Expected behavior:
/// - a signal, a lock or a call that would wait, a timeout, a busy file, a deadlock and memory
///   answer `unavailable`;
/// - a full volume or quota, and a file past its size, answer `unusable`, full;
/// - a read-only file system answers `unusable`, read-only;
/// - a permission, a file or a folder missing, a folder or a file where the other is, and a name the
///   system takes for none, answer `unusable`, unopenable;
/// - the three others answer `unusable`, an input or an output, each named by its kind.
#[test]
fn every_kind_the_file_system_answers_is_sorted() {
    let unavailable = [
        ErrorKind::Interrupted,
        ErrorKind::WouldBlock,
        ErrorKind::TimedOut,
        ErrorKind::ResourceBusy,
        ErrorKind::Deadlock,
        ErrorKind::OutOfMemory,
    ];
    let unusable: [Sorting; 12] = [
        (ErrorKind::StorageFull, Cause::Full),
        (ErrorKind::QuotaExceeded, Cause::Full),
        (ErrorKind::FileTooLarge, Cause::Full),
        (ErrorKind::ReadOnlyFilesystem, Cause::ReadOnly),
        (ErrorKind::PermissionDenied, Cause::Unopenable),
        (ErrorKind::NotFound, Cause::Unopenable),
        (ErrorKind::NotADirectory, Cause::Unopenable),
        (ErrorKind::IsADirectory, Cause::Unopenable),
        (ErrorKind::InvalidFilename, Cause::Unopenable),
        (ErrorKind::Other, Cause::Io),
        (ErrorKind::TooManyLinks, Cause::Io),
        (ErrorKind::StaleNetworkFileHandle, Cause::Io),
    ];
    let mut expected: Vec<(ErrorKind, Error)> = (unavailable.iter())
        .map(|kind| (*kind, Error::Unavailable))
        .collect();
    expected.extend(
        (unusable.iter()).map(|(kind, cause)| (*kind, Error::Unusable(cause(Code::System(*kind))))),
    );

    let answered: Vec<(ErrorKind, Error)> = (expected.iter())
        .map(|(kind, _)| (*kind, sorted(*kind)))
        .collect();

    assert_eq!(answered, expected);
}
