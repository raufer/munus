// SPDX-License-Identifier: Apache-2.0
//! The stages whose findings `known.toml` may hold, each wrapped so that a
//! listed finding is not reported and an entry that no longer produces its
//! finding is a finding itself.
//!
//! An entry is judged inside the run of the stage that produces its lint, and
//! only there: a run that did not run that stage cannot call it stale. Inside
//! that run it is judged when its path lies in what the stage covered
//! ([`Covers`]), every path in a run over the whole workspace, and when the
//! stage reported no failed tool and no fault of
//! its own inputs, a finding under its own name, such as `[map]`. A change
//! to the list itself runs each such stage over the whole workspace, so that
//! every entry is judged, and a removed one shows its finding again.

use std::collections::BTreeMap;

use crate::affected::{self, Scope};
use crate::context::{Change, Context};
use crate::finding::{Finding, Outcome};
use crate::known::list::{self, Covers, Entry, List, PATH, Producer, fault};
use crate::rules::crate_folders;
use crate::stage::{Decision, Kind, Stage};
use crate::system::System;

/// Returns `stage` wrapped by the list when the list may hold its findings,
/// and `stage` as it is otherwise.
#[must_use]
pub fn listed(stage: Box<dyn Stage>) -> Box<dyn Stage> {
    match list::producer(stage.name()) {
        Some(producer) => Box::new(Listed { stage, producer }),
        None => stage,
    }
}

/// A stage whose findings the list may hold.
pub struct Listed {
    stage: Box<dyn Stage>,
    producer: &'static Producer,
}

impl Stage for Listed {
    fn name(&self) -> &str {
        self.stage.name()
    }

    fn kind(&self) -> Kind {
        self.stage.kind()
    }

    fn decide(&self, context: &Context) -> Decision {
        if changes_the_list(context) {
            Decision::Run
        } else {
            self.stage.decide(context)
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let widened = widened(context);
        let context = widened.as_ref().unwrap_or(context);
        let outcome = self.stage.run(context, system);
        judge(
            outcome,
            &list::load(system, &context.root),
            self.producer,
            context,
            system,
        )
    }

    fn detail(&self, context: &Context) -> Option<String> {
        let widened = widened(context);
        let own = self.stage.detail(widened.as_ref().unwrap_or(context));
        if widened.is_none() {
            return own;
        }
        let why = format!("`{PATH}` changed, so it ran over the whole workspace.");
        Some(own.map_or_else(|| why.clone(), |own| format!("{own} {why}")))
    }
}

/// Returns whether the change touches the list.
fn changes_the_list(context: &Context) -> bool {
    match &context.change {
        Change::Unknown(_) => false,
        Change::Known { paths, .. } => paths.iter().any(|changed| changed.path == PATH),
    }
}

/// The context of a stage's run when the change touches the list: every
/// crate, as when the changed set is unknown.
fn widened(context: &Context) -> Option<Context> {
    changes_the_list(context).then(|| {
        let mut widened = context.clone();
        widened.change = Change::Unknown(format!("`{PATH}` changed."));
        widened
    })
}

/// Removes from `outcome` each finding that an entry of `list` admits, and
/// adds a `[known]` finding for each entry it judges and finds at fault.
#[must_use]
pub fn judge(
    mut outcome: Outcome,
    list: &List,
    producer: &Producer,
    context: &Context,
    system: &dyn System,
) -> Outcome {
    let entries: Vec<&Entry> = list
        .entries
        .iter()
        .filter(|entry| producer.lints.contains(&entry.lint.as_str()))
        .collect();
    if entries.is_empty() {
        return outcome;
    }
    let judged = outcome.failures.is_empty()
        && !outcome
            .findings
            .iter()
            .any(|found| found.lint.as_str() == producer.stage);
    // A run over the whole workspace covers every path, so that an entry of
    // a path in no crate is judged there, and found stale.
    let folders = match (producer.covers, affected::scope(context)) {
        (Covers::Workspace, _) | (Covers::Crates, Scope::Workspace) => None,
        (Covers::Crates, Scope::Nothing | Scope::Crates(_)) => Some(crate_folders(context)),
    };
    let covered = |path: &str| {
        folders.as_ref().is_none_or(|folders| {
            folders.iter().any(|folder| {
                folder.is_empty() || path == folder || path.starts_with(&format!("{folder}/"))
            })
        })
    };
    let mut texts = Texts::new(context, system);
    let keys: Vec<Option<String>> = outcome
        .findings
        .iter()
        .map(|found| {
            entries
                .iter()
                .any(|entry| entry.lint == found.lint.as_str())
                .then(|| texts.key(found))
        })
        .collect();
    let mut admitted = vec![false; keys.len()];
    let mut faults = Vec::new();
    for entry in entries {
        match matching(entry, &keys, &outcome.findings).as_slice() {
            [] if judged && covered(entry.path()) => faults.push(stale(entry, producer)),
            [] => {}
            [one] => {
                let (admits, slack) = admission(entry, outcome.findings.get(*one));
                if let Some(slot) = admitted.get_mut(*one) {
                    *slot = admits;
                }
                faults.extend(slack);
            }
            many => faults.push(ambiguous(entry, many.len())),
        }
    }
    let mut kept = admitted.iter();
    outcome
        .findings
        .retain(|_| kept.next().is_some_and(|admitted| !admitted));
    outcome.findings.extend(faults);
    outcome
}

/// The places in `findings` of each finding of the entry's lint whose key is
/// the entry's.
fn matching(entry: &Entry, keys: &[Option<String>], findings: &[Finding]) -> Vec<usize> {
    keys.iter()
        .zip(findings)
        .enumerate()
        .filter(|(_, (key, found))| {
            key.as_ref() == Some(&entry.key) && found.lint.as_str() == entry.lint
        })
        .map(|(at, _)| at)
        .collect()
}

/// Whether `entry` admits the one finding its key matches, and the fault of
/// a size that it admits above what the finding reports. A finding of sizes
/// past the size admitted stays reported.
fn admission(entry: &Entry, found: Option<&Finding>) -> (bool, Option<Finding>) {
    let Some(admits) = entry.size else {
        return (true, None);
    };
    match found.and_then(|found| size_of(&found.message)) {
        Some(size) if size <= admits => (true, (size < admits).then(|| slack(entry, size))),
        Some(_) | None => (false, None),
    }
}

/// Returns the size that a finding of a lint of sizes reports: the number
/// after `holds`, as `STRUCT-001` and `STRUCT-006` word it.
#[must_use]
pub fn size_of(message: &str) -> Option<u64> {
    let (_, after) = message.split_once("holds ")?;
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// Reads each file a finding points at once, to give the finding its key.
struct Texts<'a> {
    context: &'a Context,
    system: &'a dyn System,
    read: BTreeMap<String, Option<String>>,
}

impl<'a> Texts<'a> {
    fn new(context: &'a Context, system: &'a dyn System) -> Self {
        Self {
            context,
            system,
            read: BTreeMap::new(),
        }
    }

