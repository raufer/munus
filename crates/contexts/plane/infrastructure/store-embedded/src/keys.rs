// SPDX-License-Identifier: Apache-2.0
//! The form each of the kernel's keys is kept in, as text in a column: a space, an author, a
//! party, a seat, a region, a signal, a refusal's rule and a measure's group; and the numbers of
//! the kernel, as SQLite's integer holds them, each below 2^63.
//!
//! Each text is written as its length in bytes, a colon and the text, so that no text can run
//! into the next; a member of a sum is its word with its fields in brackets; a list is its count,
//! a star and its members. So two keys are kept alike only where they are one key. A store on a
//! file keeps these forms, and a change of one is a change of what the file holds, so the tests
//! below hold each to a literal.
//!
//! An author is kept as the principal and the seat it named, the scope's owner as its principal,
//! or the plane: the same principal at the same seat in another capacity, or under another chain
//! of holds, is the same author of an id (§9, clause 3).

use kernel::shape::ledger::{Grouped, Name, Signal, Space};
use kernel::shape::parties::{Author, Party};
use kernel::shape::rules::Scope;
use kernel::shape::seats::{Region, Seat};
use store::Error;

/// Returns the form a space is kept in: its name.
pub(crate) fn space(space: &Space) -> &str {
    &space.0.0
}

/// Returns the form an author is kept in: the principal and the seat it named, the scope's
/// owner as its principal, or the plane.
pub(crate) fn author(author: &Author) -> String {
    match author {
        Author::Principal {
            principal,
            seat: at,
            capacity: _,
            chain: _,
        } => format!("principal({}{})", text(&principal.0.0), seat(at)),
        Author::Owner(principal) => format!("owner({})", text(&principal.0.0)),
        Author::Plane(_) => "plane()".to_owned(),
    }
}

/// Returns the form a party is kept in.
pub(crate) fn party(party: &Party) -> String {
    match party {
        Party::Seat(one) => format!("seat({})", seat(one)),
        Party::Selection(selection) => {
            let mut kept = format!("selection({}*", selection.seats.len());
            for one in &selection.seats {
                kept.push_str(&seat(one));
            }
            kept.push_str(&text(&selection.digest.0));
            kept.push(')');
            kept
        }
        Party::Scope(scope) => format!("scope({})", self::scope(scope)),
        Party::Plane(_) => "plane()".to_owned(),
    }
}

/// Returns the form a seat is kept in: its space, its role and its point.
pub(crate) fn seat(seat: &Seat) -> String {
    format!(
        "{}{}{}",
        text(&seat.space.0.0),
        text(&seat.role.0),
        text(&seat.point.0)
    )
}

/// Returns the form a measure's group is kept in: its values, in their order, each a party, a
/// content's digest, or what a message is about, or none.
pub(crate) fn group(values: &[Grouped]) -> String {
    let mut kept = format!("{}*", values.len());
    for value in values {
        kept.push_str(&grouped(value));
    }
    kept
}

/// Returns the form one value of a measure's group is kept in.
fn grouped(value: &Grouped) -> String {
    match value {
        Grouped::Party(one) => format!("party({})", party(one)),
        Grouped::Digest(digest) => format!("digest({})", text(&digest.0)),
        Grouped::About(Some(about)) => format!("about({})", text(&about.0)),
        Grouped::About(None) => "about()".to_owned(),
    }
}

/// The point that every seat of a role is kept at, in the read by overlap.
pub(crate) const EVERY: &str = "every()";

/// Returns the form a region is kept in, as the two columns of the read by overlap: its space
/// and its role, and its point, `point(…)` for one seat or `every()` for every seat of the role;
/// none for a prefix or an interval, whose overlap waits for the kernel's own function of it.
pub(crate) fn region(region: &Region) -> Option<(String, String)> {
    match region {
        Region::Seat(one) => Some((
            role(&one.space, &one.role),
            format!("point({})", text(&one.point.0)),
        )),
        Region::All { space, role: named } => Some((role(space, named), EVERY.to_owned())),
        Region::Prefix {
            space: _,
            role: _,
            prefix: _,
        }
        | Region::Interval {
            space: _,
            role: _,
            within: _,
            from: _,
            to: _,
        } => None,
    }
}

/// Returns the form a signal is kept in: its word.
pub(crate) const fn signal(signal: Signal) -> &'static str {
    match signal {
        Signal::Heartbeat => "heartbeat",
        Signal::Progress => "progress",
        Signal::Cursor => "cursor",
        Signal::Pull => "pull",
        Signal::Wait => "wait",
    }
}

/// Returns the form a refusal's rule is kept in: `rule(…)`, or `none()` for a refusal under no
/// rule.
pub(crate) fn rule(rule: Option<&Name>) -> String {
    rule.map_or_else(
        || "none()".to_owned(),
        |named| format!("rule({})", text(&named.0)),
    )
}

/// Returns a number of the kernel as SQLite's integer holds it.
///
/// # Errors
///
/// [`Error::TooLarge`] when the number is not below 2^63, past what the integer holds.
pub(crate) fn number(number: u64) -> Result<i64, Error> {
    i64::try_from(number).map_err(|_| Error::TooLarge)
}

/// Returns a number of the kernel from SQLite's integer.
///
/// # Errors
///
/// [`Error::Unreadable`] when the integer is below zero, which no number of the kernel is.
pub(crate) fn natural(kept: i64) -> Result<u64, Error> {
    u64::try_from(kept).map_err(|_| Error::Unreadable)
}

/// Returns the form a scope is kept in.
fn scope(scope: &Scope) -> String {
    match scope {
        Scope::Installation(installation) => format!("installation({})", text(&installation.0.0)),
        Scope::Space(space) => format!("space({})", text(&space.0.0)),
        Scope::Compartment(compartment) => format!(
            "compartment({}{})",
            text(&compartment.space.0.0),
            text(&compartment.name.0)
        ),
        Scope::Enactment(enactment) => format!(
            "enactment({}{}{})",
            text(&enactment.space.0.0),
            text(&enactment.protocol.0),
            text(&enactment.key.0)
        ),
    }
}

/// Returns the form a role is kept in, in the read by overlap: its space and its name.
fn role(space: &Space, role: &Name) -> String {
    format!("{}{}", text(&space.0.0), text(&role.0))
}

/// Returns a text as its length in bytes, a colon and the text.
fn text(text: &str) -> String {
    format!("{}:{text}", text.len())
}

#[cfg(test)]
mod tests;
