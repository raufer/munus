// SPDX-License-Identifier: Apache-2.0
//! The storage suite's group of the anchor, on files: each place a new anchor's file of a folder
//! of the test's own, and each handle the anchor opened on it again.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use munus_anchor_file::FileAnchor;
use store::{Capability, Error, Store};
use store_suite::{Factory, anchor};

use crate::{Folder, answered};

/// A factory of anchors' files in a folder of the test's own.
struct Files {
    /// The folder the files are made in.
    folder: Folder,
    /// How many files it made.
    made: AtomicU64,
}

impl Factory for Files {
    type Place = PathBuf;
    type Opened = FileAnchor;

    fn place(&self) -> impl Future<Output = Result<PathBuf, Error>> + Send {
        let made = self.made.fetch_add(1, Ordering::SeqCst);
        let path = self.folder.join(&format!("{made}.anchor"));
        std::future::ready(FileAnchor::new(&path).map(|_| path).map_err(Error::from))
    }

    fn open(&self, place: &PathBuf) -> impl Future<Output = Result<FileAnchor, Error>> + Send {
        std::future::ready(FileAnchor::at(place).map_err(Error::from))
    }

    fn apart<T, W>(&self, work: W) -> impl Future<Output = T> + Send
    where
        T: Send + 'static,
        W: Future<Output = T> + Send + 'static,
    {
        work
    }
}

/// Every clause of the anchor holds on the anchor as a file.
///
/// Scenario: the storage suite's group of the anchor, run whole by its name on new anchors' files,
/// each handle opened again on its file: a new anchor, the rule's cases answered and kept, what
/// reads back on another handle, and a number not below 2^63.
///
/// Expected behavior:
/// - no clause breaks;
/// - no clause is left unrun.
#[test]
fn every_clause_of_the_anchor_holds_on_a_file() {
    let files = Files {
        folder: Folder::new("group"),
        made: AtomicU64::new(0),
    };

    let run = answered(async { Ok(anchor::every(&files).await) }).unwrap();

    assert!(run.broken().is_empty(), "{run}");
    assert_eq!(run.lacked(), [], "{run}");
}

/// The anchor as a file says it lacks failover and a backup, and nothing else.
///
/// Scenario: a new anchor's file, which outlives its process and a power cut and serves several
/// writers on one host, and which no replica or backup holds.
///
/// Expected behavior:
/// - what it lacks is failover and a backup, in the order of the sum.
#[test]
fn the_anchor_as_a_file_lacks_failover_and_a_backup() {
    let folder = Folder::new("lacks");
    let anchor = FileAnchor::new(&folder.join("anchor")).unwrap();

    let lacks = anchor.lacks();

    assert_eq!(lacks, [Capability::Failover, Capability::Backup]);
}
