// SPDX-License-Identifier: Apache-2.0
//! The round trip of each answer the kernel reads, over a table of its kinds.

use munus_kernel::shape::ask::kind;
use munus_kernel::shape::ledger::Id;
use munus_kernel::shape::seats::{Hold, Region};

use crate::laws::answer_round_trip;
use crate::talk::{agent, at, name, principal, registration, scope, seat};

/// Each answer the kernel reads goes into the table of answers and comes back as it was put,
/// under its own key alone, and a question fills a table only from a table that holds its answer.
///
/// Scenario: a table of one question of each of seven kinds, with its answer and another key of
/// its kind: the revision the answers are read at, the holds begun at the region of `agent/ana`
/// alone, whether ana is revoked in the space, the holds that cover `agent/ana`, the role
/// `agent`, the first id made of a hold, and the principal of a credential (§8.1). What varies is
/// the kind.
///
/// Expected behavior:
/// - each kind's round trip holds: the answer reads back under its key alone, and fills a table
///   from one that holds it, and only from one that does.
#[test]
fn each_answer_the_kernel_reads_comes_back_as_it_was_put_under_its_own_key_alone() {
    let ana = seat("agent", "ana");
    let held = vec![Hold::Live(registration("ana", &ana, 2))];
    let results = [
        (
            "Revision",
            answer_round_trip::<kind::Revision>(&(), &at(3), &()),
        ),
        (
            "Begun",
            answer_round_trip::<kind::Begun>(
                &Region::Seat(ana.clone()),
                &2,
                &Region::Seat(seat("agent", "bo")),
            ),
        ),
        (
            "Revoked",
            answer_round_trip::<kind::Revoked>(
                &(principal("ana"), scope()),
                &true,
                &(principal("bo"), scope()),
            ),
        ),
        (
            "Holders",
            answer_round_trip::<kind::Holders>(&ana, &held, &seat("agent", "bo")),
        ),
        (
            "Role",
            answer_round_trip::<kind::Role>(&name("agent"), &Some(agent()), &name("review")),
        ),
        (
            "Made",
            answer_round_trip::<kind::Made>(
                &(name("hold"), 1),
                &Id("hold-4".to_owned()),
                &(name("hold"), 2),
            ),
        ),
        (
            "Principal",
            answer_round_trip::<kind::Principal>(
                &munus_kernel::shape::parties::Credential("ana".to_owned()),
                &(
                    principal("ana"),
                    munus_kernel::shape::parties::Attributes::new(),
                ),
                &munus_kernel::shape::parties::Credential("bo".to_owned()),
            ),
        ),
    ];

    for (kind, result) in results {
        assert_eq!(result, Ok(()), "{kind}");
    }
}
