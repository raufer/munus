// SPDX-License-Identifier: Apache-2.0
//! The machine's tests: the journey through it on the embedded store, each way an act can go
//! besides landing, a retry under an act's id, the courier's pass and its loop over the spaces, a
//! heartbeat and its silence, the tasks in hand under a hold, a wait held open, and the bytes it
//! spells of an entry and of a fact, read back.

#[cfg(test)]
mod admit;
#[cfg(test)]
mod again;
#[cfg(test)]
mod courier;
#[cfg(test)]
mod heartbeat;
#[cfg(test)]
mod held;
#[cfg(test)]
mod journey;
#[cfg(test)]
mod moving;
#[cfg(test)]
mod pulled;
#[cfg(test)]
mod raced;
#[cfg(test)]
mod react;
#[cfg(test)]
mod retry;
#[cfg(test)]
mod setting;
#[cfg(test)]
mod showing;
#[cfg(test)]
mod space;
#[cfg(test)]
mod spell;
#[cfg(test)]
mod wait;
