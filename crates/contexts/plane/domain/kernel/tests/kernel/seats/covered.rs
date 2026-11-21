// SPDX-License-Identifier: Apache-2.0
//! What a registration of a region holds up to (§2, §3.1, §3.3, rule 3): the seat it covers is
//! attended, a binding that seat holds shows its registrant's token, and its registrant reads it
//! as that seat.

use munus_kernel::project::{Project, Read, Reader, Seen, Thing};
use munus_kernel::seats::read;
use munus_kernel::shape::ask::kind;
use munus_kernel::shape::ledger::{Generation, Id, Revision, Time};
use munus_kernel::shape::parties::{Chain, Credential};
use munus_kernel::shape::seats::{Hold, Holder, Live, Region, Token};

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
        generation: Generation(1),
        token: Token {
            generation: Generation(1),
            revision: Some(Revision(5)),
        },
        began: Time(0),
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

/// A principal reads its registration of a region as a seat it covers.
///
/// Scenario: ana attends `agent/ana/desk` by her registration of the prefix `ana` of `agent`,
/// and reads that registration, by its id, as `agent/ana/desk` (§3.1, §8.3).
///
/// Expected behavior:
/// - she sees it whole, with her own token.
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
    let reading = Read {
        reader: Reader {
            credential: Credential("ana".to_owned()),
            seat: desk,
            capacity: None,
        },
        of: Thing::Hold(hold.id.clone()),
    };

    assert_eq!(
        converse::<Project>(&reading, &answers).0,
        Ok(Seen::Hold {
            tokens: vec![(principal("ana"), hold.token)],
            hold: Hold::Live(hold),
        })
    );
}
