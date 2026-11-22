// SPDX-License-Identifier: Apache-2.0
//! The anchor's one write, its making and its opening, and the probe that every opening makes
//! first, over the requests of [`Bucket`].
//!
//! A change of what the anchor holds reads the object as it stands, its bytes and its `ETag` in one
//! request, a value read before never standing in for it; applies the port's rule; and writes the
//! whole object anew by an update that the server refuses unless the object still has that `ETag`.
//! A refused update is a race lost to another writer: the change reads again and applies the rule
//! again to what that writer left, so that a value another moved past is refused by the rule and
//! one it did not touch lands. After [`ROUNDS`] lost races the change answers unavailable. Every
//! other failure is unavailable at once, and nothing is written after a read that gave no `ETag`.
//!
//! Before an opening reads or makes the anchor it asks the server to show that it honours its
//! conditions, on a probe object beside the anchor, `<prefix>/anchor.probe`: a create of it, a
//! second create, which must be refused, and an update on an `ETag` no server gives, which must be
//! refused too. The probe comes first because a server that ignored a create's condition would
//! let `new` overwrite an anchor that is there. The probe is never deleted, so no delete right is
//! asked and two openings at once cannot fool each other: what each needs refused is refused
//! whichever made the probe.

use object_store::path::Path;
use store::kept::anchor as format;
use store::{Anchored, Error};

use crate::bucket::{Bucket, Got, Put};
use crate::settings::key;
use crate::unopened::Unopened;

/// How many times one change reads, applies the rule and writes before it answers unavailable:
/// races lost to other writers, each of whom has landed a write meanwhile.
pub(crate) const ROUNDS: u32 = 64;

/// The bytes of the probe object, which nothing reads.
const PROBE: &[u8] = b"munus anchor probe\n";

/// An `ETag` that no server gives, in the quotes every `ETag` has.
const STALE: &str = "\"munus-no-such-etag\"";

/// Holds the keys of an anchor's objects: the anchor and its probe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Objects {
    /// The anchor, `<prefix>/anchor`.
    pub(crate) anchor: Path,
    /// The probe, `<prefix>/anchor.probe`.
    pub(crate) probe: Path,
}

impl Objects {
    /// Returns the keys of the objects of an anchor under a checked prefix.
    pub(crate) fn under(prefix: &str) -> Self {
        Self {
            anchor: key(prefix, "anchor"),
            probe: key(prefix, "anchor.probe"),
        }
    }
}

/// Returns what the anchor's object holds, and its `ETag` where the server gave one.
///
/// # Errors
///
/// [`Error::Unavailable`] when the object is missing or the read fails; [`Error::Unreadable`]
/// when it holds no anchor at this crate's format.
pub(crate) async fn held<B: Bucket>(
    bucket: &B,
    objects: &Objects,
) -> Result<(Anchored, Option<String>), Error> {
    match bucket.get(&objects.anchor).await {
        Got::Held { bytes, tag } => Ok((format::read(&bytes)?, tag)),
        Got::Missing | Got::Failed => Err(Error::Unavailable),
    }
}

/// Changes what the anchor holds as `how` says of what stands, by a write conditional on the `ETag`
/// read, reading again after each race lost, and returns what it holds after; a refusal of `how`
/// writes nothing.
///
/// # Errors
///
/// What `how` answers; [`Error::Unavailable`] when a request fails, when a read gives no `ETag`,
/// or after [`ROUNDS`] races lost; [`Error::Unreadable`] when the object holds no anchor.
pub(crate) async fn changed<B: Bucket>(
    bucket: &B,
    objects: &Objects,
    how: impl Fn(&Anchored) -> Result<Anchored, Error>,
) -> Result<Anchored, Error> {
    for _ in 0..ROUNDS {
        let (stands, tag) = held(bucket, objects).await?;
        let tag = tag.ok_or(Error::Unavailable)?;
        let next = how(&stands)?;
        let bytes = format::written(&next)?;
        match bucket.update(&objects.anchor, bytes, tag).await {
            Put::Landed => return Ok(next),
            Put::Lost => {}
            Put::Failed => return Err(Error::Unavailable),
        }
    }
    Err(Error::Unavailable)
}

/// Holds that the server refuses a second create of the probe and an update of it on an `ETag` it
/// never gave; the probe is made where it is missing, and never deleted.
///
/// # Errors
///
/// [`Unopened::Unconditional`] when either is not refused; [`Unopened::Anchor`] with
/// [`Error::Unavailable`] when a request fails.
pub(crate) async fn probed<B: Bucket>(bucket: &B, objects: &Objects) -> Result<(), Unopened> {
    // Made now or by an opening before: either way it is there for the two that must be refused.
    match bucket.create(&objects.probe, PROBE.to_vec()).await {
        Put::Landed | Put::Lost => {}
        Put::Failed => return Err(Unopened::Anchor(Error::Unavailable)),
    }
    let again = bucket.create(&objects.probe, PROBE.to_vec()).await;
    let stale = match again {
        Put::Lost => {
            bucket
                .update(&objects.probe, PROBE.to_vec(), STALE.to_owned())
                .await
        }
        Put::Landed | Put::Failed => again,
    };
    match stale {
        Put::Lost => Ok(()),
        Put::Landed => Err(Unopened::Unconditional),
        Put::Failed => Err(Unopened::Anchor(Error::Unavailable)),
    }
}

/// Makes a new anchor's object, holding era 0 and nothing else, where nothing is, once the probe
/// has held.
///
/// # Errors
///
/// What [`probed`] answers; [`Unopened::Anchor`] with [`Error::Unavailable`] when an object is
/// at the anchor's key already, which is left as it was, or when the request fails.
pub(crate) async fn made<B: Bucket>(bucket: &B, objects: &Objects) -> Result<(), Unopened> {
    probed(bucket, objects).await?;
    let bytes = format::written(&Anchored::default())?;
    match bucket.create(&objects.anchor, bytes).await {
        Put::Landed => Ok(()),
        Put::Lost | Put::Failed => Err(Unopened::Anchor(Error::Unavailable)),
    }
}

/// Holds, once the probe has held, that the anchor's object was made before and holds an anchor
/// at this crate's format; a missing object is never made.
///
/// # Errors
///
/// What [`probed`] answers; [`Unopened::Version`] when the object holds an anchor at another
/// format; [`Unopened::Anchor`] with [`Error::Unavailable`] when the object is missing or the
/// read fails, and with [`Error::Unreadable`] when it holds no anchor.
pub(crate) async fn opened<B: Bucket>(bucket: &B, objects: &Objects) -> Result<(), Unopened> {
    probed(bucket, objects).await?;
    let bytes = match bucket.get(&objects.anchor).await {
        Got::Held { bytes, .. } => bytes,
        Got::Missing | Got::Failed => return Err(Unopened::Anchor(Error::Unavailable)),
    };
    // jscpd:ignore-start: an opening reads the format's number before the anchor, in the words of each anchor's own `Unopened`, as the file anchor does
    let holds = format::numbered(&bytes)?;
    if holds != format::NUMBER {
        return Err(Unopened::Version {
            holds,
            reads: format::NUMBER,
        });
    }
    format::read(&bytes)?;
    Ok(())
}
// jscpd:ignore-end

#[cfg(test)]
mod tests;
