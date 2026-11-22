// SPDX-License-Identifier: Apache-2.0
//! Waiting, and time (§5): how a fact ends by the clock.
//!
//! [`deadline`] holds when a task's deadline comes, in each of its positions, and what the task
//! is once it has expired; [`acts`] holds what each act records first of what fell due on the
//! facts it names (§8.1, step 4), in the order §8.2 gives, and that it reads every other fact, as
//! a signal and a read do, as it stands; [`together`] holds what an act records where two things
//! fall due on its way: a hold's end that gives back the task it names, then that task's expiry,
//! and an expiry that passes the budget above; [`gated`] holds that what meets a gated act before
//! it is built stops as not built, in words that name it.

mod acts;
mod deadline;
mod gated;
mod together;
