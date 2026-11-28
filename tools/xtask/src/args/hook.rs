// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask hook EVENT --host HOST`: answers an agent's session, started
//! in a checkout of the repository, at three moments.
//!
//! | Event | When | What it does | Its module |
//! |---|---|---|---|
//! | `start` | a session starts, or its context was compacted | restates the rules of the hubs above what the branch changes | [`start`] |
//! | `shell` | before a shell command | refuses a typed command that a page of the tree rules out, with the move that is right instead | [`shell`] |
//! | `stop` | the agent is about to end its turn | runs `cargo xtask verify --fast` once for each state of the tree, and says the next step | [`stop`] |
//!
//! A hook is never the gate. What must hold for every contributor is held
//! by `cargo xtask verify`, by CI and by the rule that guards `main`. A
//! hook brings a rule forward to the moment it binds, for a session whose
//! host runs it, and saves a wasted step: a guard that reads a typed
//! command is passed by any script.
//!
//! The payload arrives as JSON on standard input, and the reply goes to
//! standard output. **The command always exits 0:** a host reads another
//! exit as a refusal or as a failure of its own, so a pinned tool that is
//! missing would refuse every shell command. What fails in a hook itself is
//! one line for the person, and the event passes. What differs between
//! hosts, the names of the events and the shapes of the payloads and the
//! replies, is one table, [`host`].
//!
//! **What a session's hooks do,** in the words of `CONTRIBUTING.md`, under
//! "AI tools". They do nothing until the tool is built in that checkout:
//! each wired line of the settings runs `target/debug/xtask` of the
//! checkout and no other, and where none is there it exits 0 and prints
//! nothing ([`host`]); and a tool answers only for the workspace it was
//! built from ([`built`]), so that a change under review never becomes its
//! reader's hooks. At a start and before a shell command they start no
//! program but `git`, and only ask it ([`Invocation::git`]). At a stop they
//! run `cargo xtask verify --fast` with the network off, for 90 seconds at
//! most, and write what that command writes and nothing more: the stop
//! gives the command the checkout's own `target` as its build folder,
//! where the stop's own two files lie beside what `verify` keeps
//! ([`stop`]). At the limit the command is killed, with every program it
//! started where the system gives a process group. No hook is a gate.
//!
//! Left out, each on purpose: a guard on edits of the files that define
//! `verify`; a check of a plan at the end of planning; the tests a change
//! affects, run in the background at a stop; a refusal of a run of every
//! stage, which the guides tell an agent to make; a queue; git hooks of
//! the tree's own; and a refusal of a commit or a push that skips git's
//! hooks, since the tree installs none and states no rule on skipping one,
//! so that the hook skipped is the machine's own.

pub mod built;
pub mod host;
pub mod shell;
pub mod start;
pub mod stop;

use std::path::Path;

use crate::system::{Invocation, System};

use self::host::{Event, Host, Reply};

/// Names what the command line asks of `hook`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// Answer the event, as the host sends it.
    Event(Event, Host),
    /// The words could not be read: why, as a sentence.
    Unread(String),
}

impl Asked {
    /// Reads the words after `hook`: one event, and `--host` with its name.
    /// It never fails: words it cannot read are answered with a line for
    /// the person and exit 0, like any failure of a hook.
    #[must_use]
    pub fn read(rest: &[String]) -> Self {
        let (mut event, mut host) = (None, None);
        let mut words = rest.iter();
        while let Some(word) = words.next() {
            if word == "--host" {
                host = words.next().map(String::as_str);
            } else if event.is_none() && !word.starts_with('-') {
                event = Some(word.as_str());
            } else {
                return Self::Unread(format!("`hook` takes no argument `{word}`."));
            }
        }
        let read = (event.and_then(Event::named), host.and_then(Host::named));
        match read {
            (Some(event), Some(host)) => Self::Event(event, host),
            (None, _) => Self::Unread(format!(
                "`hook` is given no event it answers: {}.",
                event.map_or_else(|| "none".to_owned(), |word| format!("`{word}`"))
            )),
            (Some(_), None) => Self::Unread(format!(
                "`hook` is given no host it knows: {}.",
                host.map_or_else(|| "none".to_owned(), |word| format!("`{word}`"))
            )),
        }
    }
}

/// Answers what `asked` names, and returns the lines of the reply, the
/// command's one output; none where the event passes.
#[must_use]
pub fn answer(asked: &Asked, system: &dyn System) -> Vec<String> {
    let (event, host) = match asked {
        Asked::Event(event, host) => (*event, *host),
        Asked::Unread(why) => {
            let line = format!(
                "munus: a hook's line could not be read, so the hook did nothing. {why} Run `cargo xtask` to read its usage."
            );
            return Host::Claude.printed(Event::Stop, &Reply::Person(line));
        }
    };
    let Some(root) = built::project(system, host) else {
        return Vec::new();
    };
    let reply = match event {
        Event::Start => start::answer(system, &root),
        Event::Shell => shell::answer(system, &root, host),
        Event::Stop => stop::answer(system, &root, host),
    };
    host.printed(event, &reply)
}

/// Returns the line for the person that says a payload could not be read.
fn unread(event: Event, why: &str) -> Reply {
    Reply::Person(format!(
        "munus: the hook `{}` could not read its payload ({why}), so it did nothing.",
        event.word()
    ))
}

/// Asks git in `folder`, the one way ([`Invocation::git`]), and returns
/// what it printed, trimmed, when it succeeded and printed anything.
fn git(system: &dyn System, folder: &Path, args: &[&str]) -> Option<String> {
    let output = system.run(&Invocation::git(args, folder)).ok()?;
    let said = output.stdout.trim();
    (output.succeeded() && !said.is_empty()).then(|| said.to_owned())
}

/// Returns the branch that is checked out in `folder`; none on a detached
/// head.
fn branch(system: &dyn System, folder: &Path) -> Option<String> {
    git(
        system,
        folder,
        &["symbolic-ref", "--quiet", "--short", "HEAD"],
    )
}
