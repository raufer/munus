// SPDX-License-Identifier: Apache-2.0
//! The workspace this tool was built from, the folder it answers from, and
//! whether it is older than its sources.
//!
//! The workspace is fixed when the tool is compiled. Every event compares
//! it with the folder the host's session started in, as text less a last
//! `/`; where they differ the tool says nothing and starts nothing. So a
//! tool built from a change's clone never answers for another checkout. A
//! folder reached under another spelling, through a link, is silent too.
//!
//! The tool that answers a session's hooks is the one in the checkout's own
//! `target`, and no other: the settings' line reads that folder alone, and
//! so does this module. A build folder named by `CARGO_TARGET_DIR`, or in
//! cargo's own configuration, is seen by neither: a tool built there
//! answers no hook. What the hooks remember lies under the same `target`.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::system::System;

use super::host::{Host, TARGET};

/// The tool's own folder, from the workspace's root.
pub const HOME: &str = "tools/xtask";

/// What a start says of a tool that is older than its sources.
pub const STALE: &str = "The tool that answers this checkout's hooks, `target/debug/xtask`, is older than its sources under `tools/xtask`. `cargo xtask` builds it again where no other build folder is set, and so does a stop that runs the lints.";

/// Returns the root of the workspace this tool was built from.
#[must_use]
pub fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .map_or_else(PathBuf::new, Path::to_path_buf)
}

/// Returns the folder the host's session started in, where it is the
/// workspace this tool was built from.
#[must_use]
pub fn project(system: &dyn System, host: Host) -> Option<PathBuf> {
    let folder = system.var(host.project())?;
    let folder = Path::new(folder.trim_end_matches('/'));
    (folder == workspace()).then(|| folder.to_path_buf())
}

/// Returns the build folder of the checkout at `root` whose tool answers
/// its hooks: its own `target`, whatever build folder the session names.
#[must_use]
pub fn target(root: &Path) -> PathBuf {
    root.join(TARGET)
}

/// Returns the folder where the hooks keep what they remember.
#[must_use]
pub fn kept(root: &Path) -> PathBuf {
    target(root).join("xtask").join("hook")
}

/// Returns whether the built tool is older than a file of its sources, of
/// its manifest or of the lockfile: cargo's own test of a build that is
/// due. A tool whose time cannot be read is not called old.
#[must_use]
pub fn stale(system: &dyn System, root: &Path) -> bool {
    let program = target(root).join("debug").join("xtask");
    let Some(built) = system.modified(&program) else {
        return false;
    };
    let home = root.join(HOME);
    let newest = [home.join("Cargo.toml"), root.join("Cargo.lock")]
        .iter()
        .filter_map(|file| system.modified(file))
        .chain(newest(system, &home.join("src")))
        .max();
    newest.is_some_and(|written| written > built)
}

/// Returns the latest time a file under `folder` was written.
fn newest(system: &dyn System, folder: &Path) -> Option<SystemTime> {
    system
        .list(folder)
        .iter()
        .filter_map(|entry| system.modified(entry).max(newest(system, entry)))
        .max()
}
