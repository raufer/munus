// SPDX-License-Identifier: Apache-2.0
//! The kernel's words as they travel: an act, an entry of the ledger, a receipt and a declared field, the sums they name, and the digests the kernel compares.
//!
//! An act is what a client sends (§7); an entry is what the ledger records
//! of it (§1.1); a receipt is what a write returns (§13). Each sum that
//! these name is closed in code and open on the wire, through [`Open`]. Every
//! number of 64 bits travels as a [`Natural`]. An act and its content each
//! have a [`Digest`], taken of their hashed form, and the type parameter keeps
//! the one from standing where the other is expected.
//!
//! [`Open`]: crate::Open
//! [`Natural`]: crate::Natural

mod act;
mod content;
mod digest;
mod entry;
mod field;
mod party;
mod receipt;
mod sums;

pub use act::Act;
pub use content::Content;
pub use digest::Digest;
pub use entry::{Entry, Fact};
pub use field::{Field, FieldType, Strength};
pub use party::{Author, Capacity};
pub use receipt::{Receipt, Wake};
pub use sums::{ActName, ActOutcome, FactKind, WakeDecision};
