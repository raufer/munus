// SPDX-License-Identifier: Apache-2.0
//! The guard before a shell command: it refuses four typed commands, each
//! as a finding under the id `hook`, at the page of the tree that states the
//! rule, whose fix is the move that is right instead.
//!
//! | Refused | The page that states the rule |
//! |---|---|
//! | a forced push | `CONTRIBUTING.md`, the fifth step of "How a change is made" |
//! | a push to `main` of this repository | `GOVERNANCE.md`, "The rule that guards `main`" |
//! | a merge of a pull request other than by `cargo xtask land` | the root hub |
//! | an approving review | `GOVERNANCE.md`, "Who merges" |
//!
//! Each is a row of `ROWS`: what it reads of a command, what the command
//! does, the place of its rule and the move. The place is one of those that
//! `land`'s refusals stand at too, a page and the page's own words by which
//! its line is found (`land/places.rs`): a refusal says what the command
//! does and the move, and restates no sentence of a page.
//!
//! **What the guard reads.** It reads the typed text once, by the shell's
//! tokens: words, with their quotes and substitutions whole; operators;
//! comments; heredocs ([`words`]). That gives simple commands, and it
//! judges every one whose first word after its assignments is `git` or
//! `gh`, as that program reads its options and its refspecs ([`git`],
//! [`gh`]). It follows the folder only through `cd` to a literal folder,
//! after the two options that POSIX gives `cd` and that bash and zsh both
//! take, `-L` and `-P`, alone or in one word; at any other option of `cd`
//! it stops reading. It follows the aim only through what is set on that
//! command itself: `-C`,
//! `--git-dir`, `--work-tree`, `--repo`, and their variables as
//! assignments of that command, each resolved by one function, `aim`. Any
//! other first word, a builtin of the shell among them, is a command like
//! any other: it is not judged, and the reading goes on to the next
//! command.
//!
//! **Where it stops reading.** At a parenthesis, and at a grammar word of
//! the shell, which is a word that bash or zsh reserves and that is no
//! builtin of either, such as `if`, `for`, `{`, `!` and `time`
//! ([`grammar::WORDS`]), where the word is typed plain: in quotes or behind
//! a backslash it is a command's name to both shells, and is read as one.
//! It stops in the same way where it cannot read on, at a quote or a
//! substitution that never closes. What it read whole before that place is
//! judged, and the rest of the text passes. After an assignment zsh still
//! reserves such a word and bash does not, so bash runs `time` of
//! `X=1 time git push --force` as a program: the guard stops there, by the
//! rule, and that push passes.
//!
//! **Its limit.** A line that aims itself elsewhere by `pushd`, or by an
//! `export` or an assignment on an earlier command, is judged as if it had
//! not, and may be refused.
//!
//! **What it does not read** is what that rule leaves out. A command that
//! is no simple command of the typed text: one inside a substitution or a
//! quoted script, and a script's, an alias's or a function's own. A
//! command behind another word, such as `command`, `exec`, `env`, `nohup`,
//! `sudo` or `eval`, since its first word is not `git` or `gh`. Every
//! command from the place at which the reading stopped. A word that the
//! shell expands. And what git and `gh` take from elsewhere than their
//! words: their configuration, the environment, a file given as input, the
//! refs that an option such as `--all` names. A command aimed at another
//! place passes: one typed outside the checkout, or led out of it by `cd`,
//! with every command after it; `gh` for another repository than
//! `repository` of the root `Cargo.toml`, named as `gh` reads it, by the
//! last `--repo` or else by `GH_REPO`, an empty one being none; and a push
//! to `main` of a remote
//! that is not that repository, such as a fork's. The rule that guards
//! `main` holds all of those: the guard is no gate.

pub mod gh;
pub mod git;
pub mod grammar;
pub mod words;

use std::path::{Component, Path, PathBuf};

use crate::args::land::places::{self, Pages, Place};
use crate::change::checkout;
use crate::changed::MAIN;
use crate::finding::Finding;
use crate::finding::lints::Staged;
use crate::system::System;

use self::words::Word;
use super::host::{Event, Host, Reply};

/// Names what a command aimed at this repository asks.
enum Asks<'a> {
    /// A push that sends something, from the folder git runs it in.
    Push(PathBuf, git::Push<'a>),
    /// Something of GitHub, through `gh`.
    Github(gh::Gh),
}

