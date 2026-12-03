// SPDX-License-Identifier: Apache-2.0
//! A read made through the store (§8.3): a conversation with the kernel's `Project`, at one head,
//! as `acting`, which commits nothing.

use kernel::project::{Project, Read, Seen};
use kernel::shape::parties::Principal;
use store::{Anchor, Beside, Ledger};

use crate::converse::{AGAIN, Conversed, Halt};
use crate::machine::{Failed, Machine};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Reads `read` as `acting`, at the space's head when it is read, and commits nothing.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, where the kernel stops at a check it has not built, asks only
    /// what the machine has not built, or the store reads at another era than the anchor's; a
    /// fault, where its answers do not fit together or the head moves under 16 reads in a row;
    /// and the store's error, where a call fails. A read the head moved under is made again from
    /// the time.
    pub async fn read(&self, acting: &Principal, read: &Read) -> Result<Seen, Failed> {
        for _ in 0..AGAIN {
            let now = self.store.time().await.map_err(Failed::Store)?;
            match self.converse::<Project>(read, acting, now).await {
                Ok(Conversed::Gave { output, .. }) => return Ok(output),
                Ok(Conversed::Stopped(what)) => return Err(Failed::NotBuilt(what)),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(Failed::Fault(format!(
            "the space's head moved under {AGAIN} reads in a row"
        )))
    }
}
