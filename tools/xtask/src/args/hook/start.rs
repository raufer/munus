// SPDX-License-Identifier: Apache-2.0
//! The start of a session, and its first moment after a compaction: the
//! rules of the hubs above what the branch changes, restated.
//!
//! A host loads the root hub at a start, and a hub below it when a file
//! under it is read; after a compaction a hub below is not loaded again
//! until then. So, for a branch with changes, this prints each rule's bold
//! clause of every hub above a changed path, other than the root's, under
//! the hub's path: the nearest hub of each changed path first, then the
//! next above. It reads nothing of the payload, and asks git alone.
//!
//! The text holds at most [`MOST`] characters. A hub is printed whole
//! where it still fits; one that does not is named in a line that says to
//! read it. Then one line names the skill for landing, and, whenever the
//! tool is older than its sources, one says so ([`built::stale`]).

use std::collections::BTreeMap;
use std::path::Path;

use crate::changed::{self, Base};
use crate::context::{Change, Changed};
use crate::system::System;

use super::built;
use super::host::Reply;

/// The most characters that the restated rules hold.
pub const MOST: usize = 6_000;

/// The name of a hub's file.
const HUB: &str = "AGENTS.md";

/// The line that opens the restated rules.
const OPENING: &str = "The rules of the hubs above the paths this branch changes, the nearest first. The root hub's are loaded already.";

/// The line that names the skill for landing.
const LANDING: &str = "To land this change, load the skill `shipping`.";

/// Answers a start.
#[must_use]
pub fn answer(system: &dyn System, root: &Path) -> Reply {
    let mut parts = Vec::new();
    if let Ok(Change::Known { paths, .. }) = changed::read(system, root, &Base::Default)
        && !paths.is_empty()
    {
        parts.push(restated(system, root, &paths));
    }
    if built::stale(system, root) {
        parts.push(built::STALE.to_owned());
    }
    if parts.is_empty() {
        Reply::Pass
    } else {
        Reply::Agent(parts.join("\n\n"))
    }
}

/// Returns the rules of the hubs above `paths`, within [`MOST`]
/// characters, then the line that names the skill for landing.
fn restated(system: &dyn System, root: &Path, paths: &[Changed]) -> String {
    let mut shown = Vec::new();
    let mut left: Vec<String> = Vec::new();
    for (hub, clauses) in hubs(system, root, paths) {
        let block = std::iter::once(format!("`{hub}`:"))
            .chain(clauses.iter().map(|clause| format!("- {clause}")))
            .collect::<Vec<_>>()
            .join("\n");
        let named = not_shown(left.iter().chain([&hub]));
        let held: usize = shown
            .iter()
            .chain([&block, &named])
            .map(|part: &String| part.chars().count() + 2)
            .sum();
        if held + OPENING.len() + LANDING.len() + 2 <= MOST {
            shown.push(block);
        } else {
            left.push(hub);
        }
    }
    let mut parts = Vec::new();
    if !shown.is_empty() || !left.is_empty() {
        parts.push(OPENING.to_owned());
    }
    parts.extend(shown);
    if !left.is_empty() {
        parts.push(not_shown(left.iter()));
    }
    parts.push(LANDING.to_owned());
    parts.join("\n\n")
}

/// Returns the line that names the hubs whose rules did not fit.
fn not_shown<'a>(hubs: impl Iterator<Item = &'a String>) -> String {
    let named: Vec<String> = hubs.map(|hub| format!("`{hub}`")).collect();
    format!(
        "Not shown, past {MOST} characters: {}. Read each before you change a file under it.",
        named.join(", ")
    )
}

/// Returns each hub above a path of `paths` that states a rule, other than
/// the root's, with its rules' bold clauses: the nearest hub of each path
/// first, then the next above, and by path among equals.
fn hubs(system: &dyn System, root: &Path, paths: &[Changed]) -> Vec<(String, Vec<String>)> {
    let mut read: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut place: BTreeMap<String, usize> = BTreeMap::new();
    for changed in paths {
        let mut above = 0;
        for folder in Path::new(&changed.path).ancestors().skip(1) {
            let hub = folder.join(HUB).to_string_lossy().into_owned();
            if folder.as_os_str().is_empty() {
                continue;
            }
            let clauses = read.entry(hub.clone()).or_insert_with(|| {
                system
                    .read(&root.join(&hub))
                    .map_or_else(|_| Vec::new(), |text| clauses(&text))
            });
            if clauses.is_empty() {
                continue;
            }
            let nearest = place.entry(hub).or_insert(above);
            *nearest = (*nearest).min(above);
            above += 1;
        }
    }
    let mut ordered: Vec<(usize, String)> = place.into_iter().map(|(hub, at)| (at, hub)).collect();
    ordered.sort();
    ordered
        .into_iter()
        .filter_map(|(_, hub)| read.remove(&hub).map(|clauses| (hub, clauses)))
        .collect()
}

/// Returns the bold clause of each rule of a hub's text: of each line of
/// `## Rules` that opens `- **`, what stands between that and the next
/// `**`.
fn clauses(hub: &str) -> Vec<String> {
    hub.lines()
        .skip_while(|line| line.trim_end() != "## Rules")
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .filter_map(|line| line.strip_prefix("- **")?.split_once("**"))
        .map(|(clause, _)| clause.to_owned())
        .collect()
}
