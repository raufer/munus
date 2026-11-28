// SPDX-License-Identifier: Apache-2.0
//! The guard before a shell command: it refuses four typed commands, each
//! with the page of the tree that states the rule and the move that is
//! right instead.
//!
//! | Refused | The page that states the rule |
//! |---|---|
//! | a forced push | `CONTRIBUTING.md`, the fifth step of "How a change is made" |
//! | a push to `main` of this repository | `GOVERNANCE.md`, "The rule that guards `main`" |
//! | a merge of a pull request other than by `cargo xtask land` | the root hub |
//! | an approving review | `GOVERNANCE.md`, "Who merges" |
//!
//! Each is a row of [`ROWS`]: what it reads of a command, what the command
//! does, the rule and the move. The typed command is read by the grammar
//! of [`words`]; in each of its commands, leading assignments are skipped,
//! the program is the next word, and only `git` and `gh` are judged, each
//! by its own options as it reads them ([`git`], [`gh`]).
//!
//! It judges a command aimed at this repository, and passes the rest: one
//! typed in a folder outside the checkout, or after a `cd` that leaves it
//! or that it cannot follow; `git -C`, `--git-dir` or `--work-tree` to
//! another place; `gh --repo`, `GH_REPO` or an endpoint naming another
//! repository than `repository` of the root `Cargo.toml`; and a push to
//! `main` of a remote that is not that repository, such as a fork's.
//!
//! It reads the typed command alone, so it passes what it cannot see: a
//! command inside `$( … )`, backticks, `sh -c`, `eval` or `xargs`; one
//! behind `env`, `time`, `sudo` or a shell's `then` and `do`; an option
//! that arrives through a variable; an alias, a function or a script,
//! whose own commands are never typed; `gh api --input`; `git push --all`;
//! and a branch that its configuration sends to `main`. The rule that
//! guards `main` holds those.

pub mod gh;
pub mod git;
pub mod words;

use std::path::{Component, Path, PathBuf};

use crate::system::System;

use super::host::{Event, Host, Reply};

/// Holds one command of what was typed, as a row reads it.
struct Typed<'a> {
    /// The machine.
    system: &'a dyn System,
    /// The checkout.
    root: &'a Path,
    /// The folder the command runs in.
    folder: &'a Path,
    /// The assignments before the program.
    env: Vec<(&'a str, &'a str)>,
    /// The program's name, without its folder.
    program: &'a str,
    /// The words after the program.
    args: &'a [String],
}

/// Holds one refusal.
struct Row {
    /// Returns whether the command is one that the rule refuses.
    reads: fn(&Typed<'_>) -> bool,
    /// What such a command does, as a clause.
    does: &'static str,
    /// The page that states the rule, and what it says.
    rule: &'static str,
    /// The move that is right instead.
    the_move: &'static str,
}

/// The refusals, a row each; the first that reads a command refuses it.
const ROWS: [Row; 4] = [
    Row {
        reads: forces,
        does: "forces a push, which rewrites a branch that has been pushed",
        rule: "`CONTRIBUTING.md`, in the fifth step of \"How a change is made\", says that such a branch is never rebased or force-pushed, so that every commit a read named is still there.",
        the_move: "Bring the branch up to date by a merge instead: `git fetch origin main`, `git merge origin/main`, `git push`.",
    },
    Row {
        reads: pushes_to_main,
        does: "pushes to `main`",
        rule: "`GOVERNANCE.md`, under \"The rule that guards `main`\", says that a change arrives by pull request.",
        the_move: "Put the work on a branch and open a pull request: `git switch -c <branch>`, `git push -u origin <branch>`, `gh pr create --draft --body-file <file>`.",
    },
    Row {
        reads: merges,
        does: "merges a pull request by hand",
        rule: "The root hub, `AGENTS.md`, says that a change reaches `main` by `cargo xtask land`, which merges what its record names, green and up to date.",
        the_move: "Run `cargo xtask land <n> --message <file> --check` from a clean checkout of `main`, then without `--check`.",
    },
    Row {
        reads: approves,
        does: "approves a review",
        rule: "`GOVERNANCE.md`, under \"Who merges\", says that an agent approves no review.",
        the_move: "Post the record as a comment instead: `gh pr comment <n> --body-file <file>`; `answering.md` of the skill `reviewing` gives its form.",
    },
];

/// Answers a shell command that is about to run.
#[must_use]
pub fn answer(system: &dyn System, root: &Path, host: Host) -> Reply {
    let typed = match system.input().and_then(|payload| host.typed(&payload)) {
        Ok(typed) => typed,
        Err(why) => return super::unread(Event::Shell, &why),
    };
    refusal(system, root, Path::new(&typed.cwd), &typed.command).map_or(Reply::Pass, Reply::Agent)
}

/// Returns the refusal of `typed`, a command about to run in `cwd`: the
/// command, what it does, the page that states the rule and the move; or
/// `None` where it passes.
#[must_use]
pub fn refusal(system: &dyn System, root: &Path, cwd: &Path, typed: &str) -> Option<String> {
    let mut folder = lexical(cwd);
    for command in words::commands(typed)? {
        if !folder.starts_with(root) {
            return None;
        }
        let mut rest = command.iter().map(String::as_str);
        let env: Vec<(&str, &str)> = rest
            .by_ref()
            .map_while(|word| word.split_once('=').filter(|(name, _)| named(name)))
            .collect();
        let at = env.len();
        let (Some(program), Some(args)) = (command.get(at), command.get(at + 1..)) else {
            continue;
        };
        if program == "cd" {
            folder = moved(&folder, args)?;
            continue;
        }
        let program = Path::new(program)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(program);
        let typed = Typed {
            system,
            root,
            folder: &folder,
            env,
            program,
            args,
        };
        if let Some(row) = ROWS.iter().find(|row| (row.reads)(&typed)) {
            return Some(format!(
                "`{}` {}. {} {}",
                command.join(" "),
                row.does,
                row.rule,
                row.the_move
            ));
        }
    }
    None
}

/// Returns whether `name` is a variable's name, as a shell reads one before
/// `=`.
fn named(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Returns the folder that `cd` with `args` moves to from `folder`; `None`
/// where it cannot be followed: no folder, a variable, `~` or `-`.
fn moved(folder: &Path, args: &[String]) -> Option<PathBuf> {
    let to = args.iter().find(|word| *word != "--")?;
    if to.starts_with(['-', '~']) || to.contains(['$', '`']) {
        return None;
    }
    Some(lexical(&folder.join(to)))
}

/// Returns `path` with each `.` and `..` taken out, by its text alone.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                out.push(part.as_os_str());
            }
        }
    }
    out
}

