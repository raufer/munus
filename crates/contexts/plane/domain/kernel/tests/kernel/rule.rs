// SPDX-License-Identifier: Apache-2.0
//! A `rule` that declares a role, by the scope's owner (§3.2, §8.1): its rounds, the role it
//! declares, its refusal, and each check it meets that is not built.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Made, Stated};
use munus_kernel::admit::Admit;
use munus_kernel::shape::ask::{Answers, NotBuilt, kind};
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Fact, Revision};
use munus_kernel::shape::parties::{Author, Capacity, Chain};
use munus_kernel::shape::seats::{Eligible, Lands, OnFull, Places, Role};

use crate::talk::{
    agent, at, converse, declaration, kinds, made, name, principal, refusal, refused_whole,
    registration, scope, seat, world,
};

/// `who`'s rule, under the id `r1`, that declares `agent`, as `seat`.
fn rule(who: &str, as_seat: Option<munus_kernel::shape::seats::Seat>) -> Made {
    made(
        who,
        as_seat,
        "r1",
        Stated::Rule(Rule::Role {
            name: name("agent"),
            declaration: declaration(),
        }),
    )
}

/// A world whose owner is `owner`, where `agent` is declared as `role`, ana attends no seat, and
/// the answers are read at revision 0.
fn ruling(role: Option<Role>) -> Answers {
    let mut world = world(&["owner", "ana"], "r1", &[seat("agent", "ana")]);
    world.put::<kind::Owner>(scope(), Some(principal("owner")));
    world.put::<kind::Role>(name("agent"), role);
    world.put::<kind::Revision>((), at(0));
    world.put::<kind::Chain>((principal("ana"), seat("agent", "ana"), None), None);
    world
}

/// The world `world`, where ana attends `agent/ana` by her registration of it.
fn attended(mut world: Answers) -> Answers {
    let ana = seat("agent", "ana");
    world.put::<kind::Chain>(
        (principal("ana"), ana.clone(), None),
        Some(Chain {
            registration: registration("ana", &ana, 1),
            binding: None,
            custody: None,
        }),
    );
    world
}

/// The owner's rule that declares a role is admitted in three rounds, names no fact, and
/// declares the role with its defaults.
///
/// Scenario: the scope's owner, acting with no seat (§1.1), declares `agent`, whose seats are
/// its keys, eligible to any principal, in a world where it is not yet declared and the
/// answers are read at revision 0.
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Owner`, `Role` and `Revision`;
/// - its entry is admitted at revision 1, by the owner with no seat, stating `agent`, and
///   names no fact;
/// - it declares `agent` by the owner: its seats its keys, any principal eligible, one
///   place, a take that lands at once and is refused where no place is free, and no lease,
///   term or delay (§3.2).
#[test]
fn the_owner_s_rule_declares_a_role_with_its_defaults_and_names_no_fact() {
    let (verdict, rounds) = converse::<Admit>(&rule("owner", None), &ruling(None));

    let verdict = verdict.unwrap();
    assert_eq!(
        kinds(&rounds),
        ["Principal", "Entry", "Owner Role Revision"]
    );
    let entry = verdict.act.clone().unwrap();
    assert_eq!(
        (
            entry.revision,
            entry.author,
            entry.declared.said,
            entry.effects
        ),
        (
            Revision(1),
            Author::Owner(principal("owner")),
            vec![Said::Name(name("agent"))],
            Vec::new()
        )
    );
    assert_eq!(
        verdict.facts,
        [Fact::Role(Role {
            name: name("agent"),
            declarer: principal("owner"),
            keys: true,
            eligible: Eligible::Any,
            carries: Vec::new(),
            places: Places {
                lower: 1,
                upper: Some(1),
            },
            on_full: OnFull::Refuse,
            lands: Lands::Take,
            lease: None,
            term: None,
            delay: None,
            cooloff: None,
        })]
    );
}

/// A rule made with no seat by a principal that is not the scope's owner is refused
/// `not_holder`.
///
/// Scenario: ana, who is not the owner, declares `agent` naming no seat (§2).
///
/// Expected behavior:
/// - it is refused `not_holder`, with no rule.
#[test]
fn a_rule_with_no_seat_by_a_principal_not_the_owner_is_refused_not_holder() {
    let (verdict, _) = converse::<Admit>(&rule("ana", None), &ruling(None));

    assert_eq!(refusal(&verdict.unwrap()), Some(("not_holder", None)));
}

/// A rule made as a seat its author does not attend is refused `not_holder`, before anything
/// else is read.
///
/// Scenario: ana declares `agent` as `agent/ana`, a seat she holds no live registration of
/// (§2; §8.1, step 3).
///
/// Expected behavior:
/// - it is refused `not_holder`, with no rule;
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Chain`, `Owner`, `Role` and
///   `Revision`.
#[test]
fn a_rule_made_as_a_seat_its_author_does_not_attend_is_refused_not_holder() {
    let (verdict, rounds) =
        converse::<Admit>(&rule("ana", Some(seat("agent", "ana"))), &ruling(None));

    assert_eq!(refusal(&verdict.unwrap()), Some(("not_holder", None)));
    assert_eq!(
        kinds(&rounds),
        ["Principal", "Entry", "Chain Owner Role Revision"]
    );
}

/// Each check that a rule meets and that is not built stops it as not built, and never
/// passes it.
///
/// Scenario: a table of a rule that declares `agent`, each with one thing changed: ana makes
/// it as her agent's seat, which she attends; the owner makes it in a capacity; or `agent` is
/// already declared. What varies is that thing.
///
/// Expected behavior:
/// - each stops as not built, at the check it changed, in the specification's words, and
///   gives no verdict.
#[test]
fn each_check_a_rule_meets_and_that_is_not_built_stops_it_and_never_passes_it() {
    let mut in_capacity = rule("owner", None);
    in_capacity.capacity = Some(Capacity::Seat(seat("review", "space")));
    let cases = [
        (
            rule("ana", Some(seat("agent", "ana"))),
            attended(ruling(None)),
            "a rule made by a party as a seat",
        ),
        (in_capacity, ruling(None), "an act in a capacity"),
        (
            rule("owner", None),
            ruling(Some(agent())),
            "a role declared again",
        ),
    ];

    for (act, world, why) in cases {
        let (decided, _) = converse::<Admit>(&act, &world);
        assert_eq!(decided.map(|_| ()), Err(NotBuilt(why)), "{why}");
    }
}

/// A refused rule's verdict carries nothing of its own.
///
/// Scenario: ana, who is not the owner, declares `agent` naming no seat, which admission
/// refuses, with nothing falling due on its way (§1.1, §2).
///
/// Expected behavior:
/// - the verdict is the refusal `not_holder` whole: no entry, and no fact, budget, measure,
///   head, receipt or signal.
#[test]
fn a_refused_rule_s_verdict_carries_nothing_of_its_own() {
    let (verdict, _) = converse::<Admit>(&rule("ana", None), &ruling(None));

    assert_eq!(verdict, Ok(refused_whole("not_holder", None)));
}
