// SPDX-License-Identifier: Apache-2.0
//! The index by overlap of regions (§3.1; §3.3, rule 2): the row each region of a fact writes,
//! and the statements that find, for any region asked, each fact one of whose regions overlaps
//! it, as the kernel's `seats::region::overlaps` says.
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
//! answers, and never reads every interval of a type. SQLite's own R*Tree is not used: its
//! documentation says it stores coordinates as 32-bit floating point values, or as 32-bit
//! signed integers in `rtree_i32`, rounds a box outward, and does not normally give the exact
//! answer, where these numbers run to 2^63 and the answer must be exact.
//!
//! A commit clears each fact's rows in the four tables before it writes them again, a search by
//! the primary key in each, since no record of where a fact's rows are is kept beside the rows
//! themselves: in memory, measured on a loaded machine, that is about 0.6 µs a fact with no
//! region, about 0.6 ms on a step of a thousand.
//!
//! Each read is a few statements, each a search by an index that `src/cover/tests.rs` holds to
//! its plan, each prepared once for the read. What a read seeks, by the kind asked:
//!
//! | Asked | Seats | Prefixes | Intervals | Every seat |
//! |---|---|---|---|---|
//! | a seat | at its point | at each prefix it lies under | the tree at its number | the role's |
//! | a prefix | at it, and under it | at each prefix it lies under, and under it | of its type, of a type under it, and the tree at its number | the role's |
//! | an interval | numbered in it | at each prefix its type lies under, and numbered in it | the tree over it | the role's |
//! | every seat | the role's | the role's | the role's | the role's |

use std::collections::BTreeSet;

use kernel::seats::region::{numbered, of};
use kernel::shape::ledger::Name;
use kernel::shape::seats::Region;
use rusqlite::{Connection, Params, Statement, params};
use store::Error;

use crate::fault::fault;
use crate::keys::{self, number};

/// Holds the row one region of a fact writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Cover {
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

