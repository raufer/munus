// SPDX-License-Identifier: Apache-2.0
//! The kernel's tests: the form in which every decider is asked, with the number of rounds each
//! takes; each act that admission decides, in its rounds, its verdict, its refusals and each
//! check it meets that is not built; what a reader sees; what applies a verdict; and the ledger's
//! laws, held over cases generated from a seed.

#[cfg(test)]
mod fold;
#[cfg(test)]
mod form;
#[cfg(test)]
mod ledger;
#[cfg(test)]
mod project;
#[cfg(test)]
mod rule;
#[cfg(test)]
mod send;
#[cfg(test)]
mod take;
#[cfg(test)]
mod talk;
