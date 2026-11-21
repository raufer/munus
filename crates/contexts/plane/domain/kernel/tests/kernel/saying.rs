// SPDX-License-Identifier: Apache-2.0
//! Saying and owing (§4): each act on a task, decided by admission, in its verdict, its
//! refusals and each check it meets that is not built; a send under a turn; work under a hold;
//! the properties P2, P4 and P11, each a plain function over a state, held on walks through
//! admission over a space that answers from its own state.

pub mod acts;
mod covered;
mod guards;
mod holders;
mod owing;
mod parent;
pub mod properties;
mod reads;
mod returned;
mod signals;
mod walk;
mod work;
pub mod world;
