// SPDX-License-Identifier: Apache-2.0
//! The index by overlap of regions (§3.1; §3.3, rule 2), as every store keeps it: the row each
//! region of a fact writes, and the searches by which a read finds, for any region asked, each
//! fact one of whose regions overlaps it, as the kernel's `seats::region::overlaps` says.
//!
//! A region writes one row, in the table of its kind, under the step's space, its fact, and its
//! own space and role: a seat at its point and a prefix at its text, each with the type and the
//! number its text names where the kernel's `seats::region::numbered` reads it as a numbered
//! point below 2^63; an interval at its type, its first and last numbers, and its fork; every
//! seat of a role by the role alone. An interval that holds no seat writes none, and one whose
//! first or last point is not below 2^63 is too large. The store reads no digit: it takes as a
//! text's type what comes before its last `/`, and asks the kernel what number the text names
//! within it.
//!
//! An interval is kept as a node of a relational interval tree, over an implicit binary tree of
//! the numbers below 2^63 whose root is 2^62, with 0 above it: its fork is the number within it
//! with the most trailing zero bits, the first node of the tree that it holds. An interval that
//! meets the numbers from `low` to `high` forks at a node between them, or at a node above `low`
//! and left of it while reaching `low`, or at a node above `high` and right of it while starting
//! by `high`; so a read seeks at most one node a level of each of two paths and finds what it
//! answers, and never reads every interval of a type.
//!
//! What a read seeks, by the kind asked, each a [`Seek`]:
//!
//! | Asked | Seats | Prefixes | Intervals | Every seat |
//! |---|---|---|---|---|
//! | a seat | at its point | at each prefix it lies under | the tree at its number | the role's |
//! | a prefix | at it, and under it | at each prefix it lies under, and under it | of its type, of a type under it, and the tree at its number | the role's |
//! | an interval | numbered in it | at each prefix its type lies under, and numbered in it | the tree over it | the role's |
//! | every seat | the role's | the role's | the role's | the role's |

use kernel::seats::region::{numbered, of};
use kernel::shape::ledger::Name;
use kernel::shape::seats::Region;

use crate::Error;
use crate::kept::keys::{self, number};

/// Holds the row one region of a fact writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cover {
    /// One seat.
    Seat {
        /// Its space and role, in their kept form.
        role: String,
        /// Its point.
        point: String,
        /// The type and number its point names, where it names one below 2^63.
        numbered: Option<(String, i64)>,
    },
    /// The seats under a prefix by whole segments.
    Prefix {
        /// Its space and role, in their kept form.
        role: String,
        /// Its text.
        prefix: String,
        /// The type and number its text names, where it names one below 2^63.
        numbered: Option<(String, i64)>,
    },
    /// The numbered points of a type from the first to the last, both held.
    Interval {
        /// Its space and role, in their kept form.
        role: String,
        /// Its type.
        within: String,
        /// The node of the tree it is kept at.
        fork: i64,
        /// Its first number.
        first: i64,
        /// Its last number.
        last: i64,
    },
    /// Every seat of a role.
    Every {
        /// Its space and role, in their kept form.
        role: String,
    },
}

