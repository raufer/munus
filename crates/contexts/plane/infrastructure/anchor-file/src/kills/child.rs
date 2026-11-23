// SPDX-License-Identifier: Apache-2.0
//! The child's side: it opens the anchor's file, then advances and records step after step, each
//! naming every value at its number, saying each word of the storage suite's harness as a line,
//! until it is ended; a child of a case built to decide at its first kill holds itself inside its
//! fourth step, at the instant its case names, and waits there.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use kernel::shape::ledger::{Generation, Name, Revision, Space};
use store::{Advance, Anchor, Anchored, Checkpoint, Count, Era, Error};
use store_suite::kills::Word;

use super::Does;
use crate::FileAnchor;
use crate::disk::{Disk, Os};
use crate::write::{self, Paths};

/// The step, counted from the child's opening, inside which a child of a built case holds.
pub(super) const HOLDS_AT: u64 = 4;

/// How many steps a child takes at most before it ends by itself.
const LONGEST: u64 = 1_000_000;

/// Returns the space every step names.
pub(super) fn home() -> Space {
    Space(Name("a".to_owned()))
}

/// Returns the advance of step `k`: the era, the home's generation and count of tasks at `k`, and
/// its highest revision issued at `16 k`, all in one advance, so that a part of it is seen.
pub(super) fn advance(k: u64) -> Advance {
    Advance {
        era: Some(Era(k)),
        generations: vec![(home(), Generation(k))],
        counts: vec![Count {
            space: home(),
            kind: Name("task".to_owned()),
            next: k,
        }],
        issued: vec![(home(), Revision(16 * k))],
    }
}

/// Returns the checkpoint of step `k`, whose bytes say its number and whose length varies with it.
pub(super) fn checkpoint(k: u64) -> Checkpoint {
    let length = usize::try_from(k % 300).unwrap_or_default();
    Checkpoint {
        number: k,
        signed: vec![u8::try_from(k % 251).unwrap_or_default(); length],
    }
}

/// Returns what a future answered, polled once: an anchor's calls answer at their first poll.
pub(super) fn at_once<F: Future>(call: F) -> Result<F::Output, Error> {
    let mut call = pin!(call);
    let mut context = Context::from_waker(Waker::noop());
    match call.as_mut().poll(&mut context) {
        Poll::Ready(given) => Ok(given),
        Poll::Pending => Err(Error::Unavailable),
    }
}

/// Writes one word to the parent, as the one line it reads.
#[expect(
    clippy::disallowed_methods,
    reason = "OUT-001: the kill tests' child speaks to its parent through its standard output alone, one word a line, which the parent reads back as words"
)]
fn say(word: &Word) {
    let mut out = io::stdout().lock();
    // A word the parent cannot read is lost with the child, which is being ended.
    let _ = writeln!(out, "{}", word.line()).and_then(|()| out.flush());
}

/// Waits to be ended, and never returns.
fn wait() -> ! {
    loop {
        std::thread::park();
    }
}

/// The file system as it is, but that the write of step [`HOLDS_AT`]'s advance stops after half its
/// bytes, says that it holds and waits; written in place of the anchor's file where `in_place`
/// says so, with no file beside it and no rename.
struct Holding {
    /// Whether this step is the one held inside.
    armed: bool,
    /// The step, to say that it holds inside it.
    step: u64,
    /// The anchor's file, written in place where `in_place` is.
    file: PathBuf,
    /// Whether the write is made in place, the case that must break.
    in_place: bool,
}

impl Disk for Holding {
    type Lock = <Os as Disk>::Lock;
    type Writing = <Os as Disk>::Writing;

    fn resolve(&self, path: &Path) -> io::Result<PathBuf> {
        Os.resolve(path)
    }

    fn exists(&self, path: &Path) -> io::Result<bool> {
        Os.exists(path)
    }

    fn lock(&self, path: &Path) -> io::Result<Self::Lock> {
        Os.lock(path)
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        Os.read(path)
    }

    fn create(&self, path: &Path) -> io::Result<Self::Writing> {
        Os.create(if self.in_place { &self.file } else { path })
    }

