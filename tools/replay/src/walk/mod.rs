// SPDX-License-Identifier: Apache-2.0
//! The walk: the reference model and the kernel, step for step, from a seed, stopped at the
//! first step on which they differ.
//!
//! A walk is a vector made as it is replayed. The model draws each step from its own state and
//! says what it observed ([`live::Model`], which `models/reference/record/walk.py` answers as a
//! child process); the walk replays the vector so far with that step against the kernel's
//! driver, from the start each time, and answers the model:
//!
//! - the step passed: it is kept, and the model draws the next from the state it leaves;
//! - the kernel answers the step's input as not built: the step is withdrawn on both sides, as
//!   if never drawn, and counted by what was not built; the model is a pure state machine, so
//!   the state stands as it was, and the walk draws again;
//! - a read is not built at the step that first states it: the read is left unread for the rest
//!   of the walk, and counted;
//! - a read that was answered at an earlier step is not built now: it is left unread too, taken
//!   out of every line kept, and counted apart, as answered before;
//! - a read whose name only a read left unread bound, as an answer's message, which no entry
//!   names: it is left unread with it, and counted under its own words;
//! - a step kept before that no longer replays is a difference;
//! - any other difference stops the walk, with the step, the observation and both answers.
//!
//! So the walk keeps to what the kernel has built, and goes further as it builds more, with no
//! change here. What was withdrawn and left unread is the walk's census, which a run prints and
//! nothing holds.
//!
//! Beside the kit's reads, which stand after every step, [`checked::Checked`] reads the kernel's
//! own state after each step: it is the fold of the verdicts from the start, and so from every
//! point a backup could be taken, and whatever laws its caller gives hold of it. A fault planted in the
//! state that no answer and no read shows is so found at the step that plants it.

pub mod checked;
pub mod child;
pub mod live;
pub mod run;
