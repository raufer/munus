// SPDX-License-Identifier: Apache-2.0
//! A conversation with a decider of the kernel over the store: rounds of questions, each answered
//! from the store's reads at one head, until the decider gives its output (§8.1, step 2). The
//! first read pins the space's head; a read at another head ends the conversation, and it starts
//! again from an empty table, so that nothing is decided on answers read at two heads. A question
//! the machine has not built is left unanswered; a round whose every question is such stops the
//! act as not built, naming them.

use std::collections::BTreeMap;

use kernel::shape::ask::{Answers, Asked, Decider, Question, decide};
use kernel::shape::ledger::{Bookmark, Name, Space, Time};
use kernel::shape::parties::Principal;
use store::{Anchor, Anchored, Beside, Era, Ledger};

use crate::machine::{Failed, Machine};

/// The most rounds a decider is given in one conversation.
pub(crate) const ROUNDS: usize = 16;

/// The most times a conversation starts again, its head having moved.
pub(crate) const AGAIN: usize = 16;

/// Why an answer was not given: the head moved under the conversation, or the machine failed.
#[derive(Debug)]
pub(crate) enum Halt {
    /// A read found the space's head other than the one the conversation pinned.
    Moved,
    /// The machine failed.
    Failed(Failed),
}

impl From<Failed> for Halt {
    fn from(failed: Failed) -> Self {
        Self::Failed(failed)
    }
}

impl Halt {
    /// The halt of a fault in the machine's own words.
    pub(crate) const fn fault(words: String) -> Self {
        Self::Failed(Failed::Fault(words))
    }
}

impl From<store::Error> for Halt {
    fn from(error: store::Error) -> Self {
        Self::Failed(Failed::Store(error))
    }
}

/// What one conversation reads at and hands out: the acting principal, the time, the anchor as
/// it stood when the conversation began, the era and the head its first read pinned, and the most
/// ids of each kind it handed.
#[derive(Debug)]
pub(crate) struct Asking<'a> {
    /// The principal that acts or reads.
    pub(crate) acting: &'a Principal,
    /// The store's time.
    pub(crate) now: Time,
    /// The anchor as it stood.
    pub(crate) anchored: Anchored,
    /// The era and the head the first read found.
    pub(crate) pinned: Option<(Era, Bookmark)>,
    /// The most ids of each kind handed, by the kind's word.
    pub(crate) handed: BTreeMap<Name, u32>,
}

impl Asking<'_> {
    /// The anchor's count of made ids of the kind `word` in `space`, as it stood when the
    /// conversation began.
    pub(crate) fn count(&self, space: &Space, word: &Name) -> u64 {
        (self.anchored.counts)
            .get(&(space.clone(), word.clone()))
            .copied()
            .unwrap_or_default()
    }

    /// Pins the era and the head a read was made at, where nothing is pinned; else holds that
    /// they are the ones pinned.
    ///
    /// # Errors
    ///
    /// [`Halt::Moved`] where they are not.
    pub(crate) fn pin(&mut self, era: Era, head: Bookmark) -> Result<(), Halt> {
        match self.pinned {
            None => {
                self.pinned = Some((era, head));
                Ok(())
            }
            Some(pinned) if pinned == (era, head) => Ok(()),
            Some(_) => Err(Halt::Moved),
        }
    }
}

/// What a conversation came to: the decider's output with what it was read at and the table it
/// was decided on, or the words of a check or a question not built.
#[derive(Debug)]
pub(crate) enum Conversed<'a, O> {
    /// The decider gave its output.
    Gave {
        /// The output.
        output: O,
        /// What it was read at.
        asking: Asking<'a>,
        /// The answers it was decided on.
        known: Box<Answers>,
    },
    /// The decider stopped at a check not built, or asked only what the machine has not built.
    Stopped(String),
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Converses with the decider `D` over `happened`, as `acting`, at `now`.
    ///
    /// # Errors
    ///
    /// A [`Failed`] where a call of the store fails, the kernel's answers do not fit together,
    /// the decider gives no output in [`ROUNDS`] rounds, or the head moves under [`AGAIN`]
    /// conversations in a row.
    pub(crate) async fn converse<'a, D: Decider>(
        &self,
        happened: &D::Happened,
        acting: &'a Principal,
        now: Time,
    ) -> Result<Conversed<'a, D::Output>, Failed> {
        for _ in 0..AGAIN {
            let anchored = self.anchor.read().await.map_err(Failed::Store)?;
            let mut asking = Asking {
                acting,
                now,
                anchored,
                pinned: None,
                handed: BTreeMap::new(),
            };
            match self.rounds::<D>(happened, &mut asking).await {
                Ok(Rounds::Gave(output, known)) => {
                    return Ok(Conversed::Gave {
                        output,
                        asking,
                        known,
                    });
                }
                Ok(Rounds::Stopped(what)) => return Ok(Conversed::Stopped(what)),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(Failed::Fault(format!(
            "the space's head moved under {AGAIN} conversations in a row"
        )))
    }

    /// The rounds of one conversation, from an empty table.
    async fn rounds<D: Decider>(
        &self,
        happened: &D::Happened,
        asking: &mut Asking<'_>,
    ) -> Result<Rounds<D::Output>, Halt> {
        let mut known = Answers::default();
        for _ in 0..ROUNDS {
            let asked = decide::<D>(happened, asking.now, &known)
                .map_err(|fault| Halt::fault(fault.0.to_owned()))?;
            let questions = match asked {
                Asked::Output(output) => return Ok(Rounds::Gave(output, Box::new(known))),
                Asked::NotBuilt(what) => return Ok(Rounds::Stopped(what.0.to_owned())),
                Asked::Questions(questions) => questions,
            };
            let mut unanswered = Vec::new();
            for question in &questions {
                if !self.answer(asking, question, &mut known).await? {
                    unanswered.push(kind(question));
                }
            }
            if unanswered.len() == questions.len() {
                return Ok(Rounds::Stopped(format!(
                    "the machine answers no question `{}`",
                    unanswered.join("`, `")
                )));
            }
        }
        Err(Halt::fault(format!(
            "the decider gave no output in {ROUNDS} rounds"
        )))
    }
}

/// What the rounds of one conversation came to.
#[derive(Debug)]
enum Rounds<O> {
    /// The output, and the answers it was decided on.
    Gave(O, Box<Answers>),
    /// The words of what was not built.
    Stopped(String),
}

/// The name of a question's kind.
fn kind(question: &Question) -> String {
    let named = format!("{question:?}");
    named.split('(').next().unwrap_or_default().to_owned()
}
