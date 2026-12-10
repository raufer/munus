// SPDX-License-Identifier: Apache-2.0
//! A signal heard through the store (§1.3): the store's time, a conversation with the kernel's
//! decider of the signal, all at one head, and what it heard kept beside the ledger and then what
//! followed on its way committed as one step. A signal takes no revision (§9, clause 7): what the
//! plane keeps of it is never in a step, and its place in the order is the revision its decider
//! read at. The machine decides nothing: what is kept, and what followed, are the kernel's.
//!
//! What the plane keeps of a pull is its turn, which the store keeps over the turn the decider
//! was answered (`store::Beside::pull`): where a step or another pull moved it since, nothing is
//! kept and the pull is decided again from the time, as an act on a moved head is. So a pull
//! answered `ok` has its turn kept, and one whose keep was lost, decided again, finds the turn it
//! kept and fetches nothing twice. What it keeps of a cursor shown through is its position, the
//! signal's last value under a key of the machine's spelling (`spell::cursor`), with the place in
//! the order its decider read at, over the position it found kept (`store::Beside::keep_over`), so
//! that two cursors at once never move it back; the furthest a registration reported is the
//! kernel's fold's, which the machine does not compute, so a cursor behind the one kept stops as
//! not built. What it keeps of a heartbeat is when it came, spelled (`spell::beat`), and when the
//! hold it names next falls due with it, the kernel's whole next due time, under the hold's id at
//! the place in the order its decider read the hold at, over the heartbeat it found kept, as a
//! cursor is. The store keeps it only where no step moved the hold since that place, so a heartbeat
//! made again after its answer was lost is the one renewal, and one decided before a step that
//! moved its hold, work under it or its end, is decided again: it renews from the store's time, or
//! keeps nothing of a hold that has ended, and is never answered as kept beside it. Two heartbeats
//! at once never move the hold's time back, since one kept over a heartbeat kept since, or found behind the one kept, is decided again
//! from the store's time, which never runs back. A refusal is answered and not counted: the kernel
//! names no author of a signal.

use kernel::saying::turn;
use kernel::shape::ask::{Answers, Decider, Heard, kind};
use kernel::shape::ledger::{Id, Signal, Signalled};
use kernel::shape::parties::Principal;
use kernel::shape::seats::Seat;
use kernel::shape::turn::Head;
use store::{Anchor, Beside, Keep, Ledger};