/// Returns the row a region writes, none for an interval that holds no seat.
///
/// # Errors
///
/// [`Error::TooLarge`] for an interval whose first or last point is not below 2^63.
pub(crate) fn cover(region: &Region) -> Result<Option<Cover>, Error> {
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
/// the kernel reads it as, where it reads one below 2^63; no interval the store keeps holds a
/// greater one.
pub(crate) fn number_of(text: &Name) -> Option<(String, i64)> {
    let (within, _) = text.0.rsplit_once('/')?;
    let named = Name(within.to_owned());
    let at = numbered(text, &named)?;
    Some((named.0, i64::try_from(at).ok()?))
}

/// Returns the fork of the numbers from `low` to `high`: the one among them with the most
/// trailing zero bits, 0 where they hold it.
pub(crate) const fn fork(low: i64, high: i64) -> i64 {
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
pub(crate) fn path(at: i64) -> Vec<i64> {
    if at == 0 {
        return Vec::new();
    }
    let mut nodes = vec![0];
    for level in (at.trailing_zeros() + 1..63).rev() {
        nodes.push(((at >> level >> 1) << level << 1) | (1 << level));
    }
    nodes
}

/// Returns the prefixes a text lies under by whole segments: itself, and what comes before each
/// of its `/`.
fn holding(text: &str) -> Vec<&str> {
    let mut prefixes: Vec<&str> = text
        .match_indices('/')
        .filter_map(|(end, _)| text.get(..end))
        .collect();
    prefixes.push(text);
    prefixes
}

/// Returns the bounds of the texts under `prefix` by whole segments, past itself: from it and a
/// `/` up to, and not including, it and a `0`, the character after `/`.
fn below(prefix: &str) -> (String, String) {
    (format!("{prefix}/"), format!("{prefix}0"))
}

/// A fact found, by its id.
pub(crate) const FACT: &str = "SELECT id, written FROM fact WHERE space = ?1 AND id = ?2";
/// The facts that cover every seat of a role.
pub(crate) const EVERY: &str = "SELECT fact FROM cover_every WHERE space = ?1 AND role = ?2";
/// The facts that cover a seat at a point.
pub(crate) const SEAT: &str =
    "SELECT fact FROM cover_seat WHERE space = ?1 AND role = ?2 AND point = ?3";
/// The facts that cover a seat whose point is in a range of texts.
pub(crate) const SEATS_FROM: &str =
    "SELECT fact FROM cover_seat WHERE space = ?1 AND role = ?2 AND point >= ?3 AND point < ?4";
/// The facts that cover a seat whose point is a number of a type in a range.
pub(crate) const SEATS_NUMBERED: &str = "SELECT fact FROM cover_seat
     WHERE space = ?1 AND role = ?2 AND within = ?3 AND number BETWEEN ?4 AND ?5";
/// The facts that cover a prefix.
pub(crate) const PREFIX: &str =
    "SELECT fact FROM cover_prefix WHERE space = ?1 AND role = ?2 AND prefix = ?3";
/// The facts that cover a prefix in a range of texts.
pub(crate) const PREFIXES_FROM: &str = "SELECT fact FROM cover_prefix
     WHERE space = ?1 AND role = ?2 AND prefix >= ?3 AND prefix < ?4";
/// The facts that cover a prefix that is a number of a type in a range.
pub(crate) const PREFIXES_NUMBERED: &str = "SELECT fact FROM cover_prefix
     WHERE space = ?1 AND role = ?2 AND within = ?3 AND number BETWEEN ?4 AND ?5";
/// The facts that cover an interval of a type.
pub(crate) const INTERVALS_OF: &str =
    "SELECT fact FROM cover_interval WHERE space = ?1 AND role = ?2 AND within = ?3";
/// The facts that cover an interval of a type in a range of texts.
pub(crate) const INTERVALS_FROM: &str = "SELECT fact FROM cover_interval
     WHERE space = ?1 AND role = ?2 AND within >= ?3 AND within < ?4";
/// The facts that cover an interval kept at a node left of what is asked, reaching it.
pub(crate) const REACHING: &str = "SELECT fact FROM cover_interval
     WHERE space = ?1 AND role = ?2 AND within = ?3 AND fork = ?4 AND last >= ?5";
/// The facts that cover an interval kept at a node right of what is asked, starting by it.
pub(crate) const STARTING: &str = "SELECT fact FROM cover_interval
     WHERE space = ?1 AND role = ?2 AND within = ?3 AND fork = ?4 AND first <= ?5";
/// The facts that cover an interval kept at a node within what is asked.
pub(crate) const FORKED: &str = "SELECT fact FROM cover_interval
     WHERE space = ?1 AND role = ?2 AND within = ?3 AND fork BETWEEN ?4 AND ?5";
/// The facts that cover a seat, a prefix or an interval of a role.
pub(crate) const ALL: [&str; 3] = [
    "SELECT fact FROM cover_seat WHERE space = ?1 AND role = ?2",
    "SELECT fact FROM cover_prefix WHERE space = ?1 AND role = ?2",
    "SELECT fact FROM cover_interval WHERE space = ?1 AND role = ?2",
];

/// Returns the id of each fact of `space` one of whose regions overlaps `region`, each once and
/// in the order of the ids; none for an interval that holds no seat.
///
/// # Errors
///
/// [`Error::TooLarge`] for an interval whose first or last point is not below 2^63.
pub(crate) fn overlapping(
    connection: &Connection,
    space: &str,
    region: &Region,
) -> Result<BTreeSet<String>, Error> {
    let mut found = Found {
        connection,
        ids: BTreeSet::new(),
    };
    let Some(asked) = cover(region)? else {
        return Ok(found.ids);
    };
    match &asked {
        Cover::Seat {
            role,
            point,
            numbered,
        } => {
            found.add(EVERY, [(space, role)])?;
            found.add(SEAT, [(space, role, point)])?;
            found.add(
                PREFIX,
                holding(point).into_iter().map(|at| (space, role, at)),
            )?;
            if let Some((within, at)) = numbered {
                found.intervals(space, role, within, (*at, *at))?;
            }
        }
        Cover::Prefix {
            role,
            prefix,
            numbered,
        } => {
            let (low, high) = below(prefix);
            found.add(EVERY, [(space, role)])?;
            found.add(SEAT, [(space, role, prefix)])?;
            found.add(SEATS_FROM, [(space, role, &low, &high)])?;
            found.add(
                PREFIX,
                holding(prefix).into_iter().map(|at| (space, role, at)),
            )?;
            found.add(PREFIXES_FROM, [(space, role, &low, &high)])?;
            found.add(INTERVALS_OF, [(space, role, prefix)])?;
            found.add(INTERVALS_FROM, [(space, role, &low, &high)])?;
            if let Some((within, at)) = numbered {
                found.intervals(space, role, within, (*at, *at))?;
            }
        }
        Cover::Interval {
            role,
            within,
            fork: _,
            first,
            last,
        } => {
            found.add(EVERY, [(space, role)])?;
            found.add(SEATS_NUMBERED, [(space, role, within, first, last)])?;
            found.add(
                PREFIX,
                holding(within).into_iter().map(|at| (space, role, at)),
            )?;
            found.add(PREFIXES_NUMBERED, [(space, role, within, first, last)])?;
            found.intervals(space, role, within, (*first, *last))?;
        }
        Cover::Every { role } => {
            found.add(EVERY, [(space, role)])?;
            for query in ALL {
                found.add(query, [(space, role)])?;
            }
        }
    }
    Ok(found.ids)
}

/// Holds the ids a read has found, on the read's connection.
struct Found<'a> {
    /// The read's connection, inside its transaction.
    connection: &'a Connection,
    /// The ids found.
    ids: BTreeSet<String>,
}

impl Found<'_> {
    /// Adds the fact ids a query finds under each of its keys, the query prepared once.
    fn add<P: Params>(
        &mut self,
        query: &str,
        each: impl IntoIterator<Item = P>,
    ) -> Result<(), Error> {
        let mut statement = self.connection.prepare(query).map_err(fault)?;
        for keys in each {
            let mut rows = statement.query(keys).map_err(fault)?;
            while let Some(row) = rows.next().map_err(fault)? {
                self.ids.insert(row.get(0).map_err(fault)?);
            }
        }
        Ok(())
    }

    /// Adds the facts that cover an interval of the type `within` meeting the numbers from `low`
    /// to `high`: those kept at a node between them, at a node above `low` and left of it that
    /// reach it, and at a node above `high` and right of it that start by it.
    fn intervals(
        &mut self,
        space: &str,
        role: &str,
        within: &str,
        (low, high): (i64, i64),
    ) -> Result<(), Error> {
        self.add(FORKED, [(space, role, within, low, high)])?;
        let left = path(low).into_iter().filter(|node| *node < low);
        self.add(REACHING, left.map(|node| (space, role, within, node, low)))?;
        let right = path(high).into_iter().filter(|node| *node > high);
        self.add(
            STARTING,
            right.map(|node| (space, role, within, node, high)),
        )
    }
}