/// Holds one simple command aimed at this repository, as a row reads it.
struct Aimed<'a> {
    /// The machine.
    system: &'a dyn System,
    /// The checkout.
    root: &'a Path,
    /// What the command asks.
    asks: Asks<'a>,
}

/// Holds one refusal.
struct Row {
    /// Returns whether the command is one that the rule refuses.
    reads: fn(&Aimed<'_>) -> bool,
    /// What such a command does, as a clause; `{main}` stands for the
    /// branch's name.
    does: &'static str,
    /// Where the rule that refuses it stands.
    place: Place,
    /// The move that is right instead; `{main}` stands for the branch's
    /// name.
    the_move: &'static str,
}

/// The id of every refusal.
pub const LINT: Staged = Staged::Hook;

/// The refusals, a row each; the first that reads a command refuses it.
const ROWS: [Row; 4] = [
    Row {
        reads: forces,
        does: "forces a push, which rewrites a branch that has been pushed",
        place: places::NEVER_REBASED,
        the_move: "Bring the branch up to date by a merge instead: `git fetch origin {main}`, `git merge origin/{main}`, `git push`.",
    },
    Row {
        reads: pushes_to_main,
        does: "pushes to `{main}`",
        place: places::BY_PULL_REQUEST,
        the_move: "Put the work on a branch and open a pull request: `git switch -c <branch>`, `git push -u origin <branch>`, `gh pr create --draft --body-file <file>`.",
    },
    Row {
        reads: merges,
        does: "merges a pull request by hand",
        place: places::BY_LAND,
        the_move: "Run `cargo xtask land <n> --message <file> --check` from a clean checkout of `{main}`, then without `--check`.",
    },
    Row {
        reads: approves,
        does: "approves a review",
        place: places::NO_APPROVAL,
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
    refusal(system, root, Path::new(&typed.cwd), &typed.command)
        .map_or(Reply::Pass, |finding| Reply::Agent(finding.to_string()))
}

/// Returns the refusal of `typed`, a text about to run in `cwd`: a finding
/// at the page that states the rule, which says the command and what it
/// does, and whose fix is the move; or `None` where it passes. It is a
/// value for the hook's reply, and never the command's outcome.
#[must_use]
pub fn refusal(system: &dyn System, root: &Path, cwd: &Path, typed: &str) -> Option<Finding> {
    let mut folder = led(root, cwd, &[])?;
    for command in words::commands(typed) {
        let set = command
            .iter()
            .take_while(|word| assigned(word).is_some())
            .count();
        let (Some(set), Some(first), Some(args)) =
            (command.get(..set), command.get(set), command.get(set + 1..))
        else {
            // Assignments alone reach no program started after them.
            continue;
        };
        if first.text == "cd" {
            let own = |word: &&Word| {
                word.text.len() > 1
                    && word.text.starts_with('-')
                    && word.text.chars().skip(1).all(|c| "LP".contains(c))
            };
            let to = args.iter().skip_while(own).find(|word| word.text != "--")?;
            folder = led(root, &folder, &[to]).filter(|_| !to.text.starts_with('-'))?;
            continue;
        }
        if first.plain && grammar::WORDS.contains(&first.text.as_str()) {
            return None;
        }
        let Some(asks) = aim(system, root, &folder, set, first, args) else {
            continue;
        };
        let aimed = Aimed { system, root, asks };
        if let Some(row) = ROWS.iter().find(|row| (row.reads)(&aimed)) {
            let shown: Vec<&str> = command.iter().map(|word| word.text.as_str()).collect();
            return Some(Pages::new(system, root).finding(
                LINT,
                &row.place,
                &format!("`{}` {}", shown.join(" "), row.does.replace("{main}", MAIN)),
                &row.the_move.replace("{main}", MAIN),
            ));
        }
    }
    None
}

/// Returns the name and the value of `word` where it is an assignment, as a
/// shell reads one before a command: a variable's name, `=`, a value.
fn assigned(word: &Word) -> Option<(&str, &str)> {
    word.text.split_once('=').filter(|(name, _)| {
        !name.is_empty()
            && !name.starts_with(|c: char| c.is_ascii_digit())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// Returns what the variable `name` is set to on a command whose
/// assignments are `set`, as a word.
fn variable(set: &[Word], name: &str) -> Option<Word> {
    set.iter().rev().find_map(|word| {
        assigned(word)
            .filter(|(held, _)| *held == name)
            .map(|(_, value)| Word {
                text: value.to_owned(),
                fixed: word.fixed,
                plain: word.plain,
            })
    })
}

/// Returns the folder that the words `to` lead to from `folder`, each in
/// its turn, where it lies in the checkout at `root`: the one way the guard
/// follows a folder, for `cd`, for git's `-C`, `--git-dir` and
/// `--work-tree`, and for their variables. `None` where a word is one that
/// the shell expands, so that its folder cannot be read, and where the
/// folder lies outside the checkout: the command is then aimed elsewhere.
fn led(root: &Path, folder: &Path, to: &[&Word]) -> Option<PathBuf> {
    let mut at = folder.to_path_buf();
    for word in to {
        if !word.fixed {
            return None;
        }
        at.push(&word.text);
    }
    let mut out = PathBuf::new();
    for part in at.components() {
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
    out.starts_with(root).then_some(out)
}

/// Returns what the command `program` with `args` asks, where it is `git`
/// or `gh` and is aimed at this repository: the one place where a command's
/// aim is resolved. For git, from `folder`: each `-C` in its turn, then
/// `--git-dir` and `--work-tree`, or else `GIT_DIR` and `GIT_WORK_TREE`
/// among the assignments `set`, each of which must lead into the checkout
/// ([`led`]). For `gh`: `--repo`, or else an endpoint's repository, or else
/// `GH_REPO` among `set`, which must name this repository. `None` for any
/// other program, for a command aimed elsewhere, and for a push that git
/// would not read as one or that sends nothing.
fn aim<'a>(
    system: &dyn System,
    root: &Path,
    folder: &Path,
    set: &[Word],
    program: &Word,
    args: &'a [Word],
) -> Option<Asks<'a>> {
    match Path::new(&program.text).file_name()?.to_str()? {
        "git" => {
            let git = git::read(args)?;
            let at = led(root, folder, &git.folders.iter().collect::<Vec<_>>())?;
            let places = [
                git.git_dir.or_else(|| variable(set, "GIT_DIR")),
                git.work_tree.or_else(|| variable(set, "GIT_WORK_TREE")),
            ];
            for place in places.iter().flatten() {
                led(root, &at, &[place])?;
            }
            if git.command != "push" {
                return None;
            }
            let push = git::push(git.rest)?;
            push.sends().then_some(Asks::Push(at, push))
        }
        "gh" => {
            let gh = gh::read(args);
            let named = gh
                .repository()
                .or_else(|| variable(set, "GH_REPO").map(|word| word.text))
                .filter(|named| !named.is_empty());
            let here = named.is_none_or(|named| owner_name(&named) == repository(system, root));
            here.then_some(Asks::Github(gh))
        }
        _ => None,
    }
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
fn repository(system: &dyn System, root: &Path) -> Option<String> {
    let manifest = system.read(&root.join("Cargo.toml")).ok()?;
    manifest
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix("repository = \"")?
                .strip_suffix('"')
        })
        .and_then(owner_name)
}

/// Returns whether `aimed` is a forced push.
fn forces(aimed: &Aimed<'_>) -> bool {
    matches!(&aimed.asks, Asks::Push(_, push) if push.forced())
}

/// Returns whether `aimed` pushes to `main` of this repository: by a
/// refspec, or by naming no branch while `main` is checked out; and the
/// remote it names, `origin` where it names none, is this repository.
fn pushes_to_main(aimed: &Aimed<'_>) -> bool {
    let Asks::Push(folder, push) = &aimed.asks else {
        return false;
    };
    let to_main = match git::target(push, MAIN) {
        git::Target::Named => true,
        git::Target::Other => false,
        git::Target::Head => {
            checkout::branch(aimed.system, folder)
                .ok()
                .flatten()
                .as_deref()
                == Some(MAIN)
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
            aimed.system,
            folder,
            &["remote", "get-url", "--push", remote],
        )
    };
    let here = repository(aimed.system, aimed.root);
    here.is_some() && address.as_deref().and_then(owner_name) == here
}

/// Returns whether `aimed` merges a pull request of this repository.
fn merges(aimed: &Aimed<'_>) -> bool {
    matches!(&aimed.asks, Asks::Github(gh) if gh.merges())
}

/// Returns whether `aimed` approves a review of this repository.
fn approves(aimed: &Aimed<'_>) -> bool {
    matches!(&aimed.asks, Asks::Github(gh) if gh.approves())
}
