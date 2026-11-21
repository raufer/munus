// SPDX-License-Identifier: Apache-2.0
//! The words of every judgment: a step with its entries' authors, a bookmark, bytes, and a list
//! cut to its first few items, so that what a judgment says stays short whatever a store
//! answered.

use kernel::shape::ledger::Bookmark;
use kernel::shape::parties::{Author, Capacity};
use kernel::shape::seats::Seat;
use store::Step;

/// How many bytes of what was written a message shows.
const SHOWN: usize = 24;

/// How many items of a list a message shows.
const LISTED: usize = 8;

/// Returns a step in words: its space, its era, the head it expected, and its entries' ids, each
/// with its author.
pub(crate) fn about(step: &Step) -> String {
    let entries: Vec<String> = step
        .entries
        .iter()
        .map(|entry| format!("`{}` by {}", entry.id.0, who(&entry.author)))
        .collect();
    format!(
        "the step in `{}` of era {} on the head at {}, with the entries [{}]",
        step.space.0.0,
        step.era.0,
        shown(step.expected),
        few(&entries)
    )
}

/// Returns an author in words: the principal, the seat it acted as, and the capacity and the
/// chain of holds it named where it named them; or the scope's owner; or the plane.
pub(crate) fn who(author: &Author) -> String {
    match author {
        Author::Principal {
            principal,
            seat,
            capacity,
            chain,
        } => {
            let named = match capacity {
                Some(Capacity::Seat(held)) => format!(" in the capacity of {}", seat_of(held)),
                Some(Capacity::Hold(hold)) => format!(" in the capacity of the hold `{}`", hold.0),
                Some(Capacity::Grant(grant)) => format!(" under the grant `{}`", grant.0),
                None => String::new(),
            };
            let generations: Vec<String> = chain.iter().map(|g| g.0.to_string()).collect();
            let under = if generations.is_empty() {
                String::new()
            } else {
                format!(
                    " under holds of the generations [{}]",
                    generations.join(", ")
                )
            };
            format!("`{}` at {}{named}{under}", principal.0.0, seat_of(seat))
        }
        Author::Owner(principal) => format!("`{}` as the scope's owner", principal.0.0),
        Author::Plane(_) => "the plane".to_owned(),
    }
}

/// Returns a seat as its space, its role and its point.
fn seat_of(seat: &Seat) -> String {
    format!("`{}/{}/{}`", seat.space.0.0, seat.role.0, seat.point.0)
}

/// Returns items in words, the first few of them and how many more, so that a message stays
/// short however many a store answered.
pub(crate) fn few(items: &[String]) -> String {
    let shown: Vec<&str> = items.iter().take(LISTED).map(String::as_str).collect();
    match items.len().checked_sub(LISTED) {
        Some(more) if more > 0 => format!("{}, and {more} more", shown.join(", ")),
        Some(_) | None => shown.join(", "),
    }
}

/// Returns a bookmark as its generation and revision.
pub(crate) fn shown(at: Bookmark) -> String {
    format!("({}, {})", at.generation.0, at.revision.0)
}

/// Returns bytes in words: how many, and the start of them, escaped.
pub(crate) fn bytes(written: &[u8]) -> String {
    let start: String = written
        .iter()
        .take(SHOWN)
        .map(|b| b.escape_ascii().to_string())
        .collect();
    let more = if written.len() > SHOWN { "…" } else { "" };
    format!("{} bytes `{start}{more}`", written.len())
}

/// Returns the place of the first byte at which two runs of bytes differ, where they do.
pub(crate) fn first_difference(found: &[u8], due: &[u8]) -> Option<usize> {
    found
        .iter()
        .zip(due)
        .position(|(one, other)| one != other)
        .or_else(|| (found.len() != due.len()).then(|| found.len().min(due.len())))
}

#[cfg(test)]
mod tests;
