// SPDX-License-Identifier: Apache-2.0
//! What the embedded store keeps beside the ledger, which takes no revision: a signal's last
//! value, a refusal's count and the last time the plane could admit anything. Not built: every
//! call answers [`Error::NotBuilt`].

use std::future::ready;

use kernel::shape::ledger::{Id, Signal, Space, Time};
use kernel::shape::machine::Refusal;
use kernel::shape::parties::Author;
use store::{Beside, Error, Kept};

use crate::{Clock, Embedded};

impl<C: Clock> Beside for Embedded<C> {
    fn keep(
        &self,
        _: &Space,
        _: Signal,
        _: &Id,
        _: Kept,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        ready(Err(Error::NotBuilt))
    }

    fn signal(
        &self,
        _: &Space,
        _: Signal,
        _: &Id,
    ) -> impl Future<Output = Result<Option<Kept>, Error>> + Send {
        ready(Err(Error::NotBuilt))
    }

    fn count(
        &self,
        _: &Space,
        _: &Refusal,
        _: &Author,
    ) -> impl Future<Output = Result<u64, Error>> + Send {
        ready(Err(Error::NotBuilt))
    }

    fn keep_last_able(&self, _: &Space, _: Time) -> impl Future<Output = Result<(), Error>> + Send {
        ready(Err(Error::NotBuilt))
    }

    fn last_able(&self, _: &Space) -> impl Future<Output = Result<Option<Time>, Error>> + Send {
        ready(Err(Error::NotBuilt))
    }
}
