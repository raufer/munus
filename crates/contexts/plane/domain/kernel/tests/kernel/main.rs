// SPDX-License-Identifier: Apache-2.0
//! The kernel's tests: the form in which every decider is asked, with the number of rounds each
//! takes; each act that admission decides, a take made as a seat among them, in its rounds, its
//! verdict, its refusals and each check it meets that is not built; who acts, in what capacity,
//! and the nearest valid values where a capacity is not held; what a reader sees; what applies a
//! verdict; the ledger's laws and those of regions, held over cases generated from a seed; and
//! the round trip of what the kernel reads.

#[cfg(test)]
mod bind;
#[cfg(test)]
mod fold;
#[cfg(test)]
mod form;
#[cfg(test)]
mod laws;
#[cfg(test)]
mod ledger;
#[cfg(test)]
mod nearest;
#[cfg(test)]
mod parties;
#[cfg(test)]
mod project;
#[cfg(test)]
mod react;
#[cfg(test)]
mod rule;
#[cfg(test)]
mod saying;
#[cfg(test)]
mod seats;
#[cfg(test)]
mod send;
#[cfg(test)]
mod take;
#[cfg(test)]
mod talk;
#[cfg(test)]
mod time;
