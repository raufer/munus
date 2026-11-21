// SPDX-License-Identifier: Apache-2.0
//! What followers ask of the embedded store: the feed from a cursor, and a follower's cursor
//! saved and read. Not built: every call answers [`Error::NotBuilt`].

use std::future::ready;

use kernel::shape::ledger::{Bookmark, Name, Space};
use store::{Error, Feed, Followers};

use crate::{Clock, Embedded};

impl<C: Clock> Followers for Embedded<C> {
    fn feed(
        &self,
        _: &Space,
        _: Bookmark,
        _: usize,
    ) -> impl Future<Output = Result<Feed, Error>> + Send {
        ready(Err(Error::NotBuilt))
    }

    fn save(
        &self,
        _: &Name,
        _: &Space,
        _: Bookmark,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        ready(Err(Error::NotBuilt))
    }

    fn cursor(
        &self,
        _: &Name,
        _: &Space,
    ) -> impl Future<Output = Result<Option<Bookmark>, Error>> + Send {
        ready(Err(Error::NotBuilt))
    }
}
