// SPDX-License-Identifier: Apache-2.0
//! What the followers' clauses judge: a page of the feed after a cursor, a whole feed against
//! what was committed, entry by entry and byte for byte, and the answer that a cursor is too old.

use kernel::shape::ledger::Bookmark;
use store::{Fed, Feed};

use super::{bytes, shown};

/// Returns an entry of the feed in words: its bookmark, and the start of what was written of it
/// and of its content.
fn entry(fed: &Fed) -> String {
    format!(
        "the entry at {}, written {} with content {}",
        shown(fed.at),
        bytes(&fed.written),
        bytes(&fed.content)
    )
}

/// Holds that a page of the feed after `after` gave entries, at most `limit` of them, each after
/// the one before and the first after the cursor; returns them. `what` says which feed it was.
pub(crate) fn page(
    what: &str,
    feed: Feed,
    after: Bookmark,
    limit: usize,
) -> Result<Vec<Fed>, String> {
    let entries = match feed {
        Feed::Entries(entries) => entries,
        Feed::TooOld => {
            return Err(format!(
                "{what} after {} said the cursor is too old, where entries were due",
                shown(after)
            ));
        }
    };
    if entries.len() > limit {
        return Err(format!(
            "{what} after {} gave {} entries, where at most {limit} were asked",
            shown(after),
            entries.len()
        ));
    }
    let mut before = after;
    for fed in &entries {
        if fed.at <= before {
            return Err(format!(
                "{what} after {} gave {} after the entry at {}, which is not in revision order \
                 after the cursor",
                shown(after),
                entry(fed),
                shown(before)
            ));
        }
        before = fed.at;
    }
    Ok(entries)
}

/// Holds that a feed gave exactly the entries committed, in their order, each byte for byte;
/// `what` says which feed it was.
pub(crate) fn fed(what: &str, found: &[Fed], due: &[Fed]) -> Result<(), String> {
    let place = found
        .iter()
        .zip(due)
        .position(|(one, other)| one != other)
        .or_else(|| (found.len() != due.len()).then(|| found.len().min(due.len())));
    let Some(place) = place else {
        return Ok(());
    };
    let said = |fed: Option<&Fed>| fed.map_or_else(|| "nothing".to_owned(), entry);
    Err(format!(
        "{what} gave {} entries, where {} were due; entry {place} is {}, where {} was due",
        found.len(),
        due.len(),
        said(found.get(place)),
        said(due.get(place))
    ))
}

/// Holds that a feed gave no entry only where its cursor is at the head; `what` says which feed.
pub(crate) fn ended(what: &str, after: Bookmark, head: Bookmark) -> Result<(), String> {
    if after == head {
        Ok(())
    } else {
        Err(format!(
            "{what} gave no entry after {}, where the head is at {} and at least one was due",
            shown(after),
            shown(head)
        ))
    }
}

/// Holds that a feed said the cursor is too old; `what` says which feed it was.
pub(crate) fn too_old(what: &str, feed: &Feed, after: Bookmark) -> Result<(), String> {
    match feed {
        Feed::TooOld => Ok(()),
        Feed::Entries(entries) => Err(format!(
            "{what} after {} gave {} entries, where the cursor names no entry and is too old",
            shown(after),
            entries.len()
        )),
    }
}

#[cfg(test)]
mod tests;
