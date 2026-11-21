// SPDX-License-Identifier: Apache-2.0
//! What the courier asks of the embedded store: what is due by a time. Not built: the call
//! answers [`Error::NotBuilt`].

use std::future::ready;

use kernel::shape::ledger::Time;
use store::{Courier, Due, Error};

use crate::{Clock, Embedded};

impl<C: Clock> Courier for Embedded<C> {
    fn due(&self, _: Time, _: usize) -> impl Future<Output = Result<Vec<Due>, Error>> + Send {
        ready(Err(Error::NotBuilt))
    }
}
