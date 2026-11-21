// SPDX-License-Identifier: Apache-2.0
//! The parent's side of a child: each word as its line is read, through the harness's own
//! parser, and the end of the process. A child of the pair is ended only once it has said that it
//! holds inside its step; one that ends its output, or begins a step past it, before it says so is
//! found in words, as a stop, and never waited for.
//!
//! What the held step had left in the store's files is read here, by the files' bytes alone: once
//! when the child begins that step, while it waits at the commit's first point before any row is
//! written, and once when it says that it holds. The child waits there until the parent has read
//! the files and writes it one byte; read without that wait, the files at the step's beginning
//! would hold whatever the child had written before the parent woke.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child as Process, ChildStdin};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use store::Error;
use store_suite::kills::{Child, Ended, Word};

use super::held::HOLDS_AT;

/// Names whether a child holds itself inside its fourth step, and is ended only once it says
/// so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Holds {
    /// It holds inside its fourth step, as each half of the pair's child does.
    InsideAStep,
    /// It never holds.
    Never,
}

/// Names what the step a child holds inside had left in the store's files when it said so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reached {
    /// Part of the step: the files had changed since the child began it.
    Part(u64),
    /// Nothing: the files were as they stood when the child began it, or were never read then.
    Nothing(u64),
}

/// Holds where a child's place is and where what each of its holds reached is kept.
#[derive(Clone, Debug)]
pub(super) struct Watched {
    /// The path of the place's database file.
    pub(super) place: PathBuf,
    /// What each hold reached, in the order the children held.
    pub(super) reached: Arc<Mutex<Vec<Reached>>>,
}

/// A child started on a place, with what it said that is not read yet.
pub(super) struct Running {
    /// The process.
    process: Process,
    /// Each word as its line is read, and none once its output has ended.
    words: Receiver<Word>,
    /// Whether it holds inside a step, and is ended only once it says so.
    holds: Holds,
    /// Whether it said so.
    held: bool,
    /// The step it opened at, once it said it.
    opened: Option<u64>,
    /// The last step it began.
    begun: u64,
    /// Its place and what its hold reached.
    watched: Watched,
    /// The step it holds inside, and the store's files as they stood when it began it.
    began: Option<(u64, Vec<u8>)>,
}

impl Running {
    /// Returns the parent's side of `process`, reading its standard output on a thread of its
    /// own.
    pub(super) fn new(mut process: Process, holds: Holds, watched: Watched) -> Self {
        let (says, words) = channel();
        let out = process.stdout.take();
        thread::spawn(move || {
            let lines = out.into_iter().flat_map(|out| BufReader::new(out).lines());
            for word in lines
                .map_while(Result::ok)
                .filter_map(|line| Word::parse(&line))
            {
                if says.send(word).is_err() {
                    break;
                }
            }
        });
        Self {
            process,
            words,
            holds,
            held: false,
            opened: None,
            begun: 0,
            watched,
            began: None,
        }
    }

    /// Returns the next word, keeping where the child stands, or none once its output has
    /// ended. A child that holds and begins the step it holds inside has the store's files read
    /// and is told to go on; when it says that it holds, what the step reached is kept.
    fn next(&mut self) -> Option<Word> {
        let word = self.words.recv().ok()?;
        match word {
            Word::Opened(k) => self.opened = Some(k),
            Word::Begun(k) => {
                self.begun = k;
                let inside = self.opened.map(|opened| opened + HOLDS_AT);
                if self.holds == Holds::InsideAStep && inside == Some(k) {
                    self.began = Some((k, stored(&self.watched.place)));
                    go(self.process.stdin.as_mut());
                }
            }
            Word::Held(k) => {
                self.held = true;
                let now = stored(&self.watched.place);
                let began = self
                    .began
                    .as_ref()
                    .map(|(at, files)| (*at, files.as_slice()));
                let reached = reached(began, &now, k);
                self.watched
                    .reached
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(reached);
            }
            Word::Acknowledged(_) | Word::Stopped(_) => {}
        }
        Some(word)
    }

