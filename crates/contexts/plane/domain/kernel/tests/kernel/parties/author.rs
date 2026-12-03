// SPDX-License-Identifier: Apache-2.0
//! An act as its author made it (§7): the author a refusal of it is counted under, named by the
//! kernel, which the act's own entry records where it is admitted.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Made, Stated, Taking};
use munus_kernel::admit::Admit;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::parties::{Author, Capacity, Credential};

use crate::parties::send_in;
use crate::send::send;
use crate::take::{take, taking};
use crate::talk::{agent, converse, declaration, line, made, name, principal, seat, sending};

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

/// An admitted act's own entry records the author the kernel names for it: a take made as no
/// seat records its taker at the seat it takes, and an act made as a seat its taker at that seat.
///
/// Scenario: ana takes the free seat `agent/ana` as no seat; and ana, attending `agent/ana`,
/// sends `x` to `agent/bo` as that seat, in no capacity (§1.1, §3.3).
///
/// Expected behavior:
/// - each is admitted;
/// - the author of each one's own entry is the author `Made::author` names for ana.
#[test]
fn an_admitted_acts_own_entry_records_the_author_the_kernel_names() {
    let taken = take();
    let sent = send();

    let (took, _) = converse::<Admit>(&taken, &taking(Some(agent()), Vec::new(), 0));
    let (said, _) = converse::<Admit>(&sent, &sending(vec![line("repeats")], 0));

    let recorded = |verdict: Result<_, _>| -> Option<Author> {
        let verdict: munus_kernel::shape::ask::Verdict = verdict.ok()?;
        verdict.act.ok().map(|entry| entry.author)
    };
    assert_eq!(
        (recorded(took), recorded(said)),
        (
            Some(taken.author(&principal("ana"))),
            Some(sent.author(&principal("ana")))
        )
    );
}
