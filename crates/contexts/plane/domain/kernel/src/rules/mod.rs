// SPDX-License-Identifier: Apache-2.0
//! Rules (§6): the default guards a send meets (§6.7).
//!
//! [`guards`] names the grammar's guards, says which a send to one seat meets, and holds the
//! repeats guard: the group a message counts in, and when a send is past it.

pub mod guards;
