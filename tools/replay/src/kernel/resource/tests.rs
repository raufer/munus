// SPDX-License-Identifier: Apache-2.0
//! A resource that keeps the largest token it has seen, played by the driver.

use kernel::shape::ledger::{Generation, Id, Name, Revision};
use kernel::shape::parties::Principal;
use kernel::shape::seats::Token;
use serde_json::{Map, Value, json};

use super::step;
use crate::driver::Built;
use crate::kernel::new;

/// A resource keeps the largest token of one place it has seen, and refuses a smaller one after
/// it; a token never issued is not built.
///
/// Scenario: a space where ana was last issued, for `hold-1`, the token of generation 1 and
/// revision 5, and bo, for `hold-2`, that of revision 3; ana shows hers at `repo`, then bo his;
/// then cy shows one for `hold-1`, which was never issued to him (§3.3, rule 3).
///
/// Expected behavior:
/// - ana's is accepted, and bo's, smaller, is refused after it;
/// - cy's is not built, as a token never issued to its principal.
#[test]
fn a_resource_keeps_the_largest_token_and_refuses_a_smaller_one_after_it() {
    let Ok(Built::Answered(mut space)) = new(&Map::new()) else {
        panic!("no space");
    };
    let token = |revision: u64| Token {
        generation: Generation(1),
        revision: Some(Revision(revision)),
    };
    let key = |hold: &str, who: &str| (Id(hold.to_owned()), Principal(Name(who.to_owned())));
    space.outside.issued.insert(key("hold-1", "ana"), token(5));
    space.outside.issued.insert(key("hold-2", "bo"), token(3));
    let shown = |by: &str, hold: &str| -> Map<String, Value> {
        json!({"do": "resource", "by": by, "hold": hold, "resource": "repo"})
            .as_object()
            .cloned()
            .unwrap_or_default()
    };

    let Some(Built::Answered((space, first))) = step(&space, &shown("ana", "hold-1")) else {
        panic!("ana's token not shown");
    };
    let Some(Built::Answered((space, second))) = step(&space, &shown("bo", "hold-2")) else {
        panic!("bo's token not shown");
    };
    let never = step(&space, &shown("cy", "hold-1"));

    assert_eq!(
        (first.receipt, second.receipt),
        (
            Some(json!({"accepted": true})),
            Some(json!({"accepted": false}))
        )
    );
    assert!(matches!(
        never,
        Some(Built::NotBuilt(what)) if what == "resource: a token never issued to its principal"
    ));
}
