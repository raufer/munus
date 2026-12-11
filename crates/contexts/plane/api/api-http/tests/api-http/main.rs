// SPDX-License-Identifier: Apache-2.0
//! The HTTP API's tests, each against a server on the loopback address over a scripted machine,
//! which answers fixed values of the wire through `Speak`, called with the standard library's
//! sockets byte for byte: each route and its answer; who calls, its host, its token and its
//! principal; each problem, its status against its line's; the bounds on a caller; and a stop.

#[cfg(test)]
mod bounds;
#[cfg(test)]
mod callers;
#[cfg(test)]
mod problems;
#[cfg(test)]
mod routes;
#[cfg(test)]
mod served;
#[cfg(test)]
mod stopped;
