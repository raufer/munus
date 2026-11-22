// SPDX-License-Identifier: Apache-2.0
//! The store on Postgres's tests, on a real Postgres that `MUNUS_TEST_POSTGRES_URL` names: each
//! clause of the storage suite's groups of a step and of what takes no revision, a test of its
//! own; how a store is opened and refused; and what the suite cannot see: the clock that runs
//! back, a commit beside the era's move and beside a keep, a call dropped before it ends, and what
//! a step keeps that no call reads back. Each test makes schemas of its own and drives them on a
//! Tokio runtime.

#[cfg(test)]
mod beside;
#[cfg(test)]
mod clauses;
#[cfg(test)]
mod factory;
#[cfg(test)]
mod fixture;
#[cfg(test)]
mod opening;
#[cfg(test)]
mod writers;
