// SPDX-License-Identifier: Apache-2.0
//! A run of walks from fresh seeds: the model started beside the walk, each seed walked against
//! the kernel's driver, its fold and its standing reads, each walk written as a vector, and what
//! a run says: a finding for each walk that differed, and the census as notes.

use std::path::{Path, PathBuf};

use crate::driver::{Driver, Fault};
use crate::form::Vector;
use crate::kernel::{Kernel, KernelDriver};
use crate::replay::Replayed;
use crate::report::LINT;
use crate::walk::checked::{Checked, Laws, judged};
use crate::walk::child::{self, Running};
use crate::walk::live::{self, Census, Ended, Walked};

/// What a command line of a run of walks takes, as its fix says it.
const TAKES: &str = "Give `--walk FIRST[-LAST] --steps N --record FOLDER`, the seeds from the first to the last, the last no smaller than the first.";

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

impl Asked {
    /// Reads the command line of a run of walks, `args` without the program's name: `--walk
    /// FIRST[-LAST] --steps N --record FOLDER`, each once, in any order, and nothing else.
    ///
    /// # Errors
    ///
    /// Why, with its fix, for a command line it does not take: a flag missing or without its
    /// value, a number that is none, seeds that run back from the first to the last, walks of no
    /// step, or a word beyond the flags: each would run no walk and say that none differed.
    pub fn read(args: &[String]) -> Result<Self, String> {
        let mut rest = args.to_vec();
        let mut take = |flag: &str| {
            let at = rest.iter().position(|arg| arg == flag)?;
            let value = rest.get(at + 1).cloned();
            rest.drain(at..(at + 2).min(rest.len()));
            value
        };
        let (seeds, steps, record) = (take("--walk"), take("--steps"), take("--record"));
        let refused = |why: &str| format!("{why}. — fix: {TAKES}");
        let seeds = seeds.ok_or_else(|| refused("The command line names no seeds"))?;
        let (first, last) = seeds.split_once('-').unwrap_or((&seeds, &seeds));
        let number = |text: &str| text.parse::<u64>().ok();
        let (Some(first), Some(last)) = (number(first), number(last)) else {
            return Err(refused(&format!("The seeds `{seeds}` are no numbers")));
        };
        if last < first {
            return Err(refused(&format!(
                "The seeds `{seeds}` run back, from {first} to {last}"
            )));
        }
        let steps = steps
            .as_deref()
            .and_then(number)
            .ok_or_else(|| refused("The command line names no number of steps"))?;
        if steps == 0 {
            return Err(refused(
                "The walks are of 0 steps, so none would walk anything",
            ));
        }
        let record = record
            .filter(|folder| !folder.is_empty() && !folder.starts_with("--"))
            .ok_or_else(|| refused("The command line names no folder to write the walks to"))?;
        if let Some(word) = rest.first() {
            return Err(refused(&format!(
                "The word `{word}` is no part of a run of walks"
            )));
        }
        Ok(Self {
            first,
            last,
            steps,
            record: PathBuf::from(record),
        })
    }
}

/// Returns the exit of a run: 0 where no walk differed, 1 where one did, and 2 where the model
/// could not be run or reached.
#[must_use]
pub fn exit(ran: &Result<Said, Fault>) -> u8 {
    match ran {
        Ok(said) if said.findings.is_empty() => 0,
        Ok(_) => 1,
        Err(_) => 2,
    }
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
    let mut model = Running::start(child::model(root))?;
    let mut said = Said::default();
    said.notes.push(format!(
        "the walk's seeds are {} to {}, of {} steps each",
        asked.first, asked.last, asked.steps
    ));
    let mut census = Census::default();
    let mut differed = 0_u64;
    for seed in asked.first..=asked.last {
        let walked = live::walk(
            &mut model,
            &mut |vector| judge(KernelDriver, vector),
            seed,
            asked.steps,
        )?;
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

/// Replays a walk's vector so far through `inner`, as a run replays it through the kernel's
/// driver: the state read from the vector's last step alone, the one not replayed before, and
/// against the fold of the verdicts from the start, so that a fault at an earlier step is found
/// there too.
pub fn judge<D: Driver<State = Kernel>>(inner: D, vector: &Vector) -> Replayed {
    let from = u64::try_from(vector.steps.len()).unwrap_or(u64::MAX);
    judged(&mut Checked::<D>::new(inner, Laws::default(), from), vector)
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

/// The notes of a run: its counts, then what was withdrawn, left unread, first or after an answer,
/// and known to differ, each the most first.
#[must_use]
pub fn notes(census: &Census, differed: u64, asked: &Asked) -> Vec<String> {
    let walks = asked.last.saturating_sub(asked.first).saturating_add(1);
    let total = |counts: &std::collections::BTreeMap<String, u64>| counts.values().sum::<u64>();
    let mut notes = vec![format!(
        "{walks} walks, {} steps kept: {differed} differed; {} steps withdrawn and {} reads left unread as not built, {} of them answered before, and {} steps known to differ",
        census.kept,
        total(&census.withdrawn),
        total(&census.unread).saturating_add(total(&census.answered)),
        total(&census.answered),
        total(&census.known)
    )];
    for (word, counts) in [
        ("withdrawn", &census.withdrawn),
        ("unread", &census.unread),
        ("unread, answered before", &census.answered),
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
