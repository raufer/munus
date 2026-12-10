// SPDX-License-Identifier: Apache-2.0
//! A floor: how many of the conformance vectors pass through one driver, as the file that names
//! them says. The kit reads the floors; the replayers write and hold them.

/// How many vectors pass, of how many there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Floor {
    /// The vectors that pass.
    pub passed: usize,
    /// The vectors there are.
    pub of: usize,
}

/// The floors the scoreboard reports beside the journeys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Floors {
    /// The vectors that pass against the kernel's driver.
    pub kernel: Floor,
    /// The vectors that pass through the machine.
    pub machine: Floor,
}

/// Returns how many names a floor's file holds: each line that is neither blank nor a comment.
#[must_use]
pub fn names(text: &str) -> usize {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .count()
}
