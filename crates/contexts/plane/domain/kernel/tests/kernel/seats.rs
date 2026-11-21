// SPDX-License-Identifier: Apache-2.0
//! Seats and holds (§3): each law as a plain function over regions and seats, apart from the
//! cases that hold it, so that a walk of the kernel can call the same functions; and the tests
//! that hold each.
//!
//! [`laws`] holds the laws of regions; [`region`] holds the one function that says whether two
//! regions overlap to its table of known answers and to those laws; [`covered`] what a
//! registration of a region holds up to; [`due`] when a hold next falls due by the clock; and
//! [`ended`] a release and a revoke of a hold, taken as acts and not built.

mod covered;
mod due;
mod ended;
pub mod laws;
mod region;
