// SPDX-License-Identifier: Apache-2.0
//! The anchor's one write, and its making and its opening, over the calls of [`Disk`].
//!
//! A change of what the anchor holds takes the lock on `<name>.lock` beside the file, taken again
//! where a signal cut the wait short and on no other failure, then reads the file as it stands, a
//! value read before never standing in for it, applies the port's rule, and writes the whole file
//! anew: its bytes to `<name>.next`, flushed, then renamed over the file, then the folder flushed.
//! A rename is one step, so a process ended at any point leaves the file as it stood or as it was
//! answered; the flush before it is why a power cut after the rename finds the new bytes whole, and
//! the folder's why it finds the rename. Only then is the lock given back. A read takes no lock.
//!
//! A lock on the file itself would not do: the rename puts another file at its path, which a second
//! writer would lock while the first holds the old one. The lock file is never removed, and holds
//! no byte; a `<name>.next` that an ended process left is emptied by the next write and never read.
//!
//! A call of the file system that fails while the anchor serves, a read or a change of what it
//! holds, answers what [`sorted`] sorts its kind into (P33): unavailable where time clears it, and
//! else unusable for its cause, named by the kind. Where the file is made or opened, a call the
//! file system answers with no room on the volume or in the quota is named, [`Unopened::Full`],
//! and every other failure is unavailable.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use store::kept::anchor as format;
use store::{Anchored, Cause, Code, Error};

use crate::disk::Disk;
use crate::unopened::Unopened;

/// Holds where an anchor's files are: the file, its folder, its lock file and the file it is
/// written to before it is renamed, each in the folder of the file that the path names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Paths {
    /// The anchor's file.
    pub(crate) file: PathBuf,
    /// The folder that holds it.
    pub(crate) folder: PathBuf,
    /// The lock file beside it, `<name>.lock`.
    pub(crate) lock: PathBuf,
    /// The file written before the rename, `<name>.next`.
    pub(crate) next: PathBuf,
}

impl Paths {
    /// Returns the paths of an anchor's file named `name` in `folder`.
    fn beside(folder: PathBuf, name: &std::ffi::OsStr) -> Self {
        let with = |end: &str| {
            let mut beside = name.to_owned();
            beside.push(end);
            folder.join(beside)
        };
        Self {
            file: folder.join(name),
            lock: with(".lock"),
            next: with(".next"),
            folder,
        }
    }
}

/// Returns the paths of an anchor's file at `path`, which need not be there yet, its folder's links
/// followed.
///
/// # Errors
///
/// [`Error::Unavailable`] when the path names no file in a folder, or the folder is missing.
pub(crate) fn placed<D: Disk>(disk: &D, path: &Path) -> Result<Paths, Error> {
    let name = path.file_name().ok_or(Error::Unavailable)?;
    let folder = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        Some(_) | None => Path::new("."),
    };
    let folder = disk.resolve(folder).map_err(|_| Error::Unavailable)?;
    Ok(Paths::beside(folder, name))
}

/// Returns the paths of the anchor's file at `path`, which is there, its links followed, so that a
/// write lands beside the file that a link names and not in place of the link.
///
/// # Errors
///
/// [`Error::Unavailable`] when nothing is at the path, or what is there names no file in a folder.
pub(crate) fn found<D: Disk>(disk: &D, path: &Path) -> Result<Paths, Error> {
    let file = disk.resolve(path).map_err(|_| Error::Unavailable)?;
    let name = file.file_name().ok_or(Error::Unavailable)?.to_owned();
    let folder = file.parent().ok_or(Error::Unavailable)?.to_owned();
    Ok(Paths::beside(folder, &name))
}

/// Returns what a call of the file system that failed with the kind `kind` answers: unavailable
/// where time clears it (a signal, a lock or a call that would wait, memory), and else unusable,
/// named by the kind: a volume or a quota with no room, or a file past its size, as full; a
/// read-only file system as read-only; a file, a folder or a permission missing as unopenable;
/// and any other as an input or output the system failed.
pub(crate) fn sorted(kind: ErrorKind) -> Error {
    let cause = match kind {
        ErrorKind::Interrupted
        | ErrorKind::WouldBlock
        | ErrorKind::TimedOut
        | ErrorKind::ResourceBusy
        | ErrorKind::Deadlock
        | ErrorKind::OutOfMemory => return Error::Unavailable,
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded | ErrorKind::FileTooLarge => Cause::Full,
        ErrorKind::ReadOnlyFilesystem => Cause::ReadOnly,
        ErrorKind::PermissionDenied
        | ErrorKind::NotFound
        | ErrorKind::NotADirectory
        | ErrorKind::IsADirectory
        | ErrorKind::InvalidFilename => Cause::Unopenable,
        ErrorKind::ConnectionRefused
        | ErrorKind::ConnectionReset
        | ErrorKind::HostUnreachable
        | ErrorKind::NetworkUnreachable
        | ErrorKind::ConnectionAborted
        | ErrorKind::NotConnected
        | ErrorKind::AddrInUse
        | ErrorKind::AddrNotAvailable
        | ErrorKind::NetworkDown
        | ErrorKind::BrokenPipe
        | ErrorKind::AlreadyExists
        | ErrorKind::DirectoryNotEmpty
        | ErrorKind::StaleNetworkFileHandle
        | ErrorKind::InvalidInput
        | ErrorKind::InvalidData
        | ErrorKind::WriteZero
        | ErrorKind::NotSeekable
        | ErrorKind::ExecutableFileBusy
        | ErrorKind::CrossesDevices
        | ErrorKind::TooManyLinks
        | ErrorKind::ArgumentListTooLong
        | ErrorKind::Unsupported
        | ErrorKind::UnexpectedEof
        | ErrorKind::Other
        | _ => Cause::Io,
    };
    Error::Unusable(cause(Code::System(kind)))
}

