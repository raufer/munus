// SPDX-License-Identifier: Apache-2.0
//! The published shapes against what is committed beside them: each schema is
//! the one its type derives, a client written against it reads what the type
//! describes, the registry's file is the registry, and every example is read,
//! and written back byte for byte, or refused; the digests of the kernel's
//! words are the known answers; and a problem carries the refusal it was made
//! from. Every file is read at compile time.

mod breaks;
mod compat;
mod derived;
mod digests;
mod fixtures;
mod problems;
mod reads;
mod registry;
mod schemas;
mod shapes;
mod signalled;
