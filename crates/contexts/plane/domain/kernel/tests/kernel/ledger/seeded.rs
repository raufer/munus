// SPDX-License-Identifier: Apache-2.0
//! Cases drawn from a seed, with no dependency: splitmix64, so that a case that breaks a law is
//! drawn again from its seed alone.

/// A source of numbers drawn from one seed, the same each time.
pub struct Seeded(u64);

impl Seeded {
    /// Returns the source drawn from `seed`.
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Returns the next number.
    pub const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// Returns a number from 0 up to, and not including, `bound`, or 0 where it is 0.
    pub fn below(&mut self, bound: u64) -> u64 {
        self.next().checked_rem(bound).unwrap_or(0)
    }

    /// Returns a signed number from 0 up to, and not including, `bound`.
    pub fn amount(&mut self, bound: u64) -> i64 {
        i64::try_from(self.below(bound)).unwrap_or(0)
    }

    /// Returns one of `items`, or none where there is none.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        let at = usize::try_from(self.below(u64::try_from(items.len()).ok()?)).ok()?;
        items.get(at)
    }

    /// Returns whether a draw of one in `chance` came up.
    pub fn one_in(&mut self, chance: u64) -> bool {
        self.below(chance) == 0
    }
}
