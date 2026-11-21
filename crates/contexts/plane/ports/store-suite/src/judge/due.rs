// SPDX-License-Identifier: Apache-2.0
//! What the courier's clauses judge: what is due by a time, the earliest first, each item whole.

use store::Due;

use super::few;

/// Returns an item of what is due in words: what falls due, its space, and when.
fn item(due: &Due) -> String {
    format!("`{}` in `{}` at {}", due.about.0, due.space.0.0, due.at.0)
}

/// Returns items of what is due in words, the first few of them and how many more.
fn items(due: &[Due]) -> String {
    let each: Vec<String> = due.iter().map(item).collect();
    format!("{} items [{}]", due.len(), few(&each))
}

/// Holds that what is due came the earliest first, and is exactly the items given, in any order
/// among those due at one time; `what` says which question it answered.
pub(crate) fn due(what: &str, found: &[Due], wanted: &[Due]) -> Result<(), String> {
    let behind = found.windows(2).find_map(|pair| match pair {
        [one, other] if other.at < one.at => Some((one, other)),
        _ => None,
    });
    if let Some((one, other)) = behind {
        return Err(format!(
            "{what} gave {} before {}, which is not the earliest first",
            item(one),
            item(other)
        ));
    }
    let key = |due: &Due| (due.at, due.space.clone(), due.about.clone());
    let mut found_sorted: Vec<&Due> = found.iter().collect();
    let mut wanted_sorted: Vec<&Due> = wanted.iter().collect();
    found_sorted.sort_by_key(|due| key(due));
    wanted_sorted.sort_by_key(|due| key(due));
    if found_sorted == wanted_sorted {
        Ok(())
    } else {
        Err(format!(
            "{what} gave {}, where {} were due",
            items(found),
            items(wanted)
        ))
    }
}

#[cfg(test)]
mod tests;
