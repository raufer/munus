// SPDX-License-Identifier: Apache-2.0
//! The stop: when an agent is about to end its turn on a branch, the lints
//! of what the branch changes are run once for each state of the tree, and
//! the next step is said.
//!
//! It runs one program, `cargo xtask verify --fast`, the command an agent
//! types and so the same verdict, with a hook's bounds:
//!
//! - **Nothing is run, and nothing said,** where the host says that a hook
//!   already continued this turn, so that a second stop always ends it; on
//!   `main`; on a detached head; while a merge or a rebase is under way;
//!   where nothing differs from the base; on a tree already judged
//!   ([`judged`]); and where another stop of the checkout holds the lock.
//! - **A limit.** The program is run to [`LIMIT`] and killed at it with
//!   every program it started, so that no build outlives the hook and
//!   keeps the build folder's lock. The host's own timeout sits above it.
//!   A run that was cut says nothing of any stage, since `verify` prints
//!   its notes at its end.
//! - **No download.** The program starts with cargo's, uv's and pnpm's
//!   offline switches set, and with rustup told to install no toolchain
//!   ([`SWITCHES`]). A tool or a package that is not on the machine is then
//!   a failed tool, which `verify` says in its own line.
//! - **No call to GitHub.** The next step is read from git alone ([`next`]).
//!
//! What it answers: findings are one more round for the agent, every
//! finding a line; a failed tool and the limit are one line for the
//! person, and the turn ends; a green tree with work to commit or to land
//! is told so, once. A tree is remembered as judged only when `verify`
//! answered that it is clean or has findings.

pub mod judged;
pub mod next;

use std::path::Path;
use std::time::Duration;

use crate::changed::{self, Base};
use crate::context::Change;
use crate::system::{Ended, Invocation, Output, System};

use super::host::{Event, Host, Reply};
use super::{built, git};

/// How long the lints may run. The slowest one-line change measured on a
/// warm build folder took 18 seconds, and this is five times that; a cold
/// folder takes longer, and its run is cut.
pub const LIMIT: Duration = Duration::from_secs(90);

/// What the program starts with, so that it downloads nothing: cargo's,
/// uv's and pnpm's offline switches, and rustup's, whose `cargo` would
/// install the toolchain that a change names.
pub const SWITCHES: [(&str, &str); 4] = [
    ("CARGO_NET_OFFLINE", "true"),
    ("UV_OFFLINE", "1"),
    ("npm_config_offline", "true"),
    ("RUSTUP_AUTO_INSTALL", "0"),
];

/// The command it runs, as an agent types it.
pub const COMMAND: &str = "cargo xtask verify --fast";

/// The most findings one round carries, and the most characters.
const MOST: (usize, usize) = (60, 8_000);

/// The branch that takes a change by pull request alone.
const MAIN: &str = "main";

