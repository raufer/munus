// SPDX-License-Identifier: Apache-2.0
//! A read made through the store (§8.3): a conversation with the kernel's `Project`, at one head,
//! as `acting`, which commits nothing.

use kernel::project::{Project, Read, Seen};
use kernel::shape::parties::Principal;
use store::{Anchor, Beside, Ledger};

use crate::converse::Conversed;
use crate::machine::{Failed, Machine};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Reads `read` as `acting`, at the space's head when it is read, and commits nothing.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, where the kernel stops at a check it has not built or asks only
    /// what the machine has not built; a fault, where its answers do not fit together or the
    /// head moves under each conversation; and the store's error, where a call fails.
    pub async fn read(&self, acting: &Principal, read: &Read) -> Result<Seen, Failed> {
        let now = self.store.time().await.map_err(Failed::Store)?;
        match self.converse::<Project>(read, acting, now).await? {
            Conversed::Gave { output, .. } => Ok(output),
            Conversed::Stopped(what) => Err(Failed::NotBuilt(what)),
        }
    }
}