/// Names one search a read by overlap makes, in the rows of one kind, by its keys; each key of a
/// role is its space and role in their kept form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seek {
    /// The facts that cover every seat of a role.
    Every {
        /// The role.
        role: String,
    },
    /// The facts that cover a seat at a point.
    Seat {
        /// The role.
        role: String,
        /// The point.
        point: String,
    },
    /// The facts that cover a seat whose point is in a range of texts, from `low` and before
    /// `high`.
    SeatsFrom {
        /// The role.
        role: String,
        /// The first text of the range.
        low: String,
        /// The text the range ends before.
        high: String,
    },
    /// The facts that cover a seat whose point is a number of a type from `first` to `last`.
    SeatsNumbered {
        /// The role.
        role: String,
        /// The type.
        within: String,
        /// The first number.
        first: i64,
        /// The last number.
        last: i64,
    },
    /// The facts that cover a prefix.
    Prefix {
        /// The role.
        role: String,
        /// The prefix's text.
        prefix: String,
    },
    /// The facts that cover a prefix in a range of texts, from `low` and before `high`.
    PrefixesFrom {
        /// The role.
        role: String,
        /// The first text of the range.
        low: String,
        /// The text the range ends before.
        high: String,
    },
    /// The facts that cover a prefix that is a number of a type from `first` to `last`.
    PrefixesNumbered {
        /// The role.
        role: String,
        /// The type.
        within: String,
        /// The first number.
        first: i64,
        /// The last number.
        last: i64,
    },
    /// The facts that cover an interval of a type.
    IntervalsOf {
        /// The role.
        role: String,
        /// The type.
        within: String,
    },
    /// The facts that cover an interval of a type in a range of texts, from `low` and before
    /// `high`.
    IntervalsFrom {
        /// The role.
        role: String,
        /// The first text of the range.
        low: String,
        /// The text the range ends before.
        high: String,
    },
    /// The facts that cover an interval of a type kept at a node from `low` to `high`.
    Forked {
        /// The role.
        role: String,
        /// The type.
        within: String,
        /// The first node.
        low: i64,
        /// The last node.
        high: i64,
    },
    /// The facts that cover an interval of a type kept at `node`, left of what is asked, whose
    /// last number reaches `low`.
    Reaching {
        /// The role.
        role: String,
        /// The type.
        within: String,
        /// The node it is kept at.
        node: i64,
        /// The least number asked.
        low: i64,
    },
    /// The facts that cover an interval of a type kept at `node`, right of what is asked, whose
    /// first number is at or before `high`.
    Starting {
        /// The role.
        role: String,
        /// The type.
        within: String,
        /// The node it is kept at.
        node: i64,
        /// The greatest number asked.
        high: i64,
    },
    /// The facts that cover a seat, a prefix or an interval of a role: a search of each kind.
    All {
        /// The role.
        role: String,
    },
}

/// Returns the row a region writes, none for an interval that holds no seat.
///
/// # Errors
///
/// [`Error::TooLarge`] for an interval whose first or last point is not below 2^63.
pub fn cover(region: &Region) -> Result<Option<Cover>, Error> {
    let (space, named) = of(region);
    let role = keys::role(space, named);
    Ok(match region {
        Region::Seat(seat) => Some(Cover::Seat {
            role,
            point: seat.point.0.clone(),
            numbered: number_of(&seat.point),
        }),
        Region::Prefix {
            space: _,
            role: _,
            prefix,
        } => Some(Cover::Prefix {
            role,
            prefix: prefix.0.clone(),
            numbered: number_of(prefix),
        }),
        Region::Interval {
            space: _,
            role: _,
            within,
            from,
            to,
        } => {
            let (first, past) = (number(*from)?, number(*to)?);
            (first < past).then(|| Cover::Interval {
                role,
                within: within.0.clone(),
                fork: fork(first, past - 1),
                first,
                last: past - 1,
            })
        }
        Region::All { space: _, role: _ } => Some(Cover::Every { role }),
    })
}

/// Returns the type a text names a number within, what comes before its last `/`, and the number
/// the kernel reads it as, where it reads one below 2^63; no interval a store keeps holds a
/// greater one.
#[must_use]
pub fn number_of(text: &Name) -> Option<(String, i64)> {
    let (within, _) = text.0.rsplit_once('/')?;
    let named = Name(within.to_owned());
    let at = numbered(text, &named)?;
    Some((named.0, i64::try_from(at).ok()?))
}

/// Returns the fork of the numbers from `low` to `high`: the one among them with the most
/// trailing zero bits, 0 where they hold it.
#[must_use]
pub const fn fork(low: i64, high: i64) -> i64 {
    if low == high {
        return low;
    }
    let differs = 63 - (low ^ high).leading_zeros();
    let above = (high >> differs >> 1) << differs << 1;
    if above == low {
        low
    } else {
        (high >> differs) << differs
    }
}

/// Returns the nodes of the tree above `at`, from the top: 0, then each level from the root 2^62
/// down to the parent of `at`; none above 0.
#[must_use]
pub fn path(at: i64) -> Vec<i64> {
    if at == 0 {
        return Vec::new();
    }
    let mut nodes = vec![0];
    for level in (at.trailing_zeros() + 1..63).rev() {
        nodes.push(((at >> level >> 1) << level << 1) | (1 << level));
    }
    nodes
}

