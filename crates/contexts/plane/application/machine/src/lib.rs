// SPDX-License-Identifier: Apache-2.0
//! The machine: what composes the kernel with a store, and how it spells what the store holds.
//!
//! The kernel decides; the store keeps; the machine asks the one and writes to the other, and
//! decides nothing of its own. [`spell`] holds how it spells an entry and a fact as bytes.

pub mod spell;
