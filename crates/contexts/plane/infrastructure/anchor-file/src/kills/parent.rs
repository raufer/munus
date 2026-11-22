// SPDX-License-Identifier: Apache-2.0
//! The parent's side: it starts a child on the anchor's file, reads its words through the storage
//! suite's parser, ends it with a signal it cannot catch where its aim says, and then judges the
//! file on a new handle: whole, at one step, never behind what was acknowledged nor past what was
//! begun.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use store::{Anchor, Anchored};
use store_suite::kills::Word;

use super::child::{at_once, checkpoint};
use super::{DOES, Does, PLACE};
use crate::FileAnchor;

/// How many kills, of every eight, spin from the child's start without waiting for a word.
const AT_START: u64 = 1;

/// The most steps a drawn kill waits for the child to begin: each step is two writes of the file,
/// each about ten milliseconds on a laptop, so the aim stays near the opening.
const NEAR: u64 = 3;

/// The most spins between the word a kill waits for and the signal.
const SPINS: u64 = 20_000;

/// Draws numbers from a seed: splitmix64.
struct Draws(u64);

impl Draws {
    /// Returns a number below `bound`, or 0 where it is 0.
    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (mixed ^ (mixed >> 31)) % bound.max(1)
    }
}

/// Holds how the kills of a run fell, and what the next file of each held write held.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Tally {
    /// How many kills were made and judged.
    pub(super) kills: u64,
    /// How many fell inside a step: after the child began it and before it was acknowledged.
    pub(super) inside: u64,
    /// How many spun from the child's start.
    pub(super) at_start: u64,
    /// For each child that held inside its write, the step and whether the next file held a part
    /// of the step's bytes and not all of them.
    pub(super) reached: Vec<(u64, bool)>,
}

/// Returns the step the anchor holds whole: its era, where every value of the step at that number
/// stands, and a checkpoint of that step or the one before, its bytes those of its number.
///
/// # Errors
///
/// What it holds in words, where it is no whole step.
pub(super) fn whole(held: &Anchored) -> Result<u64, String> {
    let j = held.era.0;
    let mut at_j = Anchored::default();
    if j > 0 {
        at_j = at_j
            .advanced(&super::child::advance(j))
            .map_err(|error| error.code().to_owned())?;
    }
    let numbered = held.checkpoint.as_ref().map(|kept| kept.number);
    let before = j.checked_sub(1).filter(|before| *before > 0);
    let checkpoint_whole = held
        .checkpoint
        .as_ref()
        .is_none_or(|kept| *kept == checkpoint(kept.number));
    let held_at_j = Anchored {
        checkpoint: None,
        ..held.clone()
    };
    if held_at_j == at_j && checkpoint_whole && (numbered == Some(j) || numbered == before) {
        Ok(j)
    } else {
        Err(format!("the anchor holds no whole step: {held:?}"))
    }
}

/// Returns what a child said and did, from its start to its end, read as words.
struct Ended {
    /// Every word it said, in order.
    said: Vec<Word>,
    /// Whether the signal ended it.
    killed: bool,
    /// For a child that held inside its write, the bytes of the next file when it said so.
    next: Option<Vec<u8>>,
}

/// Starts the child named by `test` on the file at `place`, as `does` says, reads its words until
/// it has begun `aim` steps or held, spins, ends it and reads the rest.
fn ended(test: &str, place: &Path, does: Does, (aim, spins): (u64, u64)) -> Result<Ended, String> {
    let binary = std::env::current_exe().map_err(|_| "the test binary has no path".to_owned())?;
    let mut process = Command::new(binary)
        .args(["--exact", test, "--nocapture"])
        .env(PLACE, place)
        .env(DOES, does.word())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "the child did not start".to_owned())?;
    let out = process.stdout.take().ok_or("the child has no output")?;
    let mut words = BufReader::new(out)
        .lines()
        .map_while(Result::ok)
        .filter_map(|line| Word::parse(&line));
    let (mut said, mut next) = (Vec::new(), None);
    let mut begun = 0;
    while does.holds() || begun < aim {
        let Some(word) = words.next() else { break };
        begun += u64::from(matches!(word, Word::Begun(_)));
        let (stops, held) = (
            matches!(word, Word::Stopped(_)),
            matches!(word, Word::Held(_)),
        );
        said.push(word);
        if held && does == Does::HoldsInItsWrite {
            next = Some(std::fs::read(next_of(place)).unwrap_or_default());
        }
        if stops || held {
            break;
        }
    }
    let mut spun = 0_u64;
    for _ in 0..spins {
        spun = std::hint::black_box(spun.wrapping_add(1));
    }
    let killed = process.kill().and_then(|()| process.wait());
    said.extend(words);
    let status = killed.map_err(|_| "the child could not be ended".to_owned())?;
    Ok(Ended {
        said,
        // A process ended by a signal has no code of its own.
        killed: status.code().is_none(),
        next,
    })
}

