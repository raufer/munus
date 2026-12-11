// SPDX-License-Identifier: Apache-2.0
//! The kit's own tests: each journey against a driver in memory that does what the kit expects,
//! or fails in one named way; the scoreboard's two forms; the floors as the kit reads them; and
//! the invariants and the first rung's list. The journeys against the program's own crates are
//! the host's tests.

#[cfg(test)]
mod aside;
#[cfg(test)]
mod echo;
#[cfg(test)]
mod expiry;
#[cfg(test)]
mod floor;
#[cfg(test)]
mod ideal;
#[cfg(test)]
mod invariant;
#[cfg(test)]
mod question;
#[cfg(test)]
mod releases;
#[cfg(test)]
mod retry;
#[cfg(test)]
mod scoreboard;
#[cfg(test)]
mod showings;
#[cfg(test)]
mod taken;
#[cfg(test)]
mod takeover;
#[cfg(test)]
mod tell;
