// SPDX-License-Identifier: Apache-2.0
//! What a store may lack: a store says which clauses of the contract it cannot meet, and the
//! storage suite runs the groups that match. It is each store's own honest word: a store that
//! keeps nothing past its process lacks durability, failover and a backup, and whether it serves
//! several writers at once is for each store to say. The anchor in memory lacks all four.

/// Names a clause of the contract that a store may be unable to meet.
///
/// # Examples
///
/// ```
/// use munus_store::Capability;
///
/// assert_eq!(Capability::ALL.len(), 4);
/// assert!(Capability::ALL.contains(&Capability::Backup));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Capability {
    /// An acknowledged step survives the end of the process that wrote it, and a power cut.
    Durability,
    /// An acknowledged step survives the promotion of a replica.
    Failover,
    /// A backup at one revision, and a restore from it.
    Backup,
    /// Several writers at once, each in a process or a connection of its own.
    SeveralWriters,
}

impl Capability {
    /// Every member, in the order of the sum.
    pub const ALL: &'static [Self] = &[
        Self::Durability,
        Self::Failover,
        Self::Backup,
        Self::SeveralWriters,
    ];
}

/// Names what a store says of itself: the capabilities it lacks.
pub trait Store {
    /// Returns each capability the store lacks, each once; none for a store that meets every
    /// clause.
    fn lacks(&self) -> &[Capability];
}
