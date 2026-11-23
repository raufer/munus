// SPDX-License-Identifier: Apache-2.0
//! Saying and owing (§4): what a send opens, custody, the endings, and what a task reads as.
//!
//! [`send`] holds what a send states, to one seat or to a selection, and what it opens, and the
//! message any act leaves; [`parent`] its turn and its parent, by §10's table; [`stamp`] what its
//! task is stamped with; [`joined`] which message about a task joins it, and how a question stops
//! its clock; [`selection`] a selection's seats, each once, and the party its message is to;
//! [`copies`] how many copies a seat's places allow, the copies a send of several opens, and one
//! copy each; [`set`] how copies under a line close together, once, and what their set counts;
//! [`ask`] what an ask states, the set it opens, what is added to it and how an answer counts.
//! [`task`] says what a task reads as. [`on`] says who may act on a task; [`custody`] how a take,
//! a taking on and a giving back move it; [`ending`] how a task ends; [`amend`] how its deadline
//! changes; [`cost`] what a cost's record states; and [`turn`] how a turn ends, and how its
//! showings count.

pub mod amend;
pub mod ask;
pub mod copies;
pub mod cost;
pub mod custody;
pub mod ending;
pub mod joined;
pub mod on;
pub mod parent;
pub mod selection;
pub mod send;
pub mod set;
pub mod stamp;
pub mod task;
pub mod turn;