/// Answers a stop.
#[must_use]
pub fn answer(system: &dyn System, root: &Path, host: Host) -> Reply {
    match system.input().and_then(|payload| host.again(&payload)) {
        Ok(false) => {}
        Ok(true) => return Reply::Pass,
        Err(why) => return super::unread(Event::Stop, &why),
    }
    let Some(branch) = git(
        system,
        root,
        &["symbolic-ref", "--quiet", "--short", "HEAD"],
    ) else {
        return Reply::Pass;
    };
    if branch == MAIN || under_way(system, root) {
        return Reply::Pass;
    }
    let Ok(Change::Known { from, paths, .. }) = changed::read(system, root, &Base::Default) else {
        return Reply::Pass;
    };
    if paths.is_empty() {
        return Reply::Pass;
    }
    let kept = built::kept(system, root);
    let tree = judged::identity(system, root, &from, &paths);
    if tree
        .as_deref()
        .is_some_and(|tree| judged::remembered(system, &kept, tree))
    {
        return Reply::Pass;
    }
    let Ok(Some(_lock)) = system.lock(&kept.join("lock")) else {
        return Reply::Pass;
    };
    let cargo = system.var("CARGO").unwrap_or_else(|| "cargo".to_owned());
    let lints = SWITCHES.iter().fold(
        Invocation::new(&cargo, &["xtask", "verify", "--fast"], root),
        |lints, (name, value)| lints.with_env(name, value),
    );
    let (reply, said) = match system.run_until(&lints, system.now() + LIMIT) {
        Ok(Ended::Exited(output)) => judge(system, root, &branch, &output),
        Ok(Ended::Cut(_)) => (
            Reply::Person(format!(
                "munus: the stop's `{COMMAND}` passed its limit of {} seconds and was stopped with every program it started, so this tree was not judged. Run `{COMMAND}` yourself.",
                LIMIT.as_secs()
            )),
            None,
        ),
        Err(_) => (
            Reply::Person(format!(
                "munus: the stop's `{COMMAND}` could not start, since the program `cargo` is not on `PATH`, so this tree was not judged."
            )),
            None,
        ),
    };
    if let (Some(tree), Some(said)) = (tree, said) {
        judged::remember(system, &kept, &tree, &said);
    }
    reply
}

/// Returns whether a merge or a rebase is under way in the checkout.
fn under_way(system: &dyn System, root: &Path) -> bool {
    let Some(folder) = git(system, root, &["rev-parse", "--git-dir"]) else {
        return false;
    };
    let folder = root.join(folder);
    system.read(&folder.join("MERGE_HEAD")).is_ok()
        || ["rebase-merge", "rebase-apply"]
            .iter()
            .any(|state| !system.list(&folder.join(state)).is_empty())
}

/// Returns the reply to what `verify` answered, and what to remember of
/// the tree: nothing for a failed tool, since the tree was not judged.
fn judge(
    system: &dyn System,
    root: &Path,
    branch: &str,
    output: &Output,
) -> (Reply, Option<String>) {
    let findings: Vec<&str> = output
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let failed: Vec<&str> = output
        .stderr
        .lines()
        .filter(|line| line.starts_with("tool `"))
        .collect();
    match (output.code, findings.is_empty()) {
        (Some(0), _) => match next::step(system, root, branch) {
            Some((said, words)) => (Reply::Agent(words), Some(said.to_owned())),
            None => (Reply::Pass, Some("green".to_owned())),
        },
        (Some(1), false) => (
            Reply::Agent(red(&findings, &failed)),
            Some(format!("red {}", findings.len())),
        ),
        (Some(_) | None, _) => {
            let why = if failed.is_empty() {
                output.last_words()
            } else {
                failed.join(" ")
            };
            (
                Reply::Person(format!(
                    "munus: the stop's `{COMMAND}` could not judge this tree: {why} It is no finding of the change."
                )),
                None,
            )
        }
    }
}

/// Returns the round that carries the findings: what to do, each finding
/// on a line of its own up to the most one round carries, and the tools
/// that failed beside them.
fn red(findings: &[&str], failed: &[&str]) -> String {
    let mut lines = vec![format!(
        "`{COMMAND}` found {} finding(s) in what this branch changes. Mend each as its `fix:` says, then run `{COMMAND}` yourself: the next stop of this turn judges nothing.",
        findings.len()
    )];
    let mut held = 0;
    for finding in findings {
        held += finding.chars().count();
        if lines.len() > MOST.0 || held > MOST.1 {
            break;
        }
        lines.push((*finding).to_owned());
    }
    let more = findings.len().saturating_sub(lines.len().saturating_sub(1));
    if more > 0 {
        lines.push(format!("and {more} more: `{COMMAND}` prints them all."));
    }
    if !failed.is_empty() {
        lines.push(format!(
            "{} tool(s) failed as well, so a stage did not run: {}",
            failed.len(),
            failed.join(" ")
        ));
    }
    lines.join("\n")
}
