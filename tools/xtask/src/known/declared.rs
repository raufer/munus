// SPDX-License-Identifier: Apache-2.0
//! Which file a `mod <name>;` names, and which files a change leaves with no
//! `mod` line that stands: their tests are no longer compiled, though no line
//! of them changed.
//!
//! **The file of a declared `mod`** is `<name>.rs` or `<name>/mod.rs`. It lies
//! beside the declaring file when that is `mod.rs`, `lib.rs` or `main.rs`, or
//! a target's root by its place in its crate (a file of `tests/`, `benches/`,
//! `examples/` or `src/bin/`); else in the folder of the declaring file's own
//! name, or beside it when that folder holds neither.
//!
//! **A line is taken away** when the change removes it, marks it to be
//! skipped where the base does not, or deletes the file that holds it. The
//! file it named is left without a line unless a file of the change still
//! declares it: one that the base holds and that is not itself left without
//! a line, one that the change adds and that is a root by its place, one
//! declared by such a file, or one that takes the place of a file that the
//! change deletes, `<name>.rs` for `<name>/mod.rs` or the reverse. So a root
//! of tests renamed out of its place takes the files it declares with it, and
//! a `mod.rs` renamed to the file of its folder's name does not. Every file
//! left without a line takes the files it declares in turn.
//!
//! **Only a line in the file itself counts,** on both sides: one moved into a
//! `mod` with a body, or into a function's body, is taken away.
//!
//! **A file where cargo runs no test declares nothing of its own:**
//! `build.rs`, and a file of `examples/` or `benches/`.
//!
//! **What this does not read** is a file that the change does not touch, so
//! a finding says that the tests "may not be compiled".

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::context::Context;
use crate::finding::Outcome;
use crate::known::facts::{Declared, Facts};
use crate::known::reader::Reader;

/// Holds the folder of each crate of the workspace, by which a file is a
/// target's root or not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Roots {
    folders: Vec<String>,
}

impl Roots {
    /// Returns the crates' folders that the context names.
    #[must_use]
    pub fn new(context: &Context) -> Self {
        Self {
            folders: context
                .packages
                .iter()
                .map(|package| {
                    package
                        .manifest
                        .trim_end_matches("Cargo.toml")
                        .trim_end_matches('/')
                        .to_owned()
                })
                .collect(),
        }
    }

    /// The place of the file at `path` in the crate nearest to it; none when
    /// no crate holds it.
    fn place<'a>(&self, path: &'a str) -> Option<&'a str> {
        self.folders
            .iter()
            .filter_map(|folder| {
                if folder.is_empty() {
                    Some(path)
                } else {
                    path.strip_prefix(folder.as_str())?.strip_prefix('/')
                }
            })
            .min_by_key(|inner| inner.len())
    }

    /// Returns whether cargo runs no test of the file at `path` by default,
    /// by its place in its crate.
    #[must_use]
    pub fn untested(&self, path: &str) -> bool {
        self.place(path).is_some_and(|inner| {
            inner == "build.rs" || inner.starts_with("examples/") || inner.starts_with("benches/")
        })
    }

    /// Returns whether the file at `path` is a target's root by its place in
    /// its crate: `src/lib.rs`, `src/main.rs`, `build.rs`, or `<name>.rs` or
    /// `<name>/main.rs` in `tests/`, `benches/`, `examples/` or `src/bin/`.
    #[must_use]
    pub fn is_root(&self, path: &str) -> bool {
        let Some(inner) = self.place(path) else {
            return false;
        };
        if matches!(inner, "src/lib.rs" | "src/main.rs" | "build.rs") {
            return true;
        }
        ["tests/", "benches/", "examples/", "src/bin/"]
            .iter()
            .filter_map(|place| inner.strip_prefix(place))
            .any(|rest| match rest.split_once('/') {
                None => std::path::Path::new(rest)
                    .extension()
                    .is_some_and(|extension| extension == "rs"),
                Some((_, file)) => file == "main.rs",
            })
    }
}

