// SPDX-License-Identifier: Apache-2.0
//! The kernel's words as they travel: an act, an entry of the ledger, a receipt and a declared field, the sums they name, the digests the kernel compares, and the problem that answers an act the plane refused.
//!
//! An act is what a client sends (§7), made as a seat or as the scope's
//! owner; an entry is what the ledger records of it (§1.1); a receipt is what
//! a write returns (§13), and a problem what an HTTP answer carries in its
//! place where the plane refused. Each sum that these name is closed in code
//! and open on the wire, through [`Open`], but what an act is made as, which
//! is closed on the wire too. Every number of 64 bits travels as a
//! [`Natural`]. An act and its content each have a [`Digest`], taken of their
//! hashed form, and the type parameter keeps the one from standing where the
//! other is expected.
//!
//! [`Open`]: crate::Open
//! [`Natural`]: crate::Natural

mod act;
mod content;
mod digest;
mod entry;
mod field;
mod party;
mod problem;
mod receipt;
mod sums;

pub use act::Act;
pub use content::Content;
pub use digest::Digest;
pub use entry::{Entry, Fact};
pub use field::{Field, FieldType, Strength};
pub use party::{Author, Capacity, MadeAs};
pub use problem::Problem;
pub use receipt::{Receipt, Wake};
pub use sums::{ActName, ActOutcome, FactKind, WakeDecision};
