// SPDX-License-Identifier: Apache-2.0
//! What the operator's clauses judge: the heads a backup, a restore, an export or an import
//! gives, and what a store holds, read back whole, against what was due.

use kernel::shape::ledger::{Bookmark, Space};
use store::{Era, Error, Fed, Row};

use super::{bytes, fed, few, shown};

/// Holds what a store holds as its reads give it: its era, and for each space its head, its
/// whole feed, the facts a read by a party finds and the sum of one group of a measure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Held {
    /// The store's era.
    pub(crate) era: Era,
    /// Each space as the store holds it.
    pub(crate) spaces: Vec<Holding>,
}

/// One space as a store holds it: the space, its head, its feed, its facts and its sum.
pub(crate) type Holding = (Space, Bookmark, Vec<Fed>, Vec<Row>, i64);

/// Returns heads in words, each space with its bookmark.
fn listed(heads: &[(Space, Bookmark)]) -> String {
    let each: Vec<String> = heads
        .iter()
        .map(|(space, at)| format!("`{}` at {}", space.0.0, shown(*at)))
        .collect();
    format!("[{}]", few(&each))
}

/// Holds that a call gave each space's head as due, in any order of the spaces; `what` says which
/// call.
pub(crate) fn heads(
    what: &str,
    found: &[(Space, Bookmark)],
    due: &[(Space, Bookmark)],
) -> Result<(), String> {
    let (mut one, mut other) = (found.to_vec(), due.to_vec());
    one.sort();
    other.sort();
    if one == other {
        Ok(())
    } else {
        Err(format!(
            "{what} gave the heads {}, where {} were due",
            listed(found),
            listed(due)
        ))
    }
}

/// Holds that an operator's call was refused with the error given; `what` says which call.
pub(crate) fn refused(
    what: &str,
    found: &Result<Vec<(Space, Bookmark)>, Error>,
    due: Error,
) -> Result<(), String> {
    match found {
        Err(error) if *error == due => Ok(()),
        Err(error) => Err(format!(
            "{what} answered `{}`, where `{}` was due",
            error.code(),
            due.code()
        )),
        Ok(heads) => Err(format!(
            "{what} gave the heads {}, where `{}` was due",
            listed(heads),
            due.code()
        )),
    }
}

/// Holds that a store holds what was due: its era, and each space's head, feed, facts and sum;
/// `what` says when it was read.
pub(crate) fn held(what: &str, found: &Held, due: &Held) -> Result<(), String> {
    if found.era != due.era {
        return Err(format!(
            "{what}, the store's era is {}, where {} was due",
            found.era.0, due.era.0
        ));
    }
    for (place, wanted) in due.spaces.iter().enumerate() {
        let Some(got) = found.spaces.get(place) else {
            return Err(format!(
                "{what}, the store holds no space `{}`",
                wanted.0.0.0
            ));
        };
        let (space, head, feed, facts, sum) = got;
        let name = &space.0.0;
        if *head != wanted.1 {
            return Err(format!(
                "{what}, the head of `{name}` is at {}, where {} was due",
                shown(*head),
                shown(wanted.1)
            ));
        }
        fed(&format!("{what}, the feed of `{name}`"), feed, &wanted.2)?;
        if *facts != wanted.3 {
            let said = |rows: &[Row]| -> String {
                let each: Vec<String> = rows
                    .iter()
                    .map(|row| format!("`{}` ({})", row.id.0, bytes(&row.written)))
                    .collect();
                format!("{} facts [{}]", rows.len(), few(&each))
            };
            return Err(format!(
                "{what}, the facts of `{name}` are {}, where {} were due",
                said(facts),
                said(&wanted.3)
            ));
        }
        if *sum != wanted.4 {
            return Err(format!(
                "{what}, the sum of the workload's measure in `{name}` is {sum}, where {} was due",
                wanted.4
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
