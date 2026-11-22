// SPDX-License-Identifier: Apache-2.0
//! The anchor as a file, on files: the storage suite's group of the anchor, what making and opening
//! a file answer, two writers on one file, and a file reached by a link. These tests are the
//! anchor's on a file: what they hold is what a file does, so they reach the file system, each in
//! a folder of its own.

#[cfg(test)]
mod group;
#[cfg(test)]
mod opened;
#[cfg(test)]
mod writers;

#[cfg(test)]
use std::path::{Path, PathBuf};

#[cfg(test)]
use munus_anchor_file::FileAnchor;
#[cfg(test)]
use store::Error;

/// A folder of one test's own under the system's folder for temporary files, removed with what it
/// holds when it is dropped.
#[cfg(test)]
struct Folder {
    /// Its path.
    at: PathBuf,
}

#[cfg(test)]
impl Folder {
    /// Returns the folder of the test named `word`, apart from every other process's.
    fn new(word: &str) -> Self {
        let at =
            std::env::temp_dir().join(format!("munus-anchor-file-{}-{word}", std::process::id()));
        // What a test of this process left behind is taken over.
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(&at).unwrap();
        Self { at }
    }

    /// Returns the path of a name in the folder.
    fn join(&self, name: &str) -> PathBuf {
        self.at.join(name)
    }
}

#[cfg(test)]
impl Drop for Folder {
    fn drop(&mut self) {
        // A folder that cannot be removed is left to the system's own clearing.
        let _ = std::fs::remove_dir_all(&self.at);
    }
}

/// Returns what an anchor's call answered at its first poll, at which every one answers.
#[cfg(test)]
fn answered<T>(call: impl Future<Output = Result<T, Error>>) -> Result<T, Error> {
    use std::task::{Context, Poll, Waker};

    let mut call = std::pin::pin!(call);
    let polled = call.as_mut().poll(&mut Context::from_waker(Waker::noop()));
    let Poll::Ready(answer) = polled else {
        panic!("an anchor's call answers at its first poll");
    };
    answer
}

/// Returns a new anchor's file named `name` in a folder, and the anchor.
#[cfg(test)]
fn made(folder: &Folder, name: &str) -> (PathBuf, FileAnchor) {
    let path = folder.join(name);
    let anchor = FileAnchor::new(&path).unwrap();
    (path, anchor)
}

/// Returns the bytes of the file at a path.
#[cfg(test)]
fn bytes(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap()
}
