// SPDX-License-Identifier: Apache-2.0
//! Waiting, and time (§5): a gated act, its pass and its expiry, and how a fact ends by the clock.
//!
//! [`gated`] holds a gated act's positions, each transition taking the act that waits by value,
//! and what a gated send opens at its pass; [`expiry`] says when a gated act expires and when its
//! expiry has come; [`witness`] says who may let it pass by an approval. [`deadline`] says when a
//! task's deadline has come by an act's time, so that the act records its end first (§8.1, step
//! 4), and what the task is once it has expired. What falls due on a fact that no act names is the
//! courier's (§8.2), and an act reads it as it stands.

pub mod deadline;
pub mod expiry;
pub mod gated;
pub mod witness;
