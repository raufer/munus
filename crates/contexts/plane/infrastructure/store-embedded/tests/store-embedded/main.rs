// SPDX-License-Identifier: Apache-2.0
//! The embedded store's tests, on the store in memory: the storage suite's two groups, called by
//! name; how a store is opened and what it lacks; the store's time; and what it answers to what
//! it has not built. Each drives the store's futures on threads of its own, with no runtime.

#[cfg(test)]
mod calls;
#[cfg(test)]
mod factory;
#[cfg(test)]
mod fixture;
#[cfg(test)]
mod groups;
#[cfg(test)]
mod memory;
