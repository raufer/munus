// SPDX-License-Identifier: Apache-2.0
//! What every store keeps alike, and that names no database: the form each of the kernel's keys
//! is kept in, the rows a region writes and the searches a read by overlap makes, and the form of
//! a step a commit checks before it writes it.
//!
//! A store's adapter takes these, so that two stores keep one key in one form, find what
//! overlaps a region by the same searches, and refuse a step's form in the same order; each
//! writes its own statements over them.
//!
//! | Module | What it holds |
//! |---|---|
//! | [`keys`] | the form each key is kept in, and the numbers of the kernel as a store's integer holds them |
//! | [`cover`] | the row each region of a fact writes, the tree an interval is kept in, and the searches a read by overlap makes |
//! | [`form`] | the bound on a step's numbers and a sum's window, a space's head as a store keeps it, and the checks of a step's form in the port's order |

pub mod cover;
pub mod form;
pub mod keys;