/// Returns the searches a read by `region` makes, in the order a store makes them; none for an
/// interval that holds no seat.
///
/// # Errors
///
/// [`Error::TooLarge`] for an interval whose first or last point is not below 2^63.
pub fn seeks(region: &Region) -> Result<Vec<Seek>, Error> {
    let Some(asked) = cover(region)? else {
        return Ok(Vec::new());
    };
    let mut sought = Vec::new();
    match asked {
        Cover::Seat {
            role,
            point,
            numbered,
        } => {
            sought.push(Seek::Every { role: role.clone() });
            sought.push(Seek::Seat {
                role: role.clone(),
                point: point.clone(),
            });
            prefixes(&mut sought, &role, &point);
            if let Some((within, at)) = numbered {
                intervals(&mut sought, &role, &within, (at, at));
            }
        }
        Cover::Prefix {
            role,
            prefix,
            numbered,
        } => under(&mut sought, &role, prefix, numbered),
        Cover::Interval {
            role,
            within,
            fork: _,
            first,
            last,
        } => {
            sought.push(Seek::Every { role: role.clone() });
            sought.push(Seek::SeatsNumbered {
                role: role.clone(),
                within: within.clone(),
                first,
                last,
            });
            prefixes(&mut sought, &role, &within);
            sought.push(Seek::PrefixesNumbered {
                role: role.clone(),
                within: within.clone(),
                first,
                last,
            });
            intervals(&mut sought, &role, &within, (first, last));
        }
        Cover::Every { role } => {
            sought.push(Seek::Every { role: role.clone() });
            sought.push(Seek::All { role });
        }
    }
    Ok(sought)
}

/// Adds the searches a read by a prefix makes: every seat of its role, a seat at it and under it,
/// the prefixes it lies under and those under it, the intervals of its type and of a type under
/// it, and the tree at its number.
fn under(sought: &mut Vec<Seek>, role: &str, prefix: String, numbered: Option<(String, i64)>) {
    let (low, high) = below(&prefix);
    sought.push(Seek::Every {
        role: role.to_owned(),
    });
    sought.push(Seek::Seat {
        role: role.to_owned(),
        point: prefix.clone(),
    });
    sought.push(Seek::SeatsFrom {
        role: role.to_owned(),
        low: low.clone(),
        high: high.clone(),
    });
    prefixes(sought, role, &prefix);
    sought.push(Seek::PrefixesFrom {
        role: role.to_owned(),
        low: low.clone(),
        high: high.clone(),
    });
    sought.push(Seek::IntervalsOf {
        role: role.to_owned(),
        within: prefix,
    });
    sought.push(Seek::IntervalsFrom {
        role: role.to_owned(),
        low,
        high,
    });
    if let Some((within, at)) = numbered {
        intervals(sought, role, &within, (at, at));
    }
}

/// Adds the searches of the prefixes a text lies under by whole segments: itself, and what comes
/// before each of its `/`.
fn prefixes(sought: &mut Vec<Seek>, role: &str, text: &str) {
    let mut under: Vec<&str> = text
        .match_indices('/')
        .filter_map(|(end, _)| text.get(..end))
        .collect();
    under.push(text);
    sought.extend(under.into_iter().map(|prefix| Seek::Prefix {
        role: role.to_owned(),
        prefix: prefix.to_owned(),
    }));
}

/// Returns the bounds of the texts under `prefix` by whole segments, past itself: from it and a
/// `/` up to, and not including, it and a `0`, the character after `/`.
fn below(prefix: &str) -> (String, String) {
    (format!("{prefix}/"), format!("{prefix}0"))
}

/// Adds the searches of the intervals of the type `within` meeting the numbers from `low` to
/// `high`: those kept at a node between them, at a node above `low` and left of it that reach it,
/// and at a node above `high` and right of it that start by it.
fn intervals(sought: &mut Vec<Seek>, role: &str, within: &str, (low, high): (i64, i64)) {
    sought.push(Seek::Forked {
        role: role.to_owned(),
        within: within.to_owned(),
        low,
        high,
    });
    let left = path(low).into_iter().filter(|node| *node < low);
    sought.extend(left.map(|node| Seek::Reaching {
        role: role.to_owned(),
        within: within.to_owned(),
        node,
        low,
    }));
    let right = path(high).into_iter().filter(|node| *node > high);
    sought.extend(right.map(|node| Seek::Starting {
        role: role.to_owned(),
        within: within.to_owned(),
        node,
        high,
    }));
}

#[cfg(test)]
mod tests;
