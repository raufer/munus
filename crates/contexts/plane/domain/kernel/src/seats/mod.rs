// SPDX-License-Identifier: Apache-2.0
//! Seats and holds (§3): a role's declaration, the regions of seats, a take, and a hold's reading.
//!
//! [`declare`] makes a role from what its `rule` states, with the defaults of §3.2 where it
//! states none. [`region`] says which seats a region covers and whether two regions overlap,
//! which the store's index by overlap of regions follows. [`take`] holds what a take of a seat in its taker's own name needs: whether a
//! principal may take it, whether a place is free, and the hold it begins. [`read`] says what a
//! seat and a hold read as: whether the seat is vacant, and the token each principal acting
//! under a hold shows.

pub mod declare;
pub mod end;
pub mod read;
pub mod region;
pub mod take;
