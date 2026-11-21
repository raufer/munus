// SPDX-License-Identifier: Apache-2.0
//! What a registration of a region holds up to (§2, §3.1, §3.3, rule 3): the seat it covers is
//! attended, a binding that seat holds shows its registrant's token, and its registrant reads it
//! as that seat, and once it has ended, as a seat it no longer attends.

use munus_kernel::project::{Project, Read, Reader, Seen, Thing};
use munus_kernel::seats::read;
use munus_kernel::shape::ask::{NotBuilt, kind};
use munus_kernel::shape::ledger::{Generation, Id, Revision, Time};
use munus_kernel::shape::parties::{Chain, Credential};
use munus_kernel::shape::seats::{Ended, Ending, Hold, Holder, Lapse, Live, Region, Seat, Token};

use crate::talk::{converse, name, principal, registration, seat, space, world};

/// Ana's registration of every seat of `agent` under the prefix `ana`, made at revision `at`.
fn of_prefix(at: u64) -> Live {
    Live {
        region: Region::Prefix {
            space: space(),
            role: name("agent"),
            prefix: name("ana"),
        },
        ..registration("ana", &seat("agent", "ana"), at)
    }
}

/// A binding of `team/x` that the seat `agent/ana/desk` holds, taken at revision 5, of one place.
fn bound() -> Live {
    Live {
        id: Id("hold-5".to_owned()),
        holder: Holder::Seat(seat("agent", "ana/desk")),
        region: Region::Seat(seat("team", "x")),
        units: 1,
        limit: Some(1),
        generation: Generation(1),
        token: Token {
            generation: Generation(1),
            revision: Some(Revision(5)),
        },
        began: Time(0),
        taken: Revision(5),
        renewed: Time(0),
        source: None,
    }
}

/// A binding held by a seat that a registration of a region covers shows its registrant's token.
///
/// Scenario: ana's registration of the prefix `ana` of `agent`, made at revision 2 and then at
/// revision 9, is under the seat `agent/ana/desk`, which holds `team/x` by a take at revision
/// 5, of one place; bo's registration of `agent/bo` is beside it (§3.3, rule 3).
///
/// Expected behavior:
/// - with the registration of revision 2, ana alone shows the binding's token, of revision 5;
/// - with the registration of revision 9, the latest take in her chain, she shows revision 9.
#[test]
fn a_binding_under_a_registration_of_a_region_shows_its_registrants_token() {
    let bo = Hold::Live(registration("bo", &seat("agent", "bo"), 3));
    let token = |revision| Token {
        generation: Generation(1),
        revision: Some(Revision(revision)),
    };
    let early = [Hold::Live(of_prefix(2)), bo.clone()];
    let late = [Hold::Live(of_prefix(9)), bo];

    assert_eq!(
        read::tokens(&bound(), &early),
        [(principal("ana"), token(5))]
    );
    assert_eq!(
        read::tokens(&bound(), &late),
        [(principal("ana"), token(9))]
    );
}

/// A principal reads its registration of a region as a seat it covers, and not as a seat of its
/// role outside it.
///
/// Scenario: ana attends `agent/ana/desk` by her registration of the prefix `ana` of `agent`,
/// and `agent/bo` by a registration of that seat alone; she reads her registration of the
/// prefix, by its id, as each of the two seats (§3.1, §8.3).
///
/// Expected behavior:
/// - as `agent/ana/desk` she sees it whole, with her own token;
/// - as `agent/bo`, which it does not cover, the read stops as not built, as a reader that does
///   not hold the hold it reads.
#[test]
fn a_principal_reads_its_registration_of_a_region_as_a_seat_it_covers() {
    let desk = seat("agent", "ana/desk");
    let hold = of_prefix(2);
    let mut answers = world(&["ana"], "none", &[]);
    answers.put::<kind::Chain>(
        (principal("ana"), desk.clone(), None),
        Some(Chain {
            registration: hold.clone(),
            binding: None,
            custody: None,
        }),
    );
    answers.put::<kind::Hold>(hold.id.clone(), Some(Hold::Live(hold.clone())));
    let bo = seat("agent", "bo");
    answers.put::<kind::Chain>(
        (principal("ana"), bo.clone(), None),
        Some(Chain {
            registration: Live {
                id: Id("ana's of bo".to_owned()),
                ..registration("ana", &bo, 3)
            },
            binding: None,
            custody: None,
        }),
    );
    let reading = |at: &Seat| Read {
        reader: Reader {
            credential: Credential("ana".to_owned()),
            seat: at.clone(),
            capacity: None,
        },
        of: Thing::Hold(hold.id.clone()),
    };

    assert_eq!(
        converse::<Project>(&reading(&bo), &answers).0,
        Err(NotBuilt("a reader that does not hold the hold it reads"))
    );
    assert_eq!(
        converse::<Project>(&reading(&desk), &answers).0,
        Ok(Seen::Hold {
            tokens: vec![(principal("ana"), hold.token)],
            hold: Hold::Live(hold),
        })
    );
}

/// A principal reads its own registration of a seat once it has ended, as the seat it no longer
/// attends, and reads nothing else as that seat.
///
/// Scenario: ana's registration of `agent/ana` lapsed by its lease, so that she attends no seat;
/// she reads it by its id as `agent/ana`; then reads bo's ended registration of `agent/ana`, and a
/// live hold of the seat, the same way (§3.3, the same principal supersedes itself; §8.3).
///
/// Expected behavior:
/// - her own ended registration is seen whole, with no token;
/// - each other read stops as not built, as a reader that does not attend the seat it reads as.
#[test]
fn a_principal_reads_its_own_ended_registration_as_the_seat_it_no_longer_attends() {
    let ana = seat("agent", "ana");
    let ended = |who: &str, id: &str| {
        Hold::Ended(Ended {
            id: Id(id.to_owned()),
            holder: Holder::Principal(principal(who)),
            region: Region::Seat(ana.clone()),
            units: 1,
            generation: Generation(1),
            ended: Time(20),
            ending: Ending::Lapse(Lapse::Lease),
        })
    };
    let mut answers = world(&["ana"], "none", &[]);
    answers.put::<kind::Chain>((principal("ana"), ana.clone(), None), None);
    answers.put::<kind::Hold>(Id("ana's".to_owned()), Some(ended("ana", "ana's")));
    answers.put::<kind::Hold>(Id("bo's".to_owned()), Some(ended("bo", "bo's")));
    answers.put::<kind::Hold>(
        Id("live".to_owned()),
        Some(Hold::Live(registration("cy", &ana, 4))),
    );
    let reading = |id: &str| Read {
        reader: Reader {
            credential: Credential("ana".to_owned()),
            seat: ana.clone(),
            capacity: None,
        },
        of: Thing::Hold(Id(id.to_owned())),
    };

    assert_eq!(
        converse::<Project>(&reading("ana's"), &answers).0,
        Ok(Seen::Hold {
            hold: ended("ana", "ana's"),
            tokens: Vec::new(),
        })
    );
    for other in ["bo's", "live"] {
        assert_eq!(
            converse::<Project>(&reading(other), &answers).0,
            Err(NotBuilt(
                "a reader that does not attend the seat it reads as"
            )),
            "{other}"
        );
    }
}
