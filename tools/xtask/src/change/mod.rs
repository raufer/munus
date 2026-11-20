// SPDX-License-Identifier: Apache-2.0
//! The change that `verify` judges: the changed set, read from git
//! ([`changed`]), and what it affects in the workspace ([`affected`]).

pub mod affected;
pub mod changed;
pub mod reads;