/// Returns `owner/name` of a repository's address, in lower case: its last
/// two parts, whatever the host and the protocol.
fn owner_name(address: &str) -> Option<String> {
    let address = address.trim().trim_end_matches('/');
    let address = address.strip_suffix(".git").unwrap_or(address);
    let mut parts = address.rsplit(['/', ':']);
    let (name, owner) = (parts.next()?, parts.next()?);
    (!name.is_empty() && !owner.is_empty()).then(|| format!("{owner}/{name}").to_lowercase())
}

/// Returns `owner/name` of this repository, as `repository` of the root
/// manifest states it.
fn repository(typed: &Typed<'_>) -> Option<String> {
    let manifest = typed.system.read(&typed.root.join("Cargo.toml")).ok()?;
    manifest
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix("repository = \"")?
                .strip_suffix('"')
        })
        .and_then(owner_name)
}

/// Returns the push that `typed` is, with the folder it runs in, where it
/// is a `git push` aimed at this checkout.
fn pushed<'a>(typed: &'a Typed<'_>) -> Option<(PathBuf, git::Push<'a>)> {
    if typed.program != "git" {
        return None;
    }
    let read = git::read(typed.args)?;
    let folder = read
        .folders
        .iter()
        .fold(typed.folder.to_path_buf(), |at, to| lexical(&at.join(to)));
    (read.command == "push" && !read.elsewhere && folder.starts_with(typed.root))
        .then(|| (folder, git::push(read.rest)))
}

/// Returns whether `typed` is a forced push.
fn forces(typed: &Typed<'_>) -> bool {
    pushed(typed).is_some_and(|(_, push)| push.forced.is_some())
}

/// Returns whether `typed` pushes to `main` of this repository: by a
/// refspec, or by naming no branch while `main` is checked out; and the
/// remote it names, `origin` where it names none, is this repository.
fn pushes_to_main(typed: &Typed<'_>) -> bool {
    let Some((folder, push)) = pushed(typed) else {
        return false;
    };
    let to_main = match git::target(&push) {
        git::Target::Main => true,
        git::Target::Other => false,
        git::Target::Head => {
            let branch = ["symbolic-ref", "--quiet", "--short", "HEAD"];
            super::git(typed.system, &folder, &branch).as_deref() == Some("main")
        }
    };
    if !to_main {
        return false;
    }
    let remote = push.remote.unwrap_or("origin");
    let address = if remote.contains(['/', ':']) {
        Some(remote.to_owned())
    } else {
        super::git(
            typed.system,
            &folder,
            &["remote", "get-url", "--push", remote],
        )
    };
    let here = repository(typed);
    here.is_some() && address.as_deref().and_then(owner_name) == here
}

/// Returns the `gh` command that `typed` is, where it is aimed at this
/// repository: it names no other, by `--repo`, `GH_REPO` or an endpoint.
fn asked_of_github(typed: &Typed<'_>) -> Option<gh::Gh> {
    if typed.program != "gh" {
        return None;
    }
    let read = gh::read(typed.args);
    let named = read.repository().or_else(|| {
        typed
            .env
            .iter()
            .find(|(name, _)| *name == "GH_REPO")
            .map(|(_, value)| (*value).to_owned())
    });
    let other = named.is_some_and(|named| owner_name(&named) != repository(typed));
    (!other).then_some(read)
}

/// Returns whether `typed` merges a pull request of this repository.
fn merges(typed: &Typed<'_>) -> bool {
    asked_of_github(typed).is_some_and(|gh| gh.merges())
}

/// Returns whether `typed` approves a review of this repository.
fn approves(typed: &Typed<'_>) -> bool {
    asked_of_github(typed).is_some_and(|gh| gh.approves())
}
