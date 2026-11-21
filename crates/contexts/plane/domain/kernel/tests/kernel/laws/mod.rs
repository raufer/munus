// SPDX-License-Identifier: Apache-2.0
//! The laws of what the kernel reads, each a plain function that states its terms itself, and
//! the tests that hold each over its cases. The ledger's laws are in `ledger/properties.rs`,
//! which a walk of the model and the kernel calls after each step as they are.

mod answers;

use std::fmt::Debug;

use munus_kernel::shape::ask::{Answers, Kind};

/// The round trip of one answer the kernel reads: an answer put under its question's key is read
/// back under that key as it was put, and no other key of its kind reads it; and filling an
/// empty table with that question from a table that holds the answer puts that answer alone,
/// and says it did, while filling it with `other`, which that table does not hold, puts nothing
/// and says so.
pub fn answer_round_trip<K: Kind>(
    key: &K::Key,
    value: &K::Value,
    other: &K::Key,
) -> Result<(), String>
where
    K::Key: Debug,
    K::Value: PartialEq + Debug,
{
    let mut held = Answers::default();
    held.put::<K>(key.clone(), value.clone());
    if held.get::<K>(key) != Some(value) {
        return Err(format!(
            "{key:?} reads back {:?}, put as {value:?}",
            held.get::<K>(key)
        ));
    }
    if key != other && held.get::<K>(other).is_some() {
        return Err(format!("{other:?} reads the answer put under {key:?}"));
    }
    let mut filled = Answers::default();
    if !filled.fill(&K::question(key.clone()), &held) || filled != held {
        return Err(format!(
            "filling {key:?} from a table that holds it gives {filled:?}"
        ));
    }
    let mut empty = Answers::default();
    if key != other
        && (empty.fill(&K::question(other.clone()), &held) || empty != Answers::default())
    {
        return Err(format!(
            "filling {other:?} from a table that does not hold it gives {empty:?}"
        ));
    }
    Ok(())
}