    /// Reads, into `said`, what a child that holds says until it says it holds; returns why it
    /// never will, where it ended its output or began a step past the one it holds inside.
    fn holding(&mut self, said: &mut Vec<Word>) -> Option<String> {
        while !self.held {
            let inside = self.opened.map(|opened| opened + HOLDS_AT);
            if let Some(inside) = inside
                && self.begun > inside
            {
                return Some(format!(
                    "the child began step {} without saying that it holds inside step {inside}",
                    self.begun
                ));
            }
            match self.next() {
                Some(word) => said.push(word),
                None => {
                    return Some(
                        "the child's output ended before it said that it holds".to_owned(),
                    );
                }
            }
        }
        None
    }
}

/// Returns what step `k` had left in the store's files: part of it where the files `now` differ
/// from the files as they stood when step `k` began, and nothing where they do not, or where the
/// files were read at the beginning of another step or never.
fn reached(began: Option<(u64, &[u8])>, now: &[u8], k: u64) -> Reached {
    match began {
        Some((at, began)) if at == k && began != now => Reached::Part(k),
        Some(_) | None => Reached::Nothing(k),
    }
}

/// Returns the bytes of the store's files at `place`, the database's and its write-ahead log's
/// one after the other; a file that is not there reads as none.
fn stored(place: &std::path::Path) -> Vec<u8> {
    let mut log = place.as_os_str().to_owned();
    log.push("-wal");
    let mut bytes = std::fs::read(place).unwrap_or_default();
    bytes.extend(std::fs::read(log).unwrap_or_default());
    bytes
}

/// Tells a child waiting at the first point of the step it holds inside to go on: one byte on its
/// standard input.
fn go(stdin: Option<&mut ChildStdin>) {
    if let Some(stdin) = stdin {
        // A child that is gone cannot be told; its output ends, which the parent reads.
        let _ = stdin.write_all(&[1]);
    }
}

impl Child for Running {
    fn said(&mut self) -> impl Future<Output = Result<Option<Word>, Error>> + Send {
        std::future::ready(Ok(self.next()))
    }

    fn end(mut self, spins: u64) -> impl Future<Output = Result<Ended, Error>> + Send {
        let mut said = Vec::new();
        let never = match self.holds {
            Holds::InsideAStep => self.holding(&mut said),
            Holds::Never => None,
        };
        let mut spun = 0_u64;
        for _ in 0..spins {
            spun = std::hint::black_box(spun.wrapping_add(1));
        }
        let ended = self.process.kill().and_then(|()| {
            said.extend(self.words.iter());
            said.extend(never.map(Word::Stopped));
            // A process ended by a signal has no code of its own.
            self.process.wait().map(|status| Ended {
                said,
                killed: status.code().is_none(),
            })
        });
        std::future::ready(ended.map_err(|_| Error::Unavailable))
    }
}

#[cfg(test)]
mod tests {
    use super::{Reached, reached};

    /// A held step reached the store's files only where they changed since it began.
    ///
    /// Scenario: the bytes of a place's files when a child began step 4, and when it held inside
    /// it: once grown by a frame, once the same, once with no reading at the step's beginning,
    /// from a child that never began the step it holds inside, and once grown since a reading at
    /// the beginning of step 3, the step before it.
    ///
    /// Expected behavior:
    /// - the grown files show part of step 4;
    /// - the same files, files never read at the beginning, and files read at the beginning of
    ///   another step show nothing of it.
    #[test]
    fn a_held_step_reached_the_files_only_where_they_changed_since_it_began() {
        let (began, grown) = (b"pages".as_slice(), b"pages and a frame".as_slice());

        let judged = [
            reached(Some((4, began)), grown, 4),
            reached(Some((4, began)), began, 4),
            reached(None, grown, 4),
            reached(Some((3, began)), grown, 4),
        ];

        assert_eq!(
            judged,
            [
                Reached::Part(4),
                Reached::Nothing(4),
                Reached::Nothing(4),
                Reached::Nothing(4)
            ]
        );
    }
}
