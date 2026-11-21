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

use super::held::{HELD, HOLDS_AT};

/// Names whether a child holds itself inside its fourth step, and is ended only once it says
/// so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Holds {
    /// It holds inside its fourth step, as the child with no journal does.
    InsideAStep,
    /// It never holds.
    Never,
}

/// What the parent hears of a child: a word of the harness, or that it holds.
enum Heard {
    /// A word.
    Word(Word),
    /// The child holds inside its step.
    Held,
    /// MEASURING: the child wrote a step's rows.
    Written,
}

/// MEASURING: where each kill fell, by the last thing its child said before it.
pub(super) type Fell = Arc<Mutex<Vec<&'static str>>>;

/// A child started on a place, with what it said that is not read yet.
pub(super) struct Running {
    /// The process.
    process: Process,
    /// What it says as each line is read, and none once its output has ended.
    heard: Receiver<Heard>,
    /// Whether it holds inside a step, and is ended only once it says so.
    holds: Holds,
    /// Whether it said so.
    held: bool,
    /// The step it opened at, once it said it.
    opened: Option<u64>,
    /// The last step it began.
    begun: u64,
    /// MEASURING: the last thing it said.
    last: &'static str,
    /// MEASURING: where each kill fell.
    fell: Fell,
}

impl Running {
    /// Returns the parent's side of `process`, reading its standard output on a thread of its
    /// own; where it holds, the line `held` is heard beside the words.
    pub(super) fn new(mut process: Process, holds: Holds, fell: Fell) -> Self {
        let (says, heard) = channel();
        let out = process.stdout.take();
        thread::spawn(move || {
            let lines = out.into_iter().flat_map(|out| BufReader::new(out).lines());
            for each in lines.map_while(Result::ok).filter_map(|line| {
                if holds == Holds::InsideAStep && line == HELD {
                    Some(Heard::Held)
                } else if line == "written" {
                    Some(Heard::Written)
                } else {
                    Word::parse(&line).map(Heard::Word)
                }
            }) {
                if says.send(each).is_err() {
                    break;
                }
            }
        });
        Self {
            process,
            heard,
            holds,
            held: false,
            opened: None,
            begun: 0,
            last: "nothing",
            fell,
        }
    }

    /// MEASURING: keeps the last thing the child said.
    fn mark(&mut self, heard: &Heard) {
        self.last = match heard {
            Heard::Word(Word::Opened(_)) => "opened",
            Heard::Word(Word::Begun(_)) => "begun",
            Heard::Word(Word::Acknowledged(_)) => "acknowledged",
            Heard::Word(Word::Stopped(_)) => "stopped",
            Heard::Held => "held",
            Heard::Written => "written",
        };
    }

    /// Returns the next word, keeping where the child stands, or none once it holds or its
    /// output has ended; the harness asks for no word after it is given none.
    fn next(&mut self) -> Option<Word> {
        let mut heard = self.heard.recv().ok()?;
        self.mark(&heard);
        while matches!(heard, Heard::Written) {
            heard = self.heard.recv().ok()?;
            self.mark(&heard);
        }
        match heard {
            Heard::Word(word) => {
                match word {
                    Word::Opened(k) => self.opened = Some(k),
                    Word::Begun(k) => self.begun = k,
                    Word::Acknowledged(_) | Word::Stopped(_) => {}
                }
                Some(word)
            }
            Heard::Held => {
                self.held = true;
                None
            }
            Heard::Written => None,
        }
    }

    /// Reads, into `said`, what a child that holds says until it holds; returns why it never
    /// will, where it ended its output or began a step past the one it holds inside.
    fn holding(&mut self, said: &mut Vec<Word>) -> Option<String> {
        loop {
            let inside = self.opened.map(|opened| opened + HOLDS_AT);
            if let Some(inside) = inside
                && self.begun > inside
            {
                return Some(format!(
                    "the child began step {} without saying `{HELD}` inside step {inside}",
                    self.begun
                ));
            }
            match self.next() {
                Some(word) => said.push(word),
                None if self.held => return None,
                None => return Some(format!("the child's output ended before it said `{HELD}`")),
            }
        }
    }
}

impl Child for Running {
    fn said(&mut self) -> impl Future<Output = Result<Option<Word>, Error>> + Send {
        std::future::ready(Ok(self.next()))
    }

    fn end(mut self, spins: u64) -> impl Future<Output = Result<Ended, Error>> + Send {
        let mut said = Vec::new();
        let never = if self.holds == Holds::InsideAStep && !self.held {
            self.holding(&mut said)
        } else {
            None
        };
        let mut spun = 0_u64;
        for _ in 0..spins {
            spun = std::hint::black_box(spun.wrapping_add(1));
        }
        let ended = self.process.kill().and_then(|()| {
            let rest: Vec<Heard> = self.heard.iter().collect();
            for heard in &rest {
                self.mark(heard);
            }
            self.fell
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(self.last);
            said.extend(rest.into_iter().filter_map(|heard| match heard {
                Heard::Word(word) => Some(word),
                Heard::Held | Heard::Written => None,
            }));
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
