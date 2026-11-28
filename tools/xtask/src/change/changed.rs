// SPDX-License-Identifier: Apache-2.0
//! The changed set: every path that differs from the base, committed or not,
//! and every untracked file that git does not ignore, read from git.
//!
//! The base is `--base REF`, else the first of `origin/main` and `main` that
//! exists, else `HEAD`; the change is measured from the merge base of the base
//! and `HEAD`. Outside a git repository the changed set is unknown, and every
//! stage runs: more than a change needs, never less. `--base` there is refused,
//! since the comparison it asks for cannot be made.

use std::path::Path;

use crate::context::{Change, Changed, Context};
use crate::finding::ToolFailure;
use crate::system::{Invocation, Output, RunError, System};

/// The bases tried in order when `--base` is not given.
const DEFAULT_BASES: [&str; 2] = ["origin/main", "main"];

/// Names the base the command line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Base {
    /// The first of `origin/main`, `main` and `HEAD` that exists.
    Default,
    /// The commit that `--base` names.
    Given(String),
}

/// Returns whether `text` is a commit's full id as git and GitHub write
/// one: forty hexadecimal characters, in lower case. It is the one test of
/// a full id: the workflows' shape asks it of the commit an action is pinned
/// by, and `cargo xtask land` of every id that GitHub gives and of the id a
/// record names, and each needs this rule and no wider one, since an id is
/// compared with what git prints.
#[must_use]
pub fn full_id(text: &str) -> bool {
    text.len() == 40
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Reads the changed set of the repository at `root` against `base`.
///
/// # Errors
///
/// Returns a [`ToolFailure`] of `git` when `--base` cannot be honoured, or
/// when git fails inside a repository.
pub fn read(system: &dyn System, root: &Path, base: &Base) -> Result<Change, ToolFailure> {
    if let Some(why) = outside(system, root) {
        return match base {
            Base::Default => Ok(Change::Unknown(why)),
            Base::Given(name) => Err(ToolFailure::new(
                "git",
                &format!("`--base {name}` asks for a comparison with git. {why}"),
                "Run `cargo xtask verify` without `--base` to run every stage, or run it in a git checkout.",
            )),
        };
    }
    let Some((name, sha)) = named(system, root, base)? else {
        // A repository with no commit: every file it would track is new.
        let all = run_git(
            system,
            root,
            &[
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ],
        )?;
        let paths = untracked(&all.stdout);
        return Ok(Change::Known {
            base: "HEAD".to_owned(),
            from: "no commit".to_owned(),
            paths,
        });
    };
    let merge_base = Invocation::new("git", &["merge-base", &sha, "HEAD"], root);
    let from = match system.run(&merge_base) {
        Ok(output) if output.succeeded() => output.stdout.trim().to_owned(),
        // Unrelated histories have no merge base; the base itself is then
        // what the change is measured from.
        Ok(_) | Err(_) => sha,
    };
    let tracked = run_git(
        system,
        root,
        &[
            "diff",
            "--name-status",
            "-z",
            "--no-renames",
            "--relative",
            &from,
        ],
    )?;
    let others = run_git(
        system,
        root,
        &["ls-files", "-z", "--others", "--exclude-standard"],
    )?;
    let mut paths = name_status(&tracked.stdout);
    paths.extend(untracked(&others.stdout));
    paths.sort();
    paths.dedup();
    let from = from.chars().take(12).collect();
    Ok(Change::Known {
        base: name,
        from,
        paths,
    })
}

/// Why the changed set cannot be read at `root`, or `None` inside a git
/// repository.
fn outside(system: &dyn System, root: &Path) -> Option<String> {
    match system.run(&Invocation::new(
        "git",
        &["rev-parse", "--show-toplevel"],
        root,
    )) {
        Ok(output) if output.succeeded() => None,
        Ok(_) => Some(format!(
            "`{}` is not in a git repository, so the changed set is unknown.",
            root.display()
        )),
        Err(RunError::NotFound) => Some(
            "The program `git` was not found on `PATH`, so the changed set is unknown.".to_owned(),
        ),
        Err(RunError::Refused(why)) => Some(format!(
            "The program `git` could not start ({why}), so the changed set is unknown."
        )),
    }
}

/// The base's name and commit; none in a repository with no commit.
fn named(
    system: &dyn System,
    root: &Path,
    base: &Base,
) -> Result<Option<(String, String)>, ToolFailure> {
    match base {
        Base::Given(name) => {
            let found = commit(system, root, name)?.ok_or_else(|| {
                ToolFailure::new(
                    "git",
                    &format!("`--base {name}` names no commit."),
                    "Name a branch, a tag or a commit that `git rev-parse` knows, such as `--base main`.",
                )
            })?;
            Ok(Some((name.clone(), found)))
        }
        Base::Default => default_base(system, root),
    }
}

/// The first default base that names a commit, with its commit; `HEAD` when
/// neither exists; none in a repository with no commit.
fn default_base(system: &dyn System, root: &Path) -> Result<Option<(String, String)>, ToolFailure> {
    for name in DEFAULT_BASES.iter().chain(&["HEAD"]) {
        if let Some(sha) = commit(system, root, name)? {
            return Ok(Some(((*name).to_owned(), sha)));
        }
    }
    Ok(None)
}

/// The commit that `name` names, if any.
fn commit(system: &dyn System, root: &Path, name: &str) -> Result<Option<String>, ToolFailure> {
    let asked = format!("{name}^{{commit}}");
    let output = system
        .run(&Invocation::new(
            "git",
            &["rev-parse", "--verify", "--quiet", &asked],
            root,
        ))
        .map_err(|_| git_failed("rev-parse", None))?;
    Ok(output.succeeded().then(|| output.stdout.trim().to_owned()))
}

fn run_git(system: &dyn System, root: &Path, args: &[&str]) -> Result<Output, ToolFailure> {
    let command = args.first().copied().unwrap_or_default();
    let output = system
        .run(&Invocation::new("git", args, root))
        .map_err(|_| git_failed(command, None))?;
    if output.succeeded() {
        Ok(output)
    } else {
        Err(git_failed(command, Some(&output)))
    }
}

fn git_failed(command: &str, output: Option<&Output>) -> ToolFailure {
    let said = output.map_or_else(String::new, |output| {
        format!(" It printed: {}", output.last_words())
    });
    ToolFailure::new(
        "git",
        &format!("`git {command}` failed while the changed set was read.{said}"),
        &format!(
            "Run `git {command}` in the repository to read its error, and correct what stops it."
        ),
    )
}

/// Reads `git diff --name-status -z --no-renames`: a status, then a path.
#[must_use]
pub fn name_status(text: &str) -> Vec<Changed> {
    let fields: Vec<&str> = text.split('\0').filter(|field| !field.is_empty()).collect();
    fields
        .chunks(2)
        .filter_map(|pair| match pair {
            [status, path] => Some(Changed {
                path: (*path).to_owned(),
                deleted: status.starts_with('D'),
            }),
            _ => None,
        })
        .collect()
}

/// Returns the paths that a lint over the tree's files judges: each path of
/// the change that it does not delete ([`Context::against`]), or every file
/// that git tracks or would track at the root when the change is unknown.
#[must_use]
pub fn judged(context: &Context, system: &dyn System) -> Vec<String> {
    match context.against() {
        Change::Known { paths, .. } => paths
            .iter()
            .filter(|changed| !changed.deleted)
            .map(|changed| changed.path.clone())
            .collect(),
        Change::Unknown(_) => tracked(context, system),
    }
}

/// Every file that git tracks, or would track, at the root; none outside a
/// git repository.
fn tracked(context: &Context, system: &dyn System) -> Vec<String> {
    let invocation = Invocation::new(
        "git",
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
        &context.root,
    );
    system
        .run(&invocation)
        .ok()
        .filter(Output::succeeded)
        .map_or_default(|output| {
            untracked(&output.stdout)
                .into_iter()
                .map(|changed| changed.path)
                .collect()
        })
}

/// Reads `git ls-files -z`: one path a field, none of them deleted.
#[must_use]
pub fn untracked(text: &str) -> Vec<Changed> {
    text.split('\0')
        .filter(|field| !field.is_empty())
        .map(|path| Changed {
            path: path.to_owned(),
            deleted: false,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Change, Changed, name_status, untracked};

    fn kept(path: &str) -> Changed {
        Changed {
            path: path.to_owned(),
            deleted: false,
        }
    }

    fn deleted(path: &str) -> Changed {
        Changed {
            path: path.to_owned(),
            deleted: true,
        }
    }

    /// Each status and path that git names make one changed path.
    ///
    /// Scenario: what `git diff --name-status -z` prints for three paths:
    /// `tools/xtask/src/lib.rs` changed, `models/a/old.py` deleted, and
    /// `a b.md`, whose name holds a space, added.
    ///
    /// Expected behavior:
    /// - the changed paths are those three, in that order, the second deleted
    ///   and the others kept, and `a b.md` whole.
    #[test]
    fn a_status_and_a_path_make_one_changed_path() {
        let text = "M\0tools/xtask/src/lib.rs\0D\0models/a/old.py\0A\0a b.md\0";

        assert_eq!(
            name_status(text),
            [
                kept("tools/xtask/src/lib.rs"),
                deleted("models/a/old.py"),
                kept("a b.md"),
            ]
        );
    }

    /// Each untracked file that git names is a changed path.
    ///
    /// Scenario: what git prints for two untracked files, `x.py` and `d/y.rs`,
    /// each ended by a zero byte; and what it prints for none.
    ///
    /// Expected behavior:
    /// - the two files are two changed paths, kept and in that order;
    /// - the empty text gives no changed path.
    #[test]
    fn an_untracked_file_is_a_changed_path() {
        assert_eq!(untracked("x.py\0d/y.rs\0"), [kept("x.py"), kept("d/y.rs")]);
        assert_eq!(untracked(""), []);
    }

    /// A change that is not known touches every path, and an empty one touches
    /// none.
    ///
    /// Scenario: a change that cannot be read because the folder is not a
    /// repository, and a change against `main` that holds no path.
    ///
    /// Expected behavior:
    /// - the unknown change touches `models/a/` and is not empty;
    /// - the empty change touches nothing under `models/a/` and is empty;
    /// - a stage that watches `models/a` says, of the empty change,
    ///   ``Nothing changed against `main`.``.
    #[test]
    fn an_unknown_change_touches_everything_and_an_empty_one_nothing() {
        let unknown = Change::Unknown("Not a repository.".to_owned());
        let empty = Change::Known {
            base: "main".to_owned(),
            from: "abc".to_owned(),
            paths: Vec::new(),
        };

        assert!(unknown.touches("models/a/") && !unknown.is_empty());
        assert!(!empty.touches("models/a/") && empty.is_empty());
        assert_eq!(
            empty.untouched("nothing under `models/a`"),
            "Nothing changed against `main`."
        );
    }
}
