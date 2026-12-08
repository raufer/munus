// SPDX-License-Identifier: Apache-2.0
//! Who acts (§2): the seat an act is made as, the capacity it names, and the chain of holds.
//!
//! A principal never acts in its own name. [`acting`] says whether it attends the seat it acts as,
//! by the chain of holds that one question answers, the registration and the binding together
//! (`kind::Chain`), and gives the author that an entry records. [`capacity`] looks the capacity the
//! act names up in that same answer, and never searches for one that fits; where it is no live
//! hold of the seat, it gives the values that were valid, among which admission finds the nearest.

use crate::shape::parties::{Author, Principal};

pub mod acting;
pub mod capacity;

/// Returns the principal an author acted as, where it acted as a seat: none for the scope's owner
/// acting as no seat, and for the plane (§1.1, §2).
#[must_use]
pub const fn principal(author: &Author) -> Option<&Principal> {
    match author {
        Author::Principal {
            principal,
            seat: _,
            capacity: _,
            chain: _,
        } => Some(principal),
        Author::Owner(_) | Author::Plane(_) => None,
    }
}
