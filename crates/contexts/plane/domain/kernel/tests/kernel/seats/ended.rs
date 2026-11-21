// SPDX-License-Identifier: Apache-2.0
//! A hold's end by an act (§3.3, rule 4; §7): a `release` and a `revoke` of a hold are taken as
//! acts, and stop as not built until the section on seats decides them.

use munus_kernel::acts::{Releasing, Revoking, Stated};
use munus_kernel::admit::Admit;
use munus_kernel::seats::end::{Release, Revoke};
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::Id;

use crate::talk::{converse, made, name, seat, world};

/// A release and a revoke of a hold stop as not built, after the steps every act shares.
///
/// Scenario: ana, as `agent/ana`, releases `hold-1`; the scope's owner revokes `hold-1` on the
/// ground `policy`; nothing is recorded under either act's id (§3.3, rule 4; §7; §8.1).
///
/// Expected behavior:
/// - the release stops as not built, as a release of a hold;
/// - the revoke stops as not built, as a revoke of a hold;
/// - each is the act of its word, and states how the hold ended, `released` or `revoked`.
#[test]
fn a_release_and_a_revoke_of_a_hold_stop_as_not_built() {
    let hold = Id("hold-1".to_owned());
    let release = Stated::Release(Releasing::Hold(Release { hold: hold.clone() }));
    let revoke = Stated::Revoke(Revoking::Hold(Revoke {
        hold,
        ground: name("policy"),
    }));
    let ana = seat("agent", "ana");
    let answers = world(&["ana", "owner"], "act-1", std::slice::from_ref(&ana));

    let released = converse::<Admit>(&made("ana", Some(ana), "act-1", release.clone()), &answers);
    let revoked = converse::<Admit>(&made("owner", None, "act-1", revoke.clone()), &answers);

    assert_eq!(released.0, Err(NotBuilt("a release of a hold")));
    assert_eq!(revoked.0, Err(NotBuilt("a revoke of a hold")));
    assert_eq!(
        [
            (release.act(), release.declared().said),
            (revoke.act(), revoke.declared().said)
        ],
        [
            (Act::Release, vec![Said::Name(name("released"))]),
            (Act::Revoke, vec![Said::Name(name("revoked"))])
        ]
    );
}