    fn write(&self, file: &mut Self::Writing, bytes: &[u8]) -> io::Result<()> {
        if !self.armed {
            return Os.write(file, bytes);
        }
        let (first, _) = bytes.split_at(bytes.len() / 2);
        Os.write(file, first)?;
        say(&Word::Held(self.step));
        wait()
    }

    fn sync(&self, file: &Self::Writing) -> io::Result<()> {
        Os.sync(file)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if self.in_place {
            Ok(())
        } else {
            Os.rename(from, to)
        }
    }

    fn sync_folder(&self, folder: &Path) -> io::Result<()> {
        Os.sync_folder(folder)
    }
}

/// Takes step `k` as `does` says, the advance and then the record; returns what stopped it.
fn stepped(
    anchor: &FileAnchor,
    paths: &Paths,
    does: Does,
    k: u64,
    opened: u64,
) -> Result<(), String> {
    let armed = k == opened + HOLDS_AT;
    let failed = |call: &str, error: Error| format!("`{call}` answered `{}`", error.code());
    let held = |in_place| Holding {
        armed,
        step: k,
        file: paths.file.clone(),
        in_place,
    };
    if does == Does::WritesInTwo && armed {
        let era = Advance {
            era: Some(Era(k)),
            ..Advance::default()
        };
        at_once(anchor.advance(era))
            .and_then(|answer| answer)
            .map_err(|error| failed("advance", error))?;
        say(&Word::Held(k));
        wait();
    }
    let advanced = match does {
        Does::Ships | Does::AcknowledgesFirst | Does::WritesInTwo | Does::HoldsBeforeItsRecord => {
            at_once(anchor.advance(advance(k))).and_then(|answer| answer)
        }
        Does::HoldsInItsWrite => {
            write::changed(&held(false), paths, |now| now.advanced(&advance(k)))
        }
        Does::WritesInPlace => write::changed(&held(true), paths, |now| now.advanced(&advance(k))),
    };
    advanced.map_err(|error| failed("advance", error))?;
    if does == Does::HoldsBeforeItsRecord && k == opened + 1 {
        say(&Word::Held(k));
        wait();
    }
    let recorded = at_once(anchor.record(checkpoint(k))).and_then(|answer| answer);
    recorded.map_err(|error| failed("record", error)).map(drop)
}

/// Returns the step the anchor holds, having first recorded that step's checkpoint where a kill
/// between its advance and its record left the checkpoint behind: a writer finishes the step it
/// finds half done before it takes the next.
pub(super) fn resumed(anchor: &FileAnchor) -> Result<u64, Error> {
    let held: Anchored = at_once(anchor.read()).and_then(|answer| answer)?;
    let k = held.era.0;
    let behind = held.checkpoint.as_ref().is_none_or(|kept| kept.number < k);
    if k > 0 && behind {
        at_once(anchor.record(checkpoint(k))).and_then(|answer| answer)?;
    }
    Ok(k)
}

/// Runs as the child on the anchor's file at `place`, as `does` says, until it is ended.
pub(super) fn run(place: &Path, does: Does) {
    let opened = FileAnchor::at(place)
        .map_err(Error::from)
        .and_then(|anchor| {
            let k = resumed(&anchor)?;
            Ok((anchor, k))
        });
    let (anchor, opened) = match opened {
        Ok(opened) => opened,
        Err(error) => return say(&Word::Stopped(format!("`at` answered `{}`", error.code()))),
    };
    let paths = match write::found(&Os, place) {
        Ok(paths) => paths,
        Err(error) => {
            return say(&Word::Stopped(format!(
                "`found` answered `{}`",
                error.code()
            )));
        }
    };
    say(&Word::Opened(opened));
    for k in opened + 1..=opened + LONGEST {
        say(&Word::Begun(k));
        if does == Does::AcknowledgesFirst && k == opened + HOLDS_AT {
            say(&Word::Acknowledged(k));
            say(&Word::Held(k));
            wait();
        }
        if let Err(why) = stepped(&anchor, &paths, does, k, opened) {
            return say(&Word::Stopped(why));
        }
        say(&Word::Acknowledged(k));
    }
}