/// Names how a change takes a `mod` line away.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Taken {
    /// The change removes the line from its file.
    Removed,
    /// The change deletes the file that holds the line.
    Deleted,
    /// The change marks the line to be skipped.
    Skipped,
}

/// Holds a `mod` line that a change takes away: its name, the file that
/// held it, and how it was taken.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unhooked {
    /// The `mod`'s name.
    pub name: String,
    /// The file that declares it, or declared it.
    pub parent: String,
    /// How the change takes the line away.
    pub how: Taken,
}

/// Returns the files that `name` may be when `parent` declares it, in
/// groups: the first group that holds a file is the place.
#[must_use]
pub fn places(roots: &Roots, parent: &str, name: &str) -> Vec<Vec<String>> {
    let (folder, file) = parent.rsplit_once('/').unwrap_or(("", parent));
    let under = |folder: &str| {
        let join = |file: String| {
            if folder.is_empty() {
                file
            } else {
                format!("{folder}/{file}")
            }
        };
        vec![join(format!("{name}.rs")), join(format!("{name}/mod.rs"))]
    };
    if matches!(file, "mod.rs" | "lib.rs" | "main.rs") || roots.is_root(parent) {
        return vec![under(folder)];
    }
    let stem = file.strip_suffix(".rs").unwrap_or(file);
    let own = if folder.is_empty() {
        stem.to_owned()
    } else {
        format!("{folder}/{stem}")
    };
    vec![under(&own), under(folder)]
}

/// Returns each `mod <name>;` of `base` that `head` removes or marks to be
/// skipped where the base does not. Lines are matched by name, two of one
/// name in their order, among those that stand in the file itself.
#[must_use]
pub fn unhooked(parent: &str, base: &Facts, head: &Facts) -> Vec<Unhooked> {
    let mut left: Vec<&Declared> = head.declared.iter().filter(|now| !now.nested).collect();
    let mut found = Vec::new();
    for was in base.declared.iter().filter(|was| !was.nested) {
        let at = left.iter().position(|now| now.name == was.name);
        let how = match at.map(|at| left.remove(at)) {
            None => Taken::Removed,
            Some(now) if now.skipped && !was.skipped => Taken::Skipped,
            Some(_) => continue,
        };
        found.push(Unhooked {
            name: was.name.clone(),
            parent: parent.to_owned(),
            how,
        });
    }
    found
}

/// Returns each file that the change leaves with no `mod` line that stands,
/// with the line that it lost, the files it declares in turn among them.
/// The reader holds both sides of each changed file that the base holds;
/// `deleted` are the files the change deletes, `added` those it adds.
///
/// # Errors
///
/// Returns the failure of git or of ast-grep, when a file cannot be read.
pub fn orphaned(
    reader: &mut Reader<'_>,
    roots: &Roots,
    deleted: &[&str],
    added: &[String],
) -> Result<BTreeMap<String, Unhooked>, Outcome> {
    let mut lines = Vec::new();
    for (path, base) in &reader.base {
        if deleted.contains(&path.as_str()) {
            lines.extend(
                base.declared
                    .iter()
                    .filter(|was| !was.nested)
                    .map(|was| Unhooked {
                        name: was.name.clone(),
                        parent: path.clone(),
                        how: Taken::Deleted,
                    }),
            );
        } else if let Some(now) = reader.head.get(path) {
            lines.extend(unhooked(path, base, now));
        }
    }
    if lines.is_empty() {
        return Ok(BTreeMap::new());
    }
    reader.added(added)?;
    let modified: BTreeSet<String> = reader
        .head
        .keys()
        .filter(|path| reader.base.contains_key(*path))
        .cloned()
        .collect();
    let mut barred = BTreeSet::new();
    loop {
        let kept = kept(reader, roots, &modified, deleted, &barred);
        let dead = follow(reader, roots, &lines, &kept)?;
        let before = barred.len();
        barred.extend(dead.keys().cloned());
        if barred.len() == before {
            return Ok(dead);
        }
    }
}

