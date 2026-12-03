// SPDX-License-Identifier: Apache-2.0
//! An act as its author made it (§7): the author a refusal of it is counted under, named by the
//! kernel.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Made, Stated, Taking};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::parties::{Author, Capacity, Credential};

use crate::parties::send_in;
use crate::talk::{declaration, made, name, principal, seat};

/// An act's author is named by the kernel, whether or not it is admitted: so a refusal is
/// counted under who acted (§8.1), and no caller chooses it.
///
/// Scenario: `cy` makes three acts: a send as `agent/cy` in the capacity of `team/x`; a take of
/// `agent/bo` as no seat; and a rule as no seat.
///
/// Expected behavior:
/// - the send's author is `cy` at `agent/cy` in that capacity, with no chain;
/// - the take's is `cy` at the seat it takes, `agent/bo`, in no capacity;
/// - the rule's is `cy` acting with no seat (`Author::Owner`), though `cy` does not own the scope.
#[test]
fn an_acts_author_is_its_principal_at_the_seat_it_names_or_takes_or_the_owner() {
    let sent = Made {
        credential: Credential("cy".to_owned()),
        seat: Some(seat("agent", "cy")),
        ..send_in(Capacity::Seat(seat("team", "x")))
    };
    let taken = made(
        "cy",
        None,
        "t",
        Stated::Take(Taking::Seat(Take {
            seat: seat("agent", "bo"),
            incarnation: None,
        })),
    );
    let ruled = made(
        "cy",
        None,
        "r",
        Stated::Rule(Rule::Role {
            name: name("agent"),
            declaration: declaration(),
        }),
    );

    assert_eq!(
        sent.author(&principal("cy")),
        Author::Principal {
            principal: principal("cy"),
            seat: seat("agent", "cy"),
            capacity: Some(Capacity::Seat(seat("team", "x"))),
            chain: Vec::new(),
        }
    );
    assert_eq!(
        taken.author(&principal("cy")),
        Author::Principal {
            principal: principal("cy"),
            seat: seat("agent", "bo"),
            capacity: None,
            chain: Vec::new(),
        }
    );
    assert_eq!(
        ruled.author(&principal("cy")),
        Author::Owner(principal("cy"))
    );
}
