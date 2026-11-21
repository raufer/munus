// SPDX-License-Identifier: Apache-2.0
//! Saying and owing (§4): what a send opens, and what a task reads as.
//!
//! [`send`] holds what a send to one seat states, and what it opens: the message, its task at
//! the address, and the `task` it serves to the address's head. [`task`] says what a task
//! reads as: its position, whether it is unattended, its sender and its deadline.

pub mod send;
pub mod task;
