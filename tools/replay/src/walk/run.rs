// SPDX-License-Identifier: Apache-2.0
//! A run of walks from fresh seeds: the model started beside the walk, each seed walked against
//! the kernel's driver, its fold and its standing reads, each walk written as a vector, and what
//! a run says: a finding for each walk that differed, and the census as notes.

use std::path::{Path, PathBuf};

use crate::driver::Fault;
use crate::kernel::KernelDriver;
use crate::report::LINT;
use crate::walk::checked::{Checked, Laws, judged};
use crate::walk::child::Running;
use crate::walk::live::{self, Census, Ended, Walked};

/// What a run of walks asks: its seeds, from the first to the last, the steps of each, and the
/// folder each walk is written to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// The first seed.
    pub first: u64,
    /// The last seed.
    pub last: u64,
    /// The steps of each walk.
    pub steps: u64,
    /// The folder each walk is written to, as `walk-<seed>.jsonl`.
    pub record: PathBuf,
}

/// What a run of walks says: a finding for each walk that differed, and its notes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    /// One finding a walk that differed.
    pub findings: Vec<String>,
    /// The notes: the seeds first, then the counts and the census.
    pub notes: Vec<String>,
}

/// Walks every seed `asked` names with the model of the repository at `root`.
///
/// # Errors
///
/// A [`Fault`] where the model cannot be started or reached, or a walk cannot be written.
pub fn run(root: &Path, asked: &Asked) -> Result<Said, Fault> {
    std::fs::create_dir_all(&asked.record).map_err(|error| {
        Fault(format!(
            "`{}` cannot be made: {error}",
            asked.record.display()
        ))
    })?;
    let mut model = Running::start(root)?;
    let mut said = Said::default();
    said.notes.push(format!(
        "the walk's seeds are {} to {}, of {} steps each",
        asked.first, asked.last, asked.steps
    ));
    let mut census = Census::default();
    let mut differed = 0_u64;
    for seed in asked.first..=asked.last {
        let walked = live::walk(&mut model, &mut |vector| judge(vector), seed, asked.steps)?;
        let path = asked.record.join(format!("walk-{seed}.jsonl"));
        write(&path, &walked)?;
        census.add(&walked.census);
        if let Some(finding) = finding(&path, seed, asked.steps, &walked) {
            said.findings.push(finding);
            differed = differed.saturating_add(1);
        }
    }
    model.end()?;
    said.notes.extend(notes(&census, differed, asked));
    Ok(said)
}

/// Replays a walk's vector so far against the kernel's driver, its kernel's state read from its
/// last step, which is the one not yet replayed.
fn judge(vector: &crate::form::Vector) -> crate::replay::Replayed {
    let from = u64::try_from(vector.steps.len()).unwrap_or(u64::MAX);
    judged(
        &mut Checked::<KernelDriver>::new(KernelDriver, Laws::default(), from),
        vector,
    )
}

/// Writes a walk's lines to `path`.
fn write(path: &Path, walked: &Walked) -> Result<(), Fault> {
    let mut text = String::new();
    for line in &walked.lines {
        text.push_str(&line.to_string());
        text.push('\n');
    }
    std::fs::write(path, text)
        .map_err(|error| Fault(format!("`{}` cannot be written: {error}", path.display())))
}

/// The finding of a walk that differed, in the repository's form.
#[must_use]
pub fn finding(path: &Path, seed: u64, steps: u64, walked: &Walked) -> Option<String> {
    match &walked.ended {
        Ended::Walked => None,
        Ended::Differed { line, at, why } => Some(format!(
            "[{LINT}] {}:{line}: The walk of seed {seed} differed from the model at {at}: {why}. — fix: Replay it alone with `cargo run -q -p replay -- {}`, or walk the seed again with `cargo run -q -p replay -- --walk {seed} --steps {steps} --record <folder>`, and mend what gave the observation, never the walk, which is what the model observed.",
            path.display(),
            path.display(),
        )),
    }
}

/// The notes of a run: its counts, then what was withdrawn, left unread and known to differ,
/// each the most first.
#[must_use]
pub fn notes(census: &Census, differed: u64, asked: &Asked) -> Vec<String> {
    let walks = asked.last.saturating_sub(asked.first).saturating_add(1);
    let total = |counts: &std::collections::BTreeMap<String, u64>| counts.values().sum::<u64>();
    let mut notes = vec![format!(
        "{walks} walks, {} steps kept: {differed} differed; {} steps withdrawn and {} reads left unread as not built, and {} steps known to differ",
        census.kept,
        total(&census.withdrawn),
        total(&census.unread),
        total(&census.known)
    )];
    for (word, counts) in [
        ("withdrawn", &census.withdrawn),
        ("unread", &census.unread),
        ("known", &census.known),
    ] {
        let mut listed: Vec<(&String, &u64)> = counts.iter().collect();
        listed.sort_by(|one, other| other.1.cmp(one.1).then(one.0.cmp(other.0)));
        notes.extend(
            listed
                .into_iter()
                .map(|(what, count)| format!("{word} {count}: {what}")),
        );
    }
    notes
}