/// The statements that clear a fact's rows, one for each kind of region.
pub(crate) const CLEARED: [&str; 4] = [
    "DELETE FROM cover_seat WHERE space = ?1 AND fact = ?2",
    "DELETE FROM cover_prefix WHERE space = ?1 AND fact = ?2",
    "DELETE FROM cover_interval WHERE space = ?1 AND fact = ?2",
    "DELETE FROM cover_every WHERE space = ?1 AND fact = ?2",
];

/// Holds the statements a commit writes what its facts cover by, each prepared once for the
/// commit.
pub(crate) struct Covering<'a> {
    /// The statements that clear a fact's rows.
    cleared: [Statement<'a>; 4],
    /// The statement that writes a seat's row.
    seat: Statement<'a>,
    /// The statement that writes a prefix's row.
    prefix: Statement<'a>,
    /// The statement that writes an interval's row.
    interval: Statement<'a>,
    /// The statement that writes every seat's row.
    every: Statement<'a>,
}

impl<'a> Covering<'a> {
    /// Returns the statements prepared on the commit's connection.
    pub(crate) fn on(connection: &'a Connection) -> Result<Self, Error> {
        let prepared = |query: &str| connection.prepare(query).map_err(fault);
        let [seats, prefixes, intervals, every] = CLEARED;
        Ok(Self {
            cleared: [
                prepared(seats)?,
                prepared(prefixes)?,
                prepared(intervals)?,
                prepared(every)?,
            ],
            seat: prepared(
                "INSERT OR IGNORE INTO cover_seat (space, fact, role, point, within, number)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?,
            prefix: prepared(
                "INSERT OR IGNORE INTO cover_prefix (space, fact, role, prefix, within, number)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?,
            interval: prepared(
                "INSERT OR IGNORE INTO cover_interval (space, fact, role, within, fork, first, last)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?,
            every: prepared("INSERT OR IGNORE INTO cover_every (space, fact, role) VALUES (?1, ?2, ?3)")?,
        })
    }

    /// Writes the row of each region a fact covers, in place of the ones before.
    pub(crate) fn write(&mut self, space: &str, fact: &str, covers: &[Cover]) -> Result<(), Error> {
        for cleared in &mut self.cleared {
            cleared.execute(params![space, fact]).map_err(fault)?;
        }
        for row in covers {
            match row {
                Cover::Seat {
                    role,
                    point,
                    numbered,
                } => {
                    let (within, at) = numbered.as_ref().map(|(within, at)| (within, at)).unzip();
                    self.seat
                        .execute(params![space, fact, role, point, within, at])
                }
                Cover::Prefix {
                    role,
                    prefix,
                    numbered,
                } => {
                    let (within, at) = numbered.as_ref().map(|(within, at)| (within, at)).unzip();
                    self.prefix
                        .execute(params![space, fact, role, prefix, within, at])
                }
                Cover::Interval {
                    role,
                    within,
                    fork,
                    first,
                    last,
                } => self
                    .interval
                    .execute(params![space, fact, role, within, fork, first, last]),
                Cover::Every { role } => self.every.execute(params![space, fact, role]),
            }
            .map_err(fault)?;
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests;