/// Returns the path of the next file of the anchor's file at `place`.
fn next_of(place: &Path) -> PathBuf {
    let mut next = place.as_os_str().to_owned();
    next.push(".next");
    PathBuf::from(next)
}

/// Returns the last of the words that a kind of word gives a number for.
fn last(said: &[Word], number: impl Fn(&Word) -> Option<u64>) -> Option<u64> {
    said.iter().rev().find_map(number)
}

/// Runs `kills` kills of children of the test named `test` on the anchor's file at `place`, as
/// `does` says, the aim of each drawn from `seed`; returns how they fell, or the first that the
/// judge broke, in words that name it.
///
/// # Errors
///
/// The kill, its aim and what the child said last, and what was wrong.
pub(super) fn run(
    test: &str,
    place: &Path,
    does: Does,
    kills: u64,
    seed: u64,
) -> Result<Tally, String> {
    let mut draws = Draws(seed);
    let mut tally = Tally::default();
    let mut acknowledged = 0;
    for kill in 0..kills {
        let aim = if draws.below(8) < AT_START {
            0
        } else {
            1 + draws.below(NEAR)
        };
        let spins = draws.below(SPINS + 1);
        let named = |found: String, said: &[Word]| {
            let tail: Vec<String> = said.iter().rev().take(3).rev().map(Word::line).collect();
            format!(
                "kill {kill} of {kills}, seed {seed}, aimed at step {aim} with {spins} spins, after {tail:?}: {found}"
            )
        };
        let ended = ended(test, place, does, (aim, spins)).map_err(|found| named(found, &[]))?;
        let said = ended.said.as_slice();
        if let Some(why) = said.iter().find_map(|word| match word {
            Word::Stopped(why) => Some(why.clone()),
            Word::Opened(_) | Word::Begun(_) | Word::Acknowledged(_) | Word::Held(_) => None,
        }) {
            return Err(named(format!("the child stopped: {why}"), said));
        }
        if !ended.killed {
            return Err(named("the child ended by itself".to_owned(), said));
        }
        let begun = last(said, |word| {
            if let Word::Begun(k) = word {
                Some(*k)
            } else {
                None
            }
        });
        let acked = last(said, |word| {
            if let Word::Acknowledged(k) = word {
                Some(*k)
            } else {
                None
            }
        });
        acknowledged = acknowledged.max(acked.unwrap_or_default());
        let anchor = FileAnchor::at(place).map_err(|unopened| {
            named(
                format!("`at` answered `{}`", store::Error::from(unopened).code()),
                said,
            )
        })?;
        let held = at_once(anchor.read())
            .and_then(|answer| answer)
            .map_err(|error| named(format!("`read` answered `{}`", error.code()), said))?;
        let j = whole(&held).map_err(|found| named(found, said))?;
        if j < acknowledged {
            let found =
                format!("the anchor holds step {j}, where step {acknowledged} was acknowledged");
            return Err(named(found, said));
        }
        if begun.is_some_and(|begun| j > begun) {
            return Err(named(
                format!("the anchor holds step {j}, past every step begun"),
                said,
            ));
        }
        if let (Some(next), Some(k)) = (ended.next, begun) {
            let expected = super::format_of_step(&held, k);
            let part =
                !next.is_empty() && next.len() < expected.len() && expected.starts_with(&next);
            tally.reached.push((k, part));
        }
        tally.kills += 1;
        tally.at_start += u64::from(aim == 0 && !does.holds());
        tally.inside += u64::from(begun.is_some() && begun != acked);
    }
    Ok(tally)
}