/// The file that the same `mod` line names in its other form: `name/mod.rs`
/// for `name.rs`, and the reverse.
fn twin(path: &str) -> Option<String> {
    match path.strip_suffix("/mod.rs") {
        Some(folder) => Some(format!("{folder}.rs")),
        None => path
            .strip_suffix(".rs")
            .map(|stem| format!("{stem}/mod.rs")),
    }
}

/// The files that a file of the change still declares: from each file that
/// the base holds, each root that the change adds, each file that takes a
/// deleted file's place, and each file declared by one of these; none of
/// `barred`, the files left without a line so far, and no file where cargo
/// runs no test.
fn kept(
    reader: &Reader<'_>,
    roots: &Roots,
    modified: &BTreeSet<String>,
    deleted: &[&str],
    barred: &BTreeSet<String>,
) -> BTreeSet<String> {
    let replaced = |path: &str| {
        twin(path).filter(|twin| deleted.contains(&twin.as_str()) && !barred.contains(twin))
    };
    let mut alive: BTreeSet<String> = reader
        .head
        .keys()
        .filter(|path| !barred.contains(*path) && !roots.untested(path))
        .filter(|path| modified.contains(*path) || roots.is_root(path) || replaced(path).is_some())
        .cloned()
        .collect();
    let mut kept = BTreeSet::new();
    let mut work: Vec<String> = alive.iter().cloned().collect();
    while let Some(parent) = work.pop() {
        let lines = reader
            .head
            .get(&parent)
            .map_or(&[][..], |facts| &facts.declared);
        for line in lines.iter().filter(|line| !line.nested) {
            // A file that takes a deleted file's place is held to that
            // file's lines.
            let before = replaced(&parent).unwrap_or_else(|| parent.clone());
            let was_skipped = reader.base.get(&before).is_some_and(|facts| {
                facts
                    .declared
                    .iter()
                    .any(|was| !was.nested && was.name == line.name && was.skipped)
            });
            if line.skipped && !was_skipped {
                continue;
            }
            let place = places(roots, &parent, &line.name)
                .into_iter()
                .map(|group| group.into_iter().filter(|file| reader.exists(file)))
                .map(Iterator::collect::<Vec<String>>)
                .find(|group| !group.is_empty());
            for file in place.unwrap_or_default() {
                kept.insert(file.clone());
                if reader.head.contains_key(&file)
                    && !barred.contains(&file)
                    && alive.insert(file.clone())
                {
                    work.push(file);
                }
            }
        }
    }
    kept
}

/// Each file that `lines` named and that `kept` does not hold, read at the
/// base, and each file that such a file declares in turn, with the line that
/// the first of them lost.
fn follow(
    reader: &mut Reader<'_>,
    roots: &Roots,
    lines: &[Unhooked],
    kept: &BTreeSet<String>,
) -> Result<BTreeMap<String, Unhooked>, Outcome> {
    let mut dead = BTreeMap::new();
    let mut work: VecDeque<(String, String, Unhooked)> = lines
        .iter()
        .map(|line| (line.parent.clone(), line.name.clone(), line.clone()))
        .collect();
    while let Some((parent, name, line)) = work.pop_front() {
        let mut place = Vec::new();
        for group in places(roots, &parent, &name) {
            place = reader.at_base(&group)?;
            if !place.is_empty() {
                break;
            }
        }
        for file in place {
            if kept.contains(&file) || dead.contains_key(&file) {
                continue;
            }
            dead.insert(file.clone(), line.clone());
            let inner: Vec<String> = reader.base.get(&file).map_or_else(Vec::new, |facts| {
                facts
                    .declared
                    .iter()
                    .filter(|inner| !inner.nested)
                    .map(|inner| inner.name.clone())
                    .collect()
            });
            work.extend(
                inner
                    .into_iter()
                    .map(|name| (file.clone(), name, line.clone())),
            );
        }
    }
    Ok(dead)
}
