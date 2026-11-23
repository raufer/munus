// SPDX-License-Identifier: Apache-2.0
//! The anchor as an object: [`ObjectAnchor::new`] makes it, [`ObjectAnchor::at`] opens one made
//! before, and the anchor's three calls read and write it, as `change` says.

use store::{Advance, Anchor, Anchored, Capability, Checkpoint, Error, Store};

use crate::bucket::S3;
use crate::change::{self, Objects};
use crate::settings::{self, Settings};
use crate::unopened::Unopened;

/// Keeps an anchor in one object of a bucket, `<prefix>/anchor`, beside its probe object,
/// `<prefix>/anchor.probe`.
///
/// Every call reads the object as it stands, so any number of processes, on any hosts, may hold
/// the same anchor: the server orders their writes by its conditions, and a refused one writes
/// nothing. A write is one request that carries the whole object, its length and its signed hash,
/// the signing one setting of the client held by review as its retries are,
/// so a write cut short is refused by the server and the object holds what stood or what was
/// answered; that the server keeps what it acknowledged is the server's own. A write whose answer
/// is lost is answered `Unavailable`, as any failure of a request is, and its caller reads again
/// to see whether it landed: the client never sends a request twice.
///
/// A call runs on the Tokio runtime it is polled on, which must have its input and its time
/// enabled; a host calls it there.
///
/// # Examples
///
/// ```no_run
/// use munus_anchor_object::{Keys, ObjectAnchor, Settings, Style, Unopened};
///
/// # async fn opened(settings: Settings) -> Result<(), Unopened> {
/// let made = ObjectAnchor::new(&settings).await?;
/// let again = ObjectAnchor::at(&settings).await?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
pub struct ObjectAnchor {
    /// The bucket that holds its objects.
    bucket: S3,
    /// The keys of its objects.
    objects: Objects,
}

impl ObjectAnchor {
    /// Returns a new anchor's object under the settings' prefix, holding era 0 and nothing else,
    /// where nothing is, once the server has shown that it honours its conditions.
    ///
    /// # Errors
    ///
    /// The member of [`Unopened`] for a setting the anchor refuses; [`Unopened::Runtime`] outside
    /// a Tokio runtime; [`Unopened::Unconditional`] when the server ignores a condition;
    /// [`Unopened::Anchor`] with [`Error::Unavailable`] when an object is at the anchor's key
    /// already, which is left as it was, or a request fails.
    pub async fn new(settings: &Settings) -> Result<Self, Unopened> {
        let anchor = Self::reached(settings)?;
        change::made(&anchor.bucket, &anchor.objects).await?;
        Ok(anchor)
    }

    /// Returns the anchor's object under the settings' prefix, made before, once the server has
    /// shown that it honours its conditions: a missing object is never made again, since it would
    /// read as a new anchor and hide a restore that brought an old store back.
    ///
    /// # Errors
    ///
    /// The member of [`Unopened`] for a setting the anchor refuses; [`Unopened::Runtime`] outside
    /// a Tokio runtime; [`Unopened::Unconditional`] when the server ignores a condition;
    /// [`Unopened::Version`] when the object holds an anchor at another format;
    /// [`Unopened::Anchor`] with [`Error::Unavailable`] when the object is missing or a request
    /// fails, and with [`Error::Unreadable`] when it holds no anchor.
    pub async fn at(settings: &Settings) -> Result<Self, Unopened> {
        let anchor = Self::reached(settings)?;
        change::opened(&anchor.bucket, &anchor.objects).await?;
        Ok(anchor)
    }

    /// Returns the anchor the settings name, its settings checked and its client built, having
    /// asked the server nothing.
    fn reached(settings: &Settings) -> Result<Self, Unopened> {
        let transport = settings::checked(settings)?;
        if tokio::runtime::Handle::try_current().is_err() {
            return Err(Unopened::Runtime);
        }
        Ok(Self {
            bucket: S3::new(settings, transport)?,
            objects: Objects::under(&settings.prefix),
        })
    }
}

impl Anchor for ObjectAnchor {
    async fn read(&self) -> Result<Anchored, Error> {
        Ok(change::held(&self.bucket, &self.objects).await?.0)
    }

    async fn advance(&self, to: Advance) -> Result<Anchored, Error> {
        change::changed(&self.bucket, &self.objects, |held| held.advanced(&to)).await
    }

    async fn record(&self, checkpoint: Checkpoint) -> Result<Anchored, Error> {
        change::changed(&self.bucket, &self.objects, |held| {
            held.recorded(checkpoint.clone())
        })
        .await
    }
}

impl Store for ObjectAnchor {
    /// Returns what an anchor as an object lacks: failover and a backup. The bucket's replication,
    /// its versions and its lifecycle lie outside what the anchor sees, so it promises neither,
    /// and the host's check that the bucket keeps the object and never brings an older version
    /// back is owed. It outlives its process and a power cut as the server does, and serves
    /// several writers on any number of hosts.
    fn lacks(&self) -> &[Capability] {
        &[Capability::Failover, Capability::Backup]
    }
}
