// SPDX-License-Identifier: Apache-2.0
//! The nearest valid values to one that missed (§8.1): found by canonical form and by similarity
//! between canonical forms, with no model; at most three, the most similar first.
//!
//! A section's folder gives the values that were valid, such as the holds a seat holds for a
//! capacity it does not hold, and admission picks the nearest of them here, the kernel's one
//! implementation of the rule. The similarity is Ratcliff and Obershelp's ratio: twice the
//! matching characters over the sum of the two lengths, the matches found as the longest block the
//! two have in common, then the same on each side of it; a candidate is near at a ratio of at least
//! 0.6, compared as an exact fraction.
//!
//! Where the text says nothing, the function keeps the model's order, which the text does not
//! state: candidates of equal similarity come in the descending order of their canonical forms; of
//! two candidates with one canonical form, the first in the order of the names is kept and the
//! other dropped; of two longest blocks, the one that starts first in the candidate is taken, then
//! the one that starts first in the name that missed. Where the model's library and the text
//! differ, it follows the text: the library sets aside the characters that are frequent in a name
//! of 200 characters or more before it matches, and nothing here sets any aside.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::shape::ledger::Name;

/// How many nearest values a refusal carries at most (§8.1).
pub const NEAREST: usize = 3;

/// Returns a name in canonical form (§8.1): in lower case, with its separators, `-`, `_`, `.`, `/`
/// and spaces, removed, and one final `s` removed.
#[must_use]
pub fn canonical(name: &str) -> String {
    let mut form: String = name
        .to_lowercase()
        .chars()
        .filter(|character| !matches!(character, '-' | '_' | '.' | '/' | ' '))
        .collect();
    if form.ends_with('s') {
        form.pop();
    }
    form
}

/// Returns the nearest of `valid` to `missed` (§8.1): those whose canonical form is at least 0.6
/// similar to the canonical form of `missed`, at most [`NEAREST`], the most similar first, each
/// in the form it was given. None where none is near.
#[must_use]
pub fn nearest(missed: &Name, valid: &[Name]) -> Vec<Name> {
    let mut names: Vec<&Name> = valid.iter().collect();
    names.sort();
    let mut forms: Vec<(Vec<char>, &Name)> = Vec::new();
    for name in names {
        let form: Vec<char> = canonical(&name.0).chars().collect();
        if !forms.iter().any(|(known, _)| *known == form) {
            forms.push((form, name));
        }
    }
    let asked: Vec<char> = canonical(&missed.0).chars().collect();
    let mut near: Vec<(Similarity, &Vec<char>, &Name)> = forms
        .iter()
        .map(|(form, name)| (similarity(form, &asked), form, *name))
        .filter(|(similar, _, _)| similar.near())
        .collect();
    near.sort_by(|left, right| right.0.compare(&left.0).then_with(|| right.1.cmp(left.1)));
    near.into_iter()
        .take(NEAREST)
        .map(|(_, _, name)| name.clone())
        .collect()
}

/// A ratio of similarity, as the characters that match and the two lengths summed.
#[derive(Clone, Copy, Debug)]
struct Similarity {
    /// The characters that match.
    matched: u128,
    /// The two lengths, summed.
    total: u128,
}

impl Similarity {
    /// Returns whether the ratio is at least 0.6: twice the matches over the total, at least
    /// three fifths. Two empty forms are the same.
    const fn near(self) -> bool {
        self.total == 0 || self.matched * 10 >= self.total * 3
    }

    /// Returns how this ratio compares with `other`, by cross multiplication, two empty forms
    /// being a ratio of one.
    fn compare(&self, other: &Self) -> Ordering {
        let (left, left_total) = self.parts();
        let (right, right_total) = other.parts();
        (left * right_total).cmp(&(right * left_total))
    }

    /// Returns the matches and the total, two empty forms read as one match in two.
    const fn parts(self) -> (u128, u128) {
        if self.total == 0 {
            (1, 2)
        } else {
            (self.matched, self.total)
        }
    }
}

/// Returns the similarity of a candidate's canonical form and that of the name that missed.
fn similarity(candidate: &[char], missed: &[char]) -> Similarity {
    let sum = candidate.len().saturating_add(missed.len());
    Similarity {
        matched: u128::try_from(matched(candidate, missed)).unwrap_or(u128::MAX),
        total: u128::try_from(sum).unwrap_or(u128::MAX),
    }
}

/// Returns how many characters of `a` and `b` match: the longest block they have in common, then
/// the same on each side of it, until no block is left.
fn matched(a: &[char], b: &[char]) -> usize {
    let mut spans = vec![(0, a.len(), 0, b.len())];
    let mut count: usize = 0;
    while let Some((a_from, a_to, b_from, b_to)) = spans.pop() {
        let (at_a, at_b, length) = longest(a, b, (a_from, a_to), (b_from, b_to));
        if length == 0 {
            continue;
        }
        count = count.saturating_add(length);
        if a_from < at_a && b_from < at_b {
            spans.push((a_from, at_a, b_from, at_b));
        }
        let (a_after, b_after) = (at_a.saturating_add(length), at_b.saturating_add(length));
        if a_after < a_to && b_after < b_to {
            spans.push((a_after, a_to, b_after, b_to));
        }
    }
    count
}

/// Returns the longest block that `a` within `a_span` and `b` within `b_span` have in common, as
/// where it starts in each and its length: of two as long, the one that starts first in `a`, then
/// first in `b`.
fn longest(
    a: &[char],
    b: &[char],
    (a_from, a_to): (usize, usize),
    (b_from, b_to): (usize, usize),
) -> (usize, usize, usize) {
    let width = b_to.saturating_sub(b_from);
    let mut before = vec![0_usize; width];
    let mut best = (a_from, b_from, 0_usize);
    for i in a_from..a_to {
        let here = a.get(i);
        let mut row = vec![0_usize; width];
        for x in 0..width {
            let j = b_from.saturating_add(x);
            if here.is_none() || b.get(j) != here {
                continue;
            }
            let run = x
                .checked_sub(1)
                .and_then(|left| before.get(left))
                .copied()
                .unwrap_or(0)
                .saturating_add(1);
            if let Some(cell) = row.get_mut(x) {
                *cell = run;
            }
            if run > best.2 {
                best = (i + 1 - run, j + 1 - run, run);
            }
        }
        before = row;
    }
    best
}
