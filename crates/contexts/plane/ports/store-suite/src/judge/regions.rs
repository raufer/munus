// SPDX-License-Identifier: Apache-2.0
//! What the clause on the read by region judges: the facts a read found, against those that the
//! kernel's `seats::region::overlaps` says overlap the region asked. The judgment holds no table
//! of its own.

use kernel::seats::region::overlaps;
use kernel::shape::seats::Region;
use store::Read;

use super::rows;

/// Holds that a read by `asked` found exactly each fact of `held` one of whose regions overlaps
/// it, as the kernel says, each once and with its id as what was written of it; `what` names the
/// read.
pub(crate) fn overlapping(
    what: &str,
    read: &Read,
    asked: &Region,
    held: &[(String, Vec<Region>)],
) -> Result<(), String> {
    let due: Vec<(&str, &[u8])> = held
        .iter()
        .filter(|(_, regions)| regions.iter().any(|region| overlaps(region, asked)))
        .map(|(id, _)| (id.as_str(), id.as_bytes()))
        .collect();
    rows(what, read, &due)
}

#[cfg(test)]
mod tests;
