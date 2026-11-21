// SPDX-License-Identifier: Apache-2.0
//! The verdict an act's checks end in (§1.1, §8.1, step 6): its entry, stamped with the
//! revision after the one its answers were read at, or its refusal, which makes none.

use alloc::vec::Vec;

use crate::acts::Made;
use crate::shape::ask::Verdict;
use crate::shape::ledger::{Bookmark, Effect, Entry, Fact, Id, Name, Outcome, Revision, Time};
use crate::shape::machine::{Receipt, Refusal};
use crate::shape::parties::Author;
use crate::shape::turn::Served;

/// The entry an admitted act records (§1.1): it takes the revision after `at`, the one its
/// answers were read at, and states what its act stated.
#[must_use]
pub fn entry(made: &Made, author: Author, at: Bookmark, now: Time, effects: &[&Id]) -> Entry {
    Entry {
        generation: at.generation,
        revision: next(at).revision,
        time: now,
        author,
        act: made.stated.act(),
        declared: made.stated.declared(),
        id: made.id.clone(),
        digest: made.digest.clone(),
        outcome: Outcome::Admitted,
        effects: effects
            .iter()
            .map(|fact| Effect::from((*fact).clone()))
            .collect(),
    }
}

/// Returns the place in the order after `at`: the one an act's entry takes when its answers
/// were read at `at`, and its commit lands while `at` is the head.
#[must_use]
pub const fn next(at: Bookmark) -> Bookmark {
    Bookmark {
        generation: at.generation,
        revision: Revision(at.revision.0.saturating_add(1)),
    }
}

/// The verdict of an act admitted with `entry`, the facts it makes, what it serves and what it
/// answers its author; nothing fell due on its way.
#[must_use]
pub fn admitted(
    entry: Entry,
    facts: Vec<Fact>,
    heads: Vec<Served>,
    receipt: Option<Receipt>,
) -> Verdict {
    Verdict {
        due: Vec::new(),
        act: Ok(entry),
        facts,
        heads,
        receipt,
        signals: Vec::new(),
    }
}

/// The verdict of an act refused with `code`, under the guard `rule` where one refused it
/// (§8.1): it makes no entry, and nothing fell due on its way.
#[must_use]
pub fn refused(code: &str, rule: Option<&str>) -> Verdict {
    refusal(code, rule, Vec::new())
}

/// The verdict of an act refused with `code` where a lookup missed, with the nearest valid values
/// (§8.1): it makes no entry, and nothing fell due on its way.
#[must_use]
pub fn missed(code: &str, nearest: Vec<Name>) -> Verdict {
    refusal(code, None, nearest)
}

/// The verdict of a refusal with its code, its rule and its nearest valid values.
fn refusal(code: &str, rule: Option<&str>, nearest: Vec<Name>) -> Verdict {
    Verdict {
        due: Vec::new(),
        act: Err(Refusal {
            code: Name(code.into()),
            rule: rule.map(|rule| Name(rule.into())),
            nearest,
        }),
        facts: Vec::new(),
        heads: Vec::new(),
        receipt: None,
        signals: Vec::new(),
    }
}