use crate::admit::step::{not_built, recorded};
use crate::converse::{AGAIN, Asking, Conversed, Halt};
use crate::machine::{Failed, Machine};
use crate::spell;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Hears the signal `happened`, made by `acting`, through the kernel's decider `D`: what the
    /// plane keeps of it is kept beside the ledger, and what followed on its way is then committed
    /// as one step; the kernel's `Heard` is answered, kept or refused.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, where the kernel stops at a check it has not built, asks only what
    /// the machine has not built, or keeps what the machine does not keep yet, a cursor behind the
    /// one kept; a fault, where its answers do not fit together, or what it rests on moves under 16
    /// decisions in a row; the store's error, where a call fails; and unsure, where a keep or a
    /// commit was made and not answered.
    pub async fn signal<D: Decider<Output = Heard>>(
        &self,
        acting: &Principal,
        happened: &D::Happened,
    ) -> Result<Heard, Failed> {
        let (heard, _) = self
            .signal_checked::<D>(acting, happened, &|_, _| Ok(()))
            .await?;
        Ok(heard)
    }

    /// Hears the signal `happened` as [`Machine::signal`] does, once `check` has passed what the
    /// kernel decided and the answers it rested on, before anything is kept; and gives those
    /// answers beside what it heard. A check that fails writes nothing, so that what a caller's
    /// translation cannot answer stops before the plane keeps it.
    ///
    /// # Errors
    ///
    /// As [`Machine::signal`]; and whatever `check` fails with.
    pub(crate) async fn signal_checked<D: Decider<Output = Heard>>(
        &self,
        acting: &Principal,
        happened: &D::Happened,
        check: &Check<'_>,
    ) -> Result<(Heard, Answers), Failed> {
        for _ in 0..AGAIN {
            match self.hear::<D>(acting, happened, check).await {
                Ok(heard) => return Ok(heard),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(Failed::Fault(format!(
            "what the signal rests on moved under {AGAIN} decisions in a row"
        )))
    }

    /// Hears the signal once, from the store's time: a conversation, then the check, then what it
    /// heard kept, then what followed committed.
    async fn hear<D: Decider<Output = Heard>>(
        &self,
        acting: &Principal,
        happened: &D::Happened,
        check: &Check<'_>,
    ) -> Result<(Heard, Answers), Halt> {
        let now = self.store.time().await?;
        match self.converse::<D>(happened, acting, now).await? {
            Conversed::Gave {
                output,
                mut asking,
                known,
            } => {
                check(&output, &known).map_err(Halt::Failed)?;
                self.keep(&output, &mut asking, &known).await?;
                self.follow(&output, &mut asking, &known).await?;
                Ok((output, *known))
            }
            Conversed::Stopped(what) => Err(Halt::Failed(Failed::NotBuilt(what))),
        }
    }

    /// Keeps what the plane kept of the signal, where it kept anything: a pull's turn, over the
    /// turn its decider was answered under that key, a heartbeat's time, or a cursor's position.
    async fn keep(
        &self,
        heard: &Heard,
        asking: &mut Asking<'_>,
        known: &Answers,
    ) -> Result<(), Halt> {
        let Ok(Some(signalled)) = &heard.kept else {
            return Ok(());
        };
        let pulled = match signalled {
            Signalled::Pull {
                registration: _,
                turn: pulled,
                kept: _,
            } => pulled,
            Signalled::Heartbeat { hold, kept } => {
                return self.keep_beat(asking, hold, *kept).await;
            }
            Signalled::Cursor {
                registration,
                seat,
                position,
                kept,
            } => {
                return self
                    .keep_cursor(asking, (registration, seat), *position, *kept)
                    .await;
            }
        };
        let read = known
            .get::<kind::Turn>(&turn::key(pulled))
            .and_then(Option::as_ref)
            .map(|read| spell::turn(read).written);
        let kept = self
            .store
            .pull(&self.setting.space, spell::turn(pulled), read.as_deref())
            .await;
        moved(kept)
    }

    /// Keeps a heartbeat about the hold `hold`: when it came, and when the hold next falls due with
    /// it, at the place in the order the conversation read the hold at, over the heartbeat it found
    /// kept (§1.3, §3.2). One behind the heartbeat kept, kept over one another heartbeat moved, or
    /// kept over a hold a step moved since, is decided again.
    async fn keep_beat(
        &self,
        asking: &mut Asking<'_>,
        hold: &Id,
        kept: kernel::shape::ledger::Kept,
    ) -> Result<(), Halt> {
        let space = &self.setting.space;
        let standing = self.store.signal(space, Signal::Heartbeat, hold).await?;
        if standing
            .as_ref()
            .is_some_and(|standing| standing.at > kept.at)
        {
            return Err(Halt::Moved);
        }
        let value = spell::beat(kept.at);
        self.keep_over(
            asking,
            (Signal::Heartbeat, hold),
            (kept, value),
            standing.as_ref(),
        )
        .await
    }

    /// Keeps a cursor shown through, the registration's at the seat, at the place in the order the
    /// conversation read at, over the position it found kept; one behind the position kept stops
    /// as not built, and one kept over a position another cursor moved is decided again.
    async fn keep_cursor(
        &self,
        asking: &mut Asking<'_>,
        (registration, seat): (&Id, &Seat),
        position: Head,
        kept: kernel::shape::ledger::Kept,
    ) -> Result<(), Halt> {
        let about = spell::cursor(registration, seat);
        let space = &self.setting.space;
        let standing = self.store.signal(space, Signal::Cursor, &about).await?;
        if let Some(standing) = &standing {
            let furthest =
                spell::read_position(&standing.value).map_err(|spell::Unread(what)| {
                    Halt::fault(format!(
                        "a value the store holds does not read back: {what}"
                    ))
                })?;
            if position < furthest {
                return Err(not_built(
                    "the machine keeps no cursor behind the one kept: the furthest is the kernel's \
                     fold's to compute",
                ));
            }
        }
        let value = spell::position(position);
        self.keep_over(
            asking,
            (Signal::Cursor, &about),
            (kept, value),
            standing.as_ref(),
        )
        .await
    }

    /// Keeps what the plane kept of a signal about `about`, its bytes `value`, at the place in the
    /// order the conversation read at, over the value `standing` it found kept; one kept over a
    /// value another moved since is decided again.
    async fn keep_over(
        &self,
        asking: &mut Asking<'_>,
        (signal, about): (Signal, &Id),
        (kept, value): (kernel::shape::ledger::Kept, Vec<u8>),
        standing: Option<&store::Kept>,
    ) -> Result<(), Halt> {
        let (_, decided) = self.pinned(asking).await?;
        let value = store::Kept {
            at: kept.at,
            value,
            due: kept.due,
        };
        let read = standing.map(|standing| standing.value.as_slice());
        let kept = (self.store)
            .keep_over(&self.setting.space, (signal, about), value, decided, read)
            .await;
        moved(kept)
    }

    /// Commits what followed on the signal's way, where anything did, as one step at the head the
    /// conversation pinned, after what the plane kept of the signal.
    async fn follow(
        &self,
        heard: &Heard,
        asking: &mut Asking<'_>,
        known: &Answers,
    ) -> Result<(), Halt> {
        if heard.due.is_empty() {
            return Ok(());
        }
        let mut step = self.framed(&heard.facts, asking, known).await?;
        step.entries = (heard.due.iter())
            .map(|entry| recorded(entry, &[]))
            .collect();
        step.heads.clone_from(&heard.heads);
        self.landing(asking, step).await?;
        Ok(())
    }
}

/// What passes a signal's decision, with the answers it rested on, before anything of it is kept.
pub(crate) type Check<'a> = dyn Fn(&Heard, &Answers) -> Result<(), Failed> + Sync + 'a;

/// The halt of a keep over what was read: none where it was kept, decided again where what stood
/// moved, and unsure or the store's error where the call failed.
fn moved(kept: Result<Keep, store::Error>) -> Result<(), Halt> {
    match kept {
        Ok(Keep::Kept) => Ok(()),
        Ok(Keep::Moved) => Err(Halt::Moved),
        Err(error) => Err(Halt::unwritten(error)),
    }
}
