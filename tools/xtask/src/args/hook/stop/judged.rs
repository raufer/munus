// SPDX-License-Identifier: Apache-2.0
//! A tree that was already judged: its identity, and the file that
//! remembers it.
//!
//! The identity is read from git, which is only asked: the checkout, the
//! commit the change is measured from, the head, and for each changed path
//! the id that `git hash-object` gives its content, which stores no
//! object, or that it is deleted. The head is part of it, since a new
//! commit's trailers move the verdict of the stage `known`. Where git
//! cannot give an id, as for a link to a folder, the tree has no identity
//! and is judged each time.
//!
//! The one file, `judged` under the hooks' folder of the checkout's own
//! `target`, the build folder in which `cargo xtask verify --fast` keeps
//! its own, holds the identity of the last tree judged and, on its last
//! line, what was said of it. One identity is enough for every "once": a
//! tree that was told to commit is the same tree at the next stop; once
//! committed, its head has moved, and it is judged again.

use std::path::Path;

use crate::change::checkout;
use crate::context::Changed;
use crate::system::System;

use super::super::git;

/// The file's name.
pub const FILE: &str = "judged";

/// How many paths one call of `git hash-object` is given.
const CHUNK: usize = 500;

/// Returns the identity of the tree at `root`, whose change from `from`
/// holds `paths`; `None` where git cannot give it.
#[must_use]
pub fn identity(system: &dyn System, root: &Path, from: &str, paths: &[Changed]) -> Option<String> {
    let head = checkout::head(system, root)
        .ok()
        .filter(|head| !head.is_empty())?;
    let kept: Vec<&str> = paths
        .iter()
        .filter(|changed| !changed.deleted)
        .map(|changed| changed.path.as_str())
        .collect();
    let mut ids = Vec::new();
    for chunk in kept.chunks(CHUNK) {
        let mut args = vec!["hash-object", "--"];
        args.extend_from_slice(chunk);
        ids.extend(git(system, root, &args)?.lines().map(str::to_owned));
    }
    if ids.len() != kept.len() {
        return None;
    }
    let mut ids = ids.iter();
    let mut lines = vec![
        format!("checkout {}", root.display()),
        format!("base {from}"),
        format!("head {head}"),
    ];
    for changed in paths {
        lines.push(if changed.deleted {
            format!("deleted {}", changed.path)
        } else {
            format!("{} {}", ids.next()?, changed.path)
        });
    }
    Some(lines.join("\n"))
}

/// Returns whether `tree` is the tree that the file under `kept` remembers.
#[must_use]
pub fn remembered(system: &dyn System, kept: &Path, tree: &str) -> bool {
    system
        .read(&kept.join(FILE))
        .ok()
        .and_then(|text| {
            text.trim_end()
                .rsplit_once("\nsaid ")
                .map(|(held, _)| held == tree)
        })
        .unwrap_or(false)
}

/// Writes `tree` and what was `said` of it to the file under `kept`. A
/// file that cannot be written leaves the tree to be judged again.
pub fn remember(system: &dyn System, kept: &Path, tree: &str, said: &str) {
    let _ = system.write(&kept.join(FILE), &format!("{tree}\nsaid {said}\n"));
}
