// SPDX-License-Identifier: Apache-2.0
//! What a clause gives: held, not run because the store lacks what it needs, or broken, with
//! what the store answered; and a run of clauses, which a store's test asserts whole.

use std::fmt;

use store::Capability;

/// Says how a clause ran on a store that did not break it.
///
/// # Examples
///
/// ```
/// use munus_store_suite::Ran;
/// use store::Capability;
///
/// assert_ne!(Ran::Held, Ran::Lacked(Capability::Durability));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ran {
    /// The store held the clause.
    Held,
    /// The clause was not run: the store says it lacks this capability, which the clause needs.
    Lacked(Capability),
}

/// Says that a store did not hold a clause: which, the sentence it holds, and what the store
/// answered against it.
///
/// # Examples
///
/// ```
/// use munus_store_suite::Broken;
///
/// let broken = Broken {
///     clause: "a_signal_takes_no_revision",
///     holds: "a signal takes no revision",
///     found: "`keep` answered `not_built`".to_owned(),
/// };
/// assert_eq!(
///     broken.to_string(),
///     "`a_signal_takes_no_revision`: a signal takes no revision, but `keep` answered `not_built`"
/// );
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    /// The clause's name, which is its function's.
    pub clause: &'static str,
    /// The sentence the clause holds.
    pub holds: &'static str,
    /// What the store answered, in words.
    pub found: String,
}

impl fmt::Display for Broken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "`{}`: {}, but {}",
            self.clause, self.holds, self.found
        )
    }
}

/// Returns how a clause went, from what its body found: held or not run as found, or broken
/// with what the store answered.
pub(crate) fn judged(
    clause: &'static str,
    holds: &'static str,
    found: Result<Ran, String>,
) -> Result<Ran, Broken> {
    found.map_err(|found| Broken {
        clause,
        holds,
        found,
    })
}

/// Holds how each clause of a run went, in the order they ran.
///
/// # Examples
///
/// ```
/// use munus_store_suite::{Ran, Run};
/// use store::Capability;
///
/// let mut run = Run::default();
/// run.push("a_clause", Ok(Ran::Held));
/// run.push("another", Ok(Ran::Lacked(Capability::Backup)));
/// assert_eq!(run.held(), ["a_clause"]);
/// assert_eq!(run.lacked(), [("another", Capability::Backup)]);
/// assert!(run.broken().is_empty());
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Run {
    /// Each clause's name and how it went.
    ran: Vec<(&'static str, Result<Ran, Broken>)>,
}

impl Run {
    /// Adds how one clause went.
    pub fn push(&mut self, clause: &'static str, ran: Result<Ran, Broken>) {
        self.ran.push((clause, ran));
    }

    /// Returns this run followed by another.
    #[must_use]
    pub fn and(mut self, other: Self) -> Self {
        self.ran.extend(other.ran);
        self
    }

    /// Returns the clauses the store held, by name.
    #[must_use]
    pub fn held(&self) -> Vec<&'static str> {
        self.ran
            .iter()
            .filter(|(_, ran)| *ran == Ok(Ran::Held))
            .map(|(clause, _)| *clause)
            .collect()
    }

    /// Returns the clauses that were not run, each with the capability the store lacks.
    #[must_use]
    pub fn lacked(&self) -> Vec<(&'static str, Capability)> {
        self.ran
            .iter()
            .filter_map(|(clause, ran)| match ran {
                Ok(Ran::Lacked(capability)) => Some((*clause, *capability)),
                Ok(Ran::Held) | Err(_) => None,
            })
            .collect()
    }

    /// Returns each clause the store broke, with what it answered.
    #[must_use]
    pub fn broken(&self) -> Vec<&Broken> {
        self.ran
            .iter()
            .filter_map(|(_, ran)| ran.as_ref().err())
            .collect()
    }
}

impl fmt::Display for Run {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (clause, ran) in &self.ran {
            match ran {
                Ok(Ran::Held) => writeln!(formatter, "held: `{clause}`")?,
                Ok(Ran::Lacked(capability)) => writeln!(
                    formatter,
                    "not run: `{clause}`, because the store lacks {capability:?}"
                )?,
                Err(broken) => writeln!(formatter, "broken: {broken}")?,
            }
        }
        Ok(())
    }
}
