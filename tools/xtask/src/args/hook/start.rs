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
//! The text holds at most [`MOST`] characters, whole: every line of it
//! counts, the line that names the hubs left out and the line of an old
//! tool among them. A hub is printed whole where the text would still fit
//! with every hub after it left out and named; one that does not fit is
//! named in a line that says to read it. Then one line names the skill for
//! landing, and, whenever the tool is older than its sources, one says so
//! ([`built::stale`]). A text that passes the bound all the same, as only
//! a list of hubs too long to name can make it, is cut at it.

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
    let stale = built::stale(system, root).then_some(built::STALE);
    let space = MOST.saturating_sub(stale.map_or(0, |line| held(line) + 2));
    let mut parts = Vec::new();
    if let Ok(Change::Known { paths, .. }) = changed::read(system, root, &Base::Default)
        && !paths.is_empty()
    {
        parts.push(restated(system, root, &paths, space));
    }
    parts.extend(stale.map(str::to_owned));
    if parts.is_empty() {
        Reply::Pass
    } else {
        Reply::Agent(parts.join("\n\n").chars().take(MOST).collect())
    }
}

/// Returns how many characters `text` holds.
fn held(text: &str) -> usize {
    text.chars().count()
}

/// Returns the rules of the hubs above `paths`, then the line that names
/// the skill for landing, within `space` characters.
fn restated(system: &dyn System, root: &Path, paths: &[Changed], space: usize) -> String {
    let hubs = hubs(system, root, paths);
    let mut shown: Vec<String> = Vec::new();
    let mut left: Vec<&str> = Vec::new();
    for (at, (hub, clauses)) in hubs.iter().enumerate() {
        let block = std::iter::once(format!("`{hub}`:"))
            .chain(clauses.iter().map(|clause| format!("- {clause}")))
            .collect::<Vec<_>>()
            .join("\n");
        // Each hub after this one may be left out too, and the line that
        // names them grows with each: the space is measured against that
        // line at its longest.
        let after = hubs.iter().skip(at + 1).map(|(hub, _)| hub.as_str());
        let named: Vec<&str> = left.iter().copied().chain(after).collect();
        shown.push(block);
        if held(&whole(&shown, &named)) > space {
            shown.pop();
            left.push(hub);
        }
    }
    whole(&shown, &left)
}

/// Returns the text of a start for a branch with changes: the opening line
/// where a hub is shown or left out, each hub `shown`, the line that names
/// the hubs `left` out, and the line that names the skill for landing.
fn whole(shown: &[String], left: &[&str]) -> String {
    let mut parts = Vec::new();
    if !shown.is_empty() || !left.is_empty() {
        parts.push(OPENING.to_owned());
    }
    parts.extend(shown.iter().cloned());
    if !left.is_empty() {
        let named: Vec<String> = left.iter().map(|hub| format!("`{hub}`")).collect();
        parts.push(format!(
            "Not shown, past {MOST} characters: {}. Read each before you change a file under it.",
            named.join(", ")
        ));
    }
    parts.push(LANDING.to_owned());
    parts.join("\n\n")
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
