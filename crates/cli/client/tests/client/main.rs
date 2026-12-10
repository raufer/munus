// SPDX-License-Identifier: Apache-2.0
//! The client's tests, each against a scripted server on the loopback address that answers fixed
//! values of the wire: each route and its typed answer, with what every call states; each class of
//! failure; what a call is made as; and the retries, the literal retry of an act left unsure, and a
//! wait held, answered and dropped.

#[cfg(test)]
mod failures;
#[cfg(test)]
mod given;
#[cfg(test)]
mod made_as;
#[cfg(test)]
mod retries;
#[cfg(test)]
mod routes;
#[cfg(test)]
mod scripted;
