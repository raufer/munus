// SPDX-License-Identifier: Apache-2.0
//! The anchor as an object, on a real server that `MUNUS_TEST_OBJECT_STORE_URL` names: the storage
//! suite's group of the anchor, what making and opening an object answer, the probe at an opening,
//! two writers that read one value, and writers at once. What they hold is what a server that
//! honours its conditions does, so they reach it, each test under a prefix of its own, each on a
//! Tokio runtime of one thread.

#[cfg(test)]
mod factory;
#[cfg(test)]
mod group;
#[cfg(test)]
mod opened;
#[cfg(test)]
mod writers;
