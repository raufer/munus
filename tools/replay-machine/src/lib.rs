// SPDX-License-Identifier: Apache-2.0
//! Replays the kit's vectors through the machine, in its tests alone.
//!
//! The library holds nothing. The second driver, which takes each step and read through the
//! machine over the embedded store in memory, is in the tests (`tests/replay/machine.rs`), the one place
//! the embedded store may be taken; the tool has no example and no bench, which Cargo would give
//! the tests' dependencies too.
