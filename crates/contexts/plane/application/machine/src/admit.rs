// SPDX-License-Identifier: Apache-2.0
//! An act admitted through the store (§8.1): the store's time, a conversation with the kernel's
//! `Admit`, and the verdict committed as one step, or counted where it refuses. The machine
//! decides nothing: the verdict is the kernel's, each fact's keys are the kernel's
//! (`ledger::keys::of`), and the step lands only where the store says the head and each signal it
//! rests on are the ones read. A commit that finds them moved decides again, from the time.
//!
//! The answer is given only once the store answers the commit, which it does only once the step
//! is durable (§8.1, step 6); a store with no failover gives no more than that.

mod step;

use kernel::acts::Made;
use kernel::admit::Admit;
use kernel::shape::ask::Verdict;
use kernel::shape::parties::{Author, Principal};
use store::{Anchor, Beside, Commit, Error, Ledger};

use crate::converse::{AGAIN, Asking, Conversed, Halt};
use crate::machine::{Admitted, Failed, Machine};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Admits the act `made`, made by `acting`, whose content is `content`: the kernel decides
    /// it, and its verdict is committed as one step; a refusal is counted, and what fell due on
    /// its way, where anything did, is committed alone.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, where the kernel stops at a check it has not built, asks only
    /// what the machine has not built, or decides what the step cannot hold yet; a fault, where
    /// its answers do not fit together, the act is in a space the machine does not serve, or the
    /// head moves under [`AGAIN`] decisions in a row; the store's error, where a call fails; and
    /// unsure, where the commit was made and not answered.
    pub async fn admit(
        &self,
        acting: &Principal,
        made: &Made,
        content: &[u8],
    ) -> Result<Admitted, Failed> {
        if made.space != self.setting.space {
            return Err(Failed::Fault(format!(
                "the act is in the space `{}`, which the machine does not serve",
                made.space.0.0
            )));
        }
        for _ in 0..AGAIN {
            let now = self.store.time().await.map_err(Failed::Store)?;
            let (verdict, mut asking, known) =
                match self.converse::<Admit>(made, acting, now).await? {
                    Conversed::Gave {
                        output,
                        asking,
                        known,
                    } => (output, asking, known),
                    Conversed::Stopped(what) => return Err(Failed::NotBuilt(what)),
                };
            match self
                .settle(made, verdict, &mut asking, &known, content)
                .await
            {
                Ok(admitted) => return Ok(admitted),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(Failed::Fault(format!(
            "the space's head moved under {AGAIN} decisions in a row"
        )))
    }

    /// Commits a verdict's step, where it has an entry, and counts a refusal once its step, if
    /// any, has landed.
    async fn settle(
        &self,
        made: &Made,
        verdict: Verdict,
        asking: &mut Asking<'_>,
        known: &kernel::shape::ask::Answers,
        content: &[u8],
    ) -> Result<Admitted, Halt> {
        let at = if verdict.entries().next().is_some() {
            let step = self.step(&verdict, asking, known, content).await?;
            self.anchor.advance(self.advance(asking, &step)).await?;
            match self.store.commit(step).await {
                Ok(Commit::Landed(at)) => Some(at),
                Ok(Commit::Moved(_)) => return Err(Halt::Moved),
                Err(Error::Unavailable) => {
                    return Err(Halt::Failed(Failed::Unsure(Error::Unavailable)));
                }
                Err(error) => return Err(error.into()),
            }
        } else {
            None
        };
        match (&verdict.act, at) {
            (Ok(_), Some(at)) => Ok(Admitted::Landed {
                at,
                verdict: Box::new(verdict),
            }),
            (Ok(_), None) => Err(Halt::fault("an admitted act made no entry".to_owned())),
            (Err(refusal), at) => {
                let author = author(asking.acting, made);
                let counted = self
                    .store
                    .count(&self.setting.space, refusal, &author)
                    .await?;
                Ok(Admitted::Refused {
                    verdict: Box::new(verdict),
                    at,
                    counted,
                })
            }
        }
    }
}

/// The author a refusal is counted by: the principal and the seat it named, or, with no seat, the
/// scope's owner; never the capacity or the chain, which the count does not read.
fn author(acting: &Principal, made: &Made) -> Author {
    match &made.seat {
        Some(seat) => Author::Principal {
            principal: acting.clone(),
            seat: seat.clone(),
            capacity: made.capacity.clone(),
            chain: Vec::new(),
        },
        None => Author::Owner(acting.clone()),
    }
}
