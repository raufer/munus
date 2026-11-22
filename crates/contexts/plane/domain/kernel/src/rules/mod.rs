// SPDX-License-Identifier: Apache-2.0
//! Rules (§6): the default guards a send meets (§6.7), and a rule that gates one (§5).
//!
//! [`guards`] names the grammar's guards, says which a send to one seat meets, and holds the
//! repeats guard: the group a message counts in, and when a send is past it. [`gate`] says what a
//! clause that gates a send makes it wait for.

pub mod gate;
pub mod guards;
