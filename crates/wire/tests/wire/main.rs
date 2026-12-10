// SPDX-License-Identifier: Apache-2.0
//! The published shapes against what is committed beside them: each schema is
//! the one its type derives, a client written against it reads what the type
//! describes, the registry's file is the registry, and every example is read,
//! and written back byte for byte, or refused; and the digests of the kernel's
//! words are the known answers. Every file is read at compile time.

mod breaks;
mod compat;
mod derived;
mod digests;
mod fixtures;
mod reads;
mod registry;
mod schemas;
mod shapes;
