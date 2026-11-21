// SPDX-License-Identifier: Apache-2.0
//! A folder the crate's own tests keep their files in, under the system's folder for temporary
//! files, removed with everything in it once the test drops it. These tests are the store's on a
//! file: what they hold is what a file and a process do, so they are not tests with no input or
//! output, and only they reach the file system.

use std::path::PathBuf;

/// Holds a folder of a test's own, removed when it is dropped.
#[derive(Debug)]
pub(crate) struct Scratch(PathBuf);

impl Scratch {
    /// Returns a new folder for the test named `word`, apart from every other process's.
    pub(crate) fn new(word: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("munus-store-{}-{word}", std::process::id()));
        // A folder a test of this process left behind is taken over.
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    /// Returns the path of a file in the folder.
    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A folder that cannot be removed is left to the system's own clearing of its temporary
        // files; nothing a test holds depends on it.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
