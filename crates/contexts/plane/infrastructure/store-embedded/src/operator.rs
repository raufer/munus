// SPDX-License-Identifier: Apache-2.0
//! What the operator asks of the embedded store: a backup, a restore, an export and an import.
//! Not built: every call answers [`Error::NotBuilt`].

use std::future::ready;

use kernel::shape::ledger::{Bookmark, Space};
use store::{Era, Error, Operator, Sink, Supply};

use crate::{Clock, Embedded};

// jscpd:ignore-start: the operator's four calls are not built alike, as the port states them alike
impl<C: Clock> Operator for Embedded<C> {
    fn backup<S: Sink + Send>(
        &self,
        _: &mut S,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        ready(Err(Error::NotBuilt))
    }

    fn restore<S: Supply + Send>(
        &self,
        _: &mut S,
        _: Era,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        ready(Err(Error::NotBuilt))
    }

    fn export<S: Sink + Send>(
        &self,
        _: &mut S,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        ready(Err(Error::NotBuilt))
    }

    fn import<S: Supply + Send>(
        &self,
        _: &mut S,
        _: Era,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        ready(Err(Error::NotBuilt))
    }
}
// jscpd:ignore-end
