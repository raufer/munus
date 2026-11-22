// SPDX-License-Identifier: Apache-2.0
//! The anchor as a file: [`FileAnchor::new`] makes it, [`FileAnchor::at`] opens one made before,
//! and the anchor's three calls read and write it, as `write` says.

use std::future::ready;
use std::path::Path;

use store::{Advance, Anchor, Anchored, Capability, Checkpoint, Error, Store};

use crate::disk::Os;
use crate::unopened::Unopened;
use crate::write::{self, Paths};

/// Keeps an anchor in one file, beside which it keeps `<name>.lock` and `<name>.next`.
///
/// Every call reads the file as it stands, so several processes on one host may hold the same
/// anchor: the lock orders their writes, and a refused one writes nothing. A call does its work
/// when it is made, on the caller's thread, as the anchor in memory does, and blocks while another
/// holds the lock: a host calls it where it may block. A holder that is stopped, and not ended,
/// holds every writer until it goes on.
///
/// # Examples
///
/// ```no_run
/// use std::path::Path;
///
/// use munus_anchor_file::FileAnchor;
///
/// let made = FileAnchor::new(Path::new("anchor"))?;
/// let again = FileAnchor::at(Path::new("anchor"))?;
/// # Ok::<(), munus_anchor_file::Unopened>(())
/// ```
#[derive(Debug)]
pub struct FileAnchor {
    /// Where its files are.
    paths: Paths,
}

impl FileAnchor {
    /// Returns a new anchor's file at `path`, holding era 0 and nothing else, in a folder that is
    /// there.
    ///
    /// # Errors
    ///
    /// [`Unopened::Anchor`] with [`Error::Unavailable`] when anything is at `path` already, which
    /// is left as it was, when the folder is missing or cannot be written in, or when a call of
    /// the file system fails.
    pub fn new(path: &Path) -> Result<Self, Unopened> {
        let paths = write::placed(&Os, path)?;
        write::made(&Os, &paths)?;
        Ok(Self { paths })
    }

    /// Returns the anchor's file at `path`, made before: a missing file is never made again, since
    /// it would read as a new anchor and hide a restore that brought an old store back. A link is
    /// followed once, here, so that every write lands beside the file it names.
    ///
    /// # Errors
    ///
    /// [`Unopened::Version`] when the file holds an anchor at another format;
    /// [`Unopened::Anchor`] with [`Error::Unavailable`] when the file is missing or its folder
    /// cannot be written in, and with [`Error::Unreadable`] when the file holds no anchor.
    pub fn at(path: &Path) -> Result<Self, Unopened> {
        let paths = write::found(&Os, path)?;
        write::opened(&Os, &paths)?;
        Ok(Self { paths })
    }
}

impl Anchor for FileAnchor {
    fn read(&self) -> impl Future<Output = Result<Anchored, Error>> + Send {
        ready(write::held(&Os, &self.paths))
    }

    fn advance(&self, to: Advance) -> impl Future<Output = Result<Anchored, Error>> + Send {
        ready(write::changed(&Os, &self.paths, |held| held.advanced(&to)))
    }

    fn record(
        &self,
        checkpoint: Checkpoint,
    ) -> impl Future<Output = Result<Anchored, Error>> + Send {
        ready(write::changed(&Os, &self.paths, |held| {
            held.recorded(checkpoint)
        }))
    }
}

impl Store for FileAnchor {
    /// Returns what an anchor as a file lacks: a replica, and a backup, which is the point of it.
    /// It outlives its process and a power cut, and serves several writers on one host.
    fn lacks(&self) -> &[Capability] {
        &[Capability::Failover, Capability::Backup]
    }
}