    /// The key of a finding: its path for a lint of sizes; else its path,
    /// `: `, and its line's text, trimmed. A line that cannot be read gives
    /// a key that no entry holds.
    fn key(&mut self, found: &Finding) -> String {
        if list::SIZED.contains(&found.lint.as_str()) {
            return found.path.clone();
        }
        let (context, system) = (self.context, self.system);
        let text = self
            .read
            .entry(found.path.clone())
            .or_insert_with(|| system.read(&context.root.join(&found.path)).ok());
        let line = text.as_deref().and_then(|text| {
            let at = usize::try_from(found.line.saturating_sub(1)).ok()?;
            text.lines().nth(at)
        });
        format!("{}: {}", found.path, line.unwrap_or_default().trim())
    }
}

fn stale(entry: &Entry, producer: &Producer) -> Finding {
    fault(
        entry.line,
        &format!(
            "The entry `{}` matches no finding of `{}`, so the finding it records is gone.",
            entry.name(),
            producer.stage
        ),
        "Remove the entry from `known.toml`.",
    )
}

fn slack(entry: &Entry, size: u64) -> Finding {
    fault(
        entry.line,
        &format!(
            "The entry `{}` admits a size of {}, and the finding reports {size}.",
            entry.name(),
            entry.size.unwrap_or_default()
        ),
        &format!("Lower `size` to {size}, so that it cannot grow back unseen."),
    )
}

fn ambiguous(entry: &Entry, count: usize) -> Finding {
    fault(
        entry.line,
        &format!(
            "The entry `{}` matches {count} findings of `{}` whose lines read the same, so it names no one of them and admits none.",
            entry.name(),
            entry.lint
        ),
        "Make the lines differ, or fix the findings: a key names one finding.",
    )
}

#[cfg(test)]
mod tests {
    use super::size_of;
    use crate::rules::size::{file_finding, folder_findings};

    /// The size of a finding of `sizes` is read from the words of the stage's
    /// own finding.
    ///
    /// Scenario: the finding of a file of 612 lines and the finding of a folder
    /// of 16 modules, as the stage `sizes` words them, and a message that holds
    /// no size.
    ///
    /// Expected behavior:
    /// - the size read from the file's finding is 612;
    /// - the size read from the folder's finding is 16;
    /// - the message with no size gives none.
    #[test]
    fn the_size_of_a_finding_of_sizes_is_read_from_the_stage_s_own_wording() {
        let text = "x\n".repeat(612);
        let file = file_finding("crates/x/src/big.rs", &text).map(|found| found.message);
        let paths: Vec<String> = (0..16)
            .map(|at| format!("crates/x/src/v2/m{at}.rs"))
            .collect();
        let folder = folder_findings("crates/x", &paths)
            .first()
            .map(|found| found.message.clone());

        assert_eq!(file.as_deref().and_then(size_of), Some(612));
        assert_eq!(folder.as_deref().and_then(size_of), Some(16));
        assert_eq!(size_of("A finding with no size."), None);
    }
}