/// Returns what a call of the file system that failed with `failure` answers, as [`sorted`] says.
#[expect(
    clippy::needless_pass_by_value,
    reason = "`map_err` hands each failure over by value, and this is what it is handed to"
)]
fn unusable(failure: io::Error) -> Error {
    sorted(failure.kind())
}

/// Returns what a call of the file system that failed with `failure` answers where the file is
/// made or opened: a volume or a quota with no room, where the system said so, and otherwise
/// unavailable.
#[expect(
    clippy::needless_pass_by_value,
    reason = "`map_err` hands each failure over by value, and this is what it is handed to"
)]
fn opening(failure: io::Error) -> Unopened {
    if matches!(
        failure.kind(),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded
    ) {
        Unopened::Full
    } else {
        Unopened::Anchor(Error::Unavailable)
    }
}

/// Takes the lock at `path`, again where a signal cut the wait short; a failure answers what
/// `failed` makes of it.
fn locked<D: Disk, E>(
    disk: &D,
    path: &Path,
    failed: impl Fn(io::Error) -> E,
) -> Result<D::Lock, E> {
    loop {
        match disk.lock(path) {
            Ok(lock) => return Ok(lock),
            Err(failure) if failure.kind() == ErrorKind::Interrupted => {}
            Err(failure) => return Err(failed(failure)),
        }
    }
}

/// Returns what the anchor's file holds.
///
/// # Errors
///
/// What [`sorted`] answers when the file cannot be read, a file gone among them;
/// [`Error::Unreadable`] when it holds no anchor at this crate's format.
pub(crate) fn held<D: Disk>(disk: &D, paths: &Paths) -> Result<Anchored, Error> {
    let bytes = disk.read(&paths.file).map_err(unusable)?;
    format::read(&bytes)
}

/// Writes the whole file anew: its bytes to the next file, flushed, renamed over the file, and the
/// folder flushed; a failure of a call answers what `failed` makes of it.
fn put<D: Disk, E: From<Error>>(
    disk: &D,
    paths: &Paths,
    held: &Anchored,
    failed: impl Fn(io::Error) -> E,
) -> Result<(), E> {
    let bytes = format::written(held)?;
    let mut next = disk.create(&paths.next).map_err(&failed)?;
    disk.write(&mut next, &bytes).map_err(&failed)?;
    disk.sync(&next).map_err(&failed)?;
    drop(next);
    disk.rename(&paths.next, &paths.file).map_err(&failed)?;
    disk.sync_folder(&paths.folder).map_err(failed)
}

/// Changes what the anchor holds as `how` says of what stands, under the lock, and returns what it
/// holds after; a refusal of `how` writes nothing.
///
/// # Errors
///
/// What `how` answers; what [`sorted`] answers when the lock cannot be taken or a call of the file
/// system fails; [`Error::Unreadable`] when the file holds no anchor.
pub(crate) fn changed<D: Disk>(
    disk: &D,
    paths: &Paths,
    how: impl FnOnce(&Anchored) -> Result<Anchored, Error>,
) -> Result<Anchored, Error> {
    let lock = locked(disk, &paths.lock, unusable)?;
    let next = how(&held(disk, paths)?)?;
    put(disk, paths, &next, unusable)?;
    drop(lock);
    Ok(next)
}

/// Makes a new anchor's file, holding era 0 and nothing else, where nothing is.
///
/// # Errors
///
/// [`Unopened::Full`] when a call of the file system says that the volume or the quota has no
/// room; and [`Unopened::Anchor`] with [`Error::Unavailable`] when something is at the file's path
/// already, which is left as it was, when the lock cannot be taken, or when a call of the file
/// system fails otherwise.
pub(crate) fn made<D: Disk>(disk: &D, paths: &Paths) -> Result<(), Unopened> {
    let lock = locked(disk, &paths.lock, opening)?;
    if disk.exists(&paths.file).map_err(opening)? {
        return Err(Unopened::Anchor(Error::Unavailable));
    }
    put(disk, paths, &Anchored::default(), opening)?;
    drop(lock);
    Ok(())
}

/// Holds that an anchor's file made before can be written beside and holds an anchor at this
/// crate's format: the lock is taken and given back, and the file read.
///
/// # Errors
///
/// [`Unopened::Version`] when the file holds an anchor at another format; [`Unopened::Full`] when
/// the lock's file cannot be made for no room; [`Unopened::Anchor`] with [`Error::Unavailable`]
/// when the lock cannot be taken otherwise or the file read, and with [`Error::Unreadable`] when it
/// holds no anchor.
pub(crate) fn opened<D: Disk>(disk: &D, paths: &Paths) -> Result<(), Unopened> {
    drop(locked(disk, &paths.lock, opening)?);
    let bytes = disk.read(&paths.file).map_err(opening)?;
    let holds = format::numbered(&bytes)?;
    if holds != format::NUMBER {
        return Err(Unopened::Version {
            holds,
            reads: format::NUMBER,
        });
    }
    format::read(&bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests;
