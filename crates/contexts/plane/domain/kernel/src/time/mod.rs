// SPDX-License-Identifier: Apache-2.0
//! Waiting, and time (§5): how a fact ends by the clock.
//!
//! [`deadline`] says when a task's deadline has come by an act's time, so that the act records
//! its end first (§8.1, step 4), and what the task is once it has expired. What falls due on a
//! fact that no act names is the courier's (§8.2), and an act reads it as it stands.

pub mod deadline;
