// SPDX-License-Identifier: Apache-2.0
//! The machine: what composes the kernel with a store, and the forms it keeps their values in.
//!
//! The kernel decides; the store keeps; the machine asks the one and writes to the other, and
//! decides nothing of its own. [`spell`] holds the forms in which it keeps an entry and a fact.

pub mod spell;
