// SPDX-License-Identifier: Apache-2.0
//! An act admitted through the store (§8.1): the store's time, a conversation with the kernel's
//! `Admit`, and the verdict committed as one step, or counted where it refuses, under the act's
//! author as the kernel names it (`Made::author`); or, where the kernel found the act recorded
//! under its key, a retry answered with the act as recorded, writing nothing. The machine
//! decides nothing: the verdict is the kernel's, each fact's keys are the kernel's
//! (`ledger::keys::of`), and the step lands only where the store says the head and each signal it
//! rests on are the ones read. A read, an advance of the anchor or a commit that finds them moved
//! decides again, from the time.
//!
//! The answer is given only once the store answers the commit, which it does only once the step
//! is durable (§8.1, step 6); a store with no failover gives no more than that.

pub(crate) mod step;

use kernel::acts::Made;
use kernel::admit::Admit;
use kernel::shape::ask::Verdict;
use kernel::shape::parties::Principal;
use store::{Anchor, Beside, Commit, Error, Ledger};

use crate::converse::{AGAIN, Asking, Conversed, Halt};
use crate::machine::{Admission, Failed, Machine};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Admits the act `made`, made by `acting`, whose content is `content`: the kernel decides
    /// it, and its verdict is committed as one step; a refusal is counted, and what fell due on
    /// its way, where anything did, is committed alone.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, where the kernel stops at a check it has not built, asks only
    /// what the machine has not built, decides what the step cannot hold yet, or the store reads
    /// at another era than the anchor's, or in a space the anchor holds no generation of; a
    /// fault, where
    /// its answers do not fit together, the act is in a space the machine does not serve, or the
    /// head moves under 16 decisions in a row; the store's error, where a call fails; and
    /// unsure, where the commit was made and not answered.
    pub async fn admit(
        &self,
        acting: &Principal,
        made: &Made,
        content: &[u8],
    ) -> Result<Admission, Failed> {
        if made.space != self.setting.space {
            return Err(Failed::Fault(format!(
                "the act is in the space `{}`, which the machine does not serve",
                made.space.0.0
            )));
        }
        for _ in 0..AGAIN {
            match self.decide(acting, made, content).await {
                Ok(admission) => return Ok(admission),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(Failed::Fault(format!(
            "the space's head moved under {AGAIN} decisions in a row"
        )))
    }

    /// Decides the act once, from the store's time: a conversation, then its verdict settled.
    async fn decide(
        &self,
        acting: &Principal,
        made: &Made,
        content: &[u8],
    ) -> Result<Admission, Halt> {
        let now = self.store.time().await?;
        match self.converse::<Admit>(made, acting, now).await? {
            Conversed::Gave {
                output,
                mut asking,
                known,
            } => {
                self.settle(made, output, &mut asking, &known, content)
                    .await
            }
            Conversed::Stopped(what) => Err(Halt::Failed(Failed::NotBuilt(what))),
        }
    }

    /// Commits a verdict's step, where it has an entry, and counts a refusal once its step, if
    /// any, has landed; answers a retry that found its act recorded, writing and counting
    /// nothing (§8.1, step 2).
    async fn settle(
        &self,
        made: &Made,
        verdict: Verdict,
        asking: &mut Asking<'_>,
        known: &kernel::shape::ask::Answers,
        content: &[u8],
    ) -> Result<Admission, Halt> {
        if verdict.retried {
            return Ok(Admission::Retried {
                verdict: Box::new(verdict),
            });
        }
        let at = if verdict.entries().next().is_some() {
            let step = self.step(&verdict, asking, known, content).await?;
            match self.anchor.advance(self.advance(asking, &step)).await {
                Ok(_) => {}
                // Another writer moved the anchor past what this decision would: its step landed
                // or is landing, so the head has moved, or will, under this decision.
                Err(Error::AdvanceBehind) => return Err(Halt::Moved),
                Err(error) => return Err(error.into()),
            }
            match self.store.commit(step).await {
                Ok(Commit::Landed(at)) => Some(at),
                // A commit refused as behind in time is moved too: the store's time never runs
                // back, so an entry later than this decision's time was landed by another writer,
                // before the first read pinned the head after it.
                Ok(Commit::Moved(_)) | Err(Error::TimeBehind) => return Err(Halt::Moved),
                Err(Error::Unavailable) => {
                    return Err(Halt::Failed(Failed::Unsure(Error::Unavailable)));
                }
                Err(error) => return Err(error.into()),
            }
        } else {
            None
        };
        match (&verdict.act, at) {
            (Ok(_), Some(at)) => Ok(Admission::Landed {
                at,
                verdict: Box::new(verdict),
            }),
            (Ok(_), None) => Err(Halt::fault("an admitted act made no entry".to_owned())),
            (Err(refusal), at) => {
                let author = made.author(asking.acting);
                let counted = self
                    .store
                    .count(&self.setting.space, refusal, &author)
                    .await?;
                Ok(Admission::Refused {
                    verdict: Box::new(verdict),
                    at,
                    counted,
                })
            }
        }
    }
}
