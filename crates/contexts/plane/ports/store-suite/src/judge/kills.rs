// SPDX-License-Identifier: Apache-2.0
//! What the harness that ends a process judges: the order of a child's words, what the store
//! holds after a kill against what the child said, and how many kills fell inside a step.

use crate::said::{Acknowledges, Word};

use super::few;

/// How many of a child's last words a message shows.
const LAST: usize = 4;

/// Returns a child's last words in words.
pub(crate) fn last_said(said: &[Word]) -> String {
    let each: Vec<String> = said
        .iter()
        .skip(said.len().saturating_sub(LAST))
        .map(|word| format!("`{}`", word.line()))
        .collect();
    format!("[{}]", few(&each))
}

/// Holds that a child said its words in order: it opened first, then began each step after the
/// one it opened at and had each acknowledged, one step at a time; a word saying it stopped may
/// come last, and so may one saying it holds inside the last step it began, and nothing after.
pub(crate) fn in_order(said: &[Word]) -> Result<(), String> {
    let mut words = said.iter();
    let Some(first) = words.next() else {
        return Ok(());
    };
    let &Word::Opened(opened) = first else {
        return Err(format!(
            "the child said `{}` first, where it opens first",
            first.line()
        ));
    };
    let mut k = opened;
    let mut begun = false;
    let mut held = false;
    for word in words {
        if held {
            return Err(format!(
                "the child said `{}` after it said it held inside step {k}, out of order",
                word.line()
            ));
        }
        let next = match (word, begun) {
            (Word::Begun(step), false) if *step == k + 1 => {
                k = *step;
                Some(true)
            }
            (Word::Acknowledged(step), true) if *step == k => Some(false),
            (Word::Held(step), _) if *step == k && k > opened => {
                held = true;
                Some(begun)
            }
            (Word::Stopped(_), _) => None,
            (Word::Opened(_) | Word::Begun(_) | Word::Acknowledged(_) | Word::Held(_), _) => {
                return Err(format!(
                    "the child said `{}` after step {k} {}, out of order",
                    word.line(),
                    if begun { "began" } else { "was acknowledged" }
                ));
            }
        };
        match next {
            Some(now) => begun = now,
            None => return Ok(()),
        }
    }
    Ok(())
}

/// Holds that the child did not stop, and says why where it did.
pub(crate) fn not_stopped(said: &[Word]) -> Result<(), String> {
    match said.iter().find_map(|word| match word {
        Word::Stopped(why) => Some(why),
        Word::Opened(_) | Word::Begun(_) | Word::Acknowledged(_) | Word::Held(_) => None,
    }) {
        Some(why) => Err(format!("the child stopped before it was ended: {why}")),
        None => Ok(()),
    }
}

/// Holds what the store holds after a kill against what the child said and what stood before:
/// the step the child opened at is the one the store held, and the store holds no fewer steps
/// than were acknowledged or had landed, and no more than were begun; returns the steps
/// acknowledged so far.
pub(crate) fn kept(said: &[Word], (acked, landed): (u64, u64), found: u64) -> Result<u64, String> {
    if let Some(Word::Opened(opened)) = said.first()
        && *opened != landed
    {
        return Err(format!(
            "the child opened the store at step {opened}, where it held step {landed}"
        ));
    }
    let acknowledged = said.iter().fold(acked, |most, word| match word {
        Word::Acknowledged(k) => most.max(*k),
        Word::Opened(_) | Word::Begun(_) | Word::Stopped(_) | Word::Held(_) => most,
    });
    let begun = said.iter().fold(landed, |most, word| match word {
        Word::Begun(k) => most.max(*k),
        Word::Opened(_) | Word::Acknowledged(_) | Word::Stopped(_) | Word::Held(_) => most,
    });
    if found < acknowledged {
        Err(format!(
            "the store holds step {found}, where step {acknowledged} was acknowledged"
        ))
    } else if found < landed {
        Err(format!(
            "the store holds step {found}, where step {landed} had landed before this kill"
        ))
    } else if found > begun {
        Err(format!(
            "the store holds step {found}, where no step past {begun} was begun"
        ))
    } else {
        Ok(acknowledged)
    }
}

/// Returns whether a kill fell inside a step: after the child began it and before its commit was
/// acknowledged, or right after it said that it holds inside the step it began last, or, where the
/// child acknowledges first, right after that word.
pub(crate) fn inside(said: &[Word], acknowledges: Acknowledges) -> bool {
    match (acknowledges, said) {
        (Acknowledges::AfterTheCommit, [.., Word::Begun(_)]) => true,
        (
            Acknowledges::AfterTheCommit | Acknowledges::BeforeTheCommit,
            [.., Word::Begun(k), Word::Held(held)],
        ) => k == held,
        (Acknowledges::BeforeTheCommit, [.., Word::Begun(k), Word::Acknowledged(acked)]) => {
            k == acked
        }
        (Acknowledges::AfterTheCommit | Acknowledges::BeforeTheCommit, _) => false,
    }
}

/// Holds that enough kills fell inside a step.
pub(crate) fn enough(inside: u64, kills: u64, least: u64) -> Result<(), String> {
    if inside >= least {
        Ok(())
    } else {
        Err(format!(
            "{inside} of {kills} kills fell inside a step, where at least {least} were due: the \
             child was ended between its commits, so the harness held nothing of a commit"
        ))
    }
}

#[cfg(test)]
mod tests;
