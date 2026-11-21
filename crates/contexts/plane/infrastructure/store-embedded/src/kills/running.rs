// SPDX-License-Identifier: Apache-2.0
//! The parent's side of a child: each word as its line is read, through the harness's own
//! parser, and the end of the process. A child of the control with no journal is ended only once
//! it has said that it holds inside its step; one that ends its output, or begins a step past it,
//! before it says so is found in words, as a stop, and never waited for.

use std::io::{BufRead, BufReader};
use std::process::Child as Process;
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
    /// It holds inside its fourth step, as the child with no journal does.
    InsideAStep,
    /// It never holds.
    Never,
}

/// MEASURING: where each kill fell, by the last thing its child said before it.
pub(super) type Fell = Arc<Mutex<Vec<&'static str>>>;

/// MEASURING: names the last thing a child's line said.
fn kind(line: &str) -> &'static str {
    match Word::parse(line) {
        Some(Word::Opened(_)) => "opened",
        Some(Word::Begun(_)) => "begun",
        Some(Word::Acknowledged(_)) => "acknowledged",
        Some(Word::Stopped(_)) => "stopped",
        Some(Word::Held(_)) => "held",
        None if line == "written" => "written",
        None => "",
    }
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
    /// MEASURING: the last thing it said.
    last: Arc<Mutex<&'static str>>,
    /// MEASURING: where each kill fell.
    fell: Fell,
}

impl Running {
    /// Returns the parent's side of `process`, reading its standard output on a thread of its
    /// own.
    pub(super) fn new(mut process: Process, holds: Holds, fell: Fell) -> Self {
        let (says, words) = channel();
        let out = process.stdout.take();
        let last = Arc::new(Mutex::new("nothing"));
        let seen = Arc::clone(&last);
        thread::spawn(move || {
            let lines = out.into_iter().flat_map(|out| BufReader::new(out).lines());
            for word in lines.map_while(Result::ok).filter_map(|line| {
                let said = kind(&line);
                if !said.is_empty() {
                    *seen.lock().unwrap_or_else(PoisonError::into_inner) = said;
                }
                Word::parse(&line)
            }) {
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
            last,
            fell,
        }
    }

    /// Returns the next word, keeping where the child stands, or none once its output has
    /// ended.
    fn next(&mut self) -> Option<Word> {
        let word = self.words.recv().ok()?;
        match word {
            Word::Opened(k) => self.opened = Some(k),
            Word::Begun(k) => self.begun = k,
            Word::Held(_) => self.held = true,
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
            let last = *self.last.lock().unwrap_or_else(PoisonError::into_inner);
            self.fell
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(last);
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
