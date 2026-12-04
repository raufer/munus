// SPDX-License-Identifier: Apache-2.0
//! The courier's pass through the store (§8.2): the store's time, a conversation with the kernel's
//! `React` over the space read by its due time at one head, and what it records committed as one
//! step. The machine decides nothing: what has fallen due, in what order and to what end, is the
//! kernel's; the pass reads the space's due list through the ledger at the head it pins
//! ([`store::By::Due`]), and the store's list across the spaces ([`store::Courier::due`]) is what a
//! loop of passes reads to find the spaces it passes over.
//!
//! The pass acts for no principal: its conversation is read as the space's owner, whom no
//! question of `React` asks after.

use kernel::react::React;
use kernel::shape::ask::{Answers, Reacted};
use store::{Anchor, Beside, Commit, Error, Ledger, Step};

use crate::admit::step::{not_built, recorded};
use crate::converse::{AGAIN, Asking, Conversed, Halt};
use crate::machine::{Failed, Machine, Pass};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Passes over the space once, as the courier: the kernel's `React` decides what has fallen
    /// due by the store's time, and what it records is committed as one step.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, where the kernel stops at a reaction it has not built, asks only
    /// what the machine has not built, or records what the step cannot hold yet; a fault, where
    /// its answers do not fit together or the head moves under 16 passes in a row; the store's
    /// error, where a call fails; and unsure, where the commit was made and not answered.
    pub async fn react(&self) -> Result<Pass, Failed> {
        for _ in 0..AGAIN {
            match self.pass().await {
                Ok(pass) => return Ok(pass),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(Failed::Fault(format!(
            "the space's head moved under {AGAIN} passes in a row"
        )))
    }

    /// Passes once, from the store's time.
    async fn pass(&self) -> Result<Pass, Halt> {
        let now = self.store.time().await?;
        let space = self.setting.space.clone();
        match self
            .converse::<React>(&space, &self.setting.owner, now)
            .await?
        {
            Conversed::Gave {
                output,
                mut asking,
                known,
            } => self.land(output, &mut asking, &known).await,
            Conversed::Stopped(what) => Err(Halt::Failed(Failed::NotBuilt(what))),
        }
    }

    /// Commits what the pass recorded, where it recorded anything.
    async fn land(
        &self,
        reacted: Reacted,
        asking: &mut Asking<'_>,
        known: &Answers,
    ) -> Result<Pass, Halt> {
        if reacted.due.is_empty() {
            return Ok(Pass::Quiet);
        }
        let step = self.reacted(&reacted, asking, known).await?;
        match self.anchor.advance(self.advance(asking, &step)).await {
            Ok(_) => {}
            Err(Error::AdvanceBehind) => return Err(Halt::Moved),
            Err(error) => return Err(error.into()),
        }
        match self.store.commit(step).await {
            Ok(Commit::Landed(at)) => Ok(Pass::Landed {
                at,
                reacted: Box::new(reacted),
            }),
            Ok(Commit::Moved(_)) | Err(Error::TimeBehind) => Err(Halt::Moved),
            Err(Error::Unavailable) => Err(Halt::Failed(Failed::Unsure(Error::Unavailable))),
            Err(error) => Err(error.into()),
        }
    }

    /// The step that commits what the pass recorded, read at the conversation's era and head.
    ///
    /// # Errors
    ///
    /// Not built, where the pass closes a budget, which the step cannot hold yet, or moves a fact
    /// of a kind the machine does not spell; and as a read of a role or a message a fact's keys
    /// need does.
    async fn reacted(
        &self,
        reacted: &Reacted,
        asking: &mut Asking<'_>,
        known: &Answers,
    ) -> Result<Step, Halt> {
        if !reacted.budgets.is_empty() {
            return Err(not_built(
                "the machine commits no pass that closes a budget",
            ));
        }
        let facts = self.spelled(&reacted.facts, asking, known).await?;
        let (era, expected) = self.pinned(asking).await?;
        Ok(Step {
            space: self.setting.space.clone(),
            era,
            expected,
            signals: Vec::new(),
            entries: (reacted.due.iter())
                .map(|entry| recorded(entry, &[]))
                .collect(),
            facts,
            measures: Vec::new(),
            heads: reacted.heads.clone(),
            worked: None,
        })
    }
}
