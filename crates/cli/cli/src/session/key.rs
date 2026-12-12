// SPDX-License-Identifier: Apache-2.0
//! The key a leaf finds its session at: `--key` where a leaf takes one, else `MUNUS_KEY`,
//! else the name of the worktree the leaf runs in, the nearest directory at or above the working
//! directory that holds `.git`, or the working directory itself where none does. And whether the
//! session at a key is the leaf's own: not where `MUNUS_SESSION` is set and the file records
//! another, nor where the key came from a worktree's name and the file records another worktree's
//! path, as a clone of the same name elsewhere would.

use std::path::{Path, PathBuf};

use wire::Text;

use super::file::Session;
use crate::{Error, World};

/// The variable that names a session's key.
pub const KEY: &str = "MUNUS_KEY";

/// The variable a session's start sets, naming that session, which a leaf's session must record.
pub const SESSION: &str = "MUNUS_SESSION";

/// Where a key came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The leaf's `--key`.
    Given,
    /// `MUNUS_KEY`.
    Variable,
    /// The name of the worktree at this path.
    Worktree(PathBuf),
}

/// The key a leaf finds its session at, and where it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    /// The key, as the file's name and the seat's key spell it.
    pub text: Text,
    /// Where it came from.
    pub origin: Origin,
}

/// Returns the worktree the working directory of `world` is in: the nearest directory at or above
/// it that holds `.git`, a directory or a file, or the working directory where none does.
#[must_use]
pub fn worktree(world: &World) -> Option<PathBuf> {
    let directory = world.directory()?;
    Some(
        (directory.ancestors())
            .find(|above| above.join(".git").exists())
            .unwrap_or(directory)
            .to_path_buf(),
    )
}

/// Returns the key of a leaf that runs in `world`, `given` where it took one with `--key`. A key
/// is any text that is not empty: its file's name spells each other letter than a letter or a
/// digit of ASCII, `-`, `_` and a `.` after the first, by its bytes (`Sessions::file`).
///
/// # Errors
///
/// [`Error::Session`] where neither is set and the process has no working directory whose name
/// can be a key, as at the root.
pub fn key(world: &World, given: Option<&str>) -> Result<Key, Error> {
    if let Some(given) = given {
        return Ok(Key {
            text: Text::new(given)?,
            origin: Origin::Given,
        });
    }
    if let Some(set) = world.variable(KEY).filter(|set| !set.is_empty()) {
        return Ok(Key {
            text: Text::new(&set.to_string_lossy())?,
            origin: Origin::Variable,
        });
    }
    let found = worktree(world);
    let name = found
        .as_deref()
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty());
    match (found, name) {
        (Some(path), Some(name)) => Ok(Key {
            text: Text::new(&name)?,
            origin: Origin::Worktree(path),
        }),
        (_, None) | (None, Some(_)) => Err(Error::Session),
    }
}

/// Returns whether `session`, kept at `key`, is the leaf's own in `world`: it records the
/// `MUNUS_SESSION` that is set, where one is; and, where the key came from a worktree's name, that
/// worktree's path.
#[must_use]
pub fn own(world: &World, key: &Key, session: &Session) -> bool {
    let set = world.variable(SESSION).filter(|set| !set.is_empty());
    let same_session = set.is_none_or(|set| session.session.as_deref() == set.to_str());
    let same_worktree = match &key.origin {
        Origin::Worktree(path) => session.worktree.as_deref() == Some(path.as_path()),
        Origin::Given | Origin::Variable => true,
    };
    same_session && same_worktree
}
