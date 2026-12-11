// SPDX-License-Identifier: Apache-2.0
//! The scope's built-in role, `owner`, whose seat is filled by appointment and never taken (§3.2,
//! §6.1): no role is declared under its name, by a `rule` whoever makes it or by the first
//! register in an empty charter; and a role of that name that a space already holds is neither
//! amended nor taken, while a hold of it stays until it ends.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Revoking, Stated, Taking};
use munus_kernel::seats::declare::{Declaration, OWNER};
use munus_kernel::seats::end::Revoke;
use munus_kernel::seats::read;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ledger::Fact;
use munus_kernel::shape::seats::{Ending, Hold, Lapse, Places, Role, Seat};

use crate::saying::acts::refusal;
use crate::saying::world::World;
use crate::talk::{agent, declaration, name, principal, registration, scope, seat};

/// The seat at which the scope's owner is served, `owner/work` (§4.5, §6.1).
fn owners() -> Seat {
    read::owner(&scope()).unwrap()
}

/// A take of `at` in its taker's own name, presenting no incarnation.
fn take(at: Seat) -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat: at,
        incarnation: None,
    }))
}

/// A `rule` that declares the role `owner` as `declared` says.
fn owner(declared: Declaration) -> Stated {
    Stated::Rule(Rule::Role {
        name: name(OWNER),
        declaration: declared,
    })
}

/// A principal's first `register` at the owner's seat, in an empty charter, is refused `built_in`
/// and declares and takes nothing, where the same register at an agent's seat declares its role.
///
/// Scenario: in a space whose charter is empty, ana registers `owner/work`, the seat at which what
/// is served to the scope's owner is served, in her own name; and, in another such space, she
/// registers `agent/ana` (§3.2, the first register; §6.1).
///
/// Expected behavior:
/// - the take of `owner/work` is refused `built_in`, under no rule and with no values;
/// - its space is as it was: no role, no hold and no entry;
/// - the take of `agent/ana` is admitted: it declares `agent` and begins ana's registration.
#[test]
fn a_first_register_at_the_owner_s_seat_is_refused_built_in_and_declares_and_takes_nothing() {
    let mut empty = World::default();
    let mut other = World::default();

    let at_owner = empty.act("ana", None, take(owners()));
    let at_agent = other.must("ana", None, take(seat("agent", "ana")));

    assert_eq!(at_owner, Ok(Err(refusal("built_in"))));
    assert_eq!(empty.state, World::default().state);
    let [Fact::Role(declared), Fact::Hold(Hold::Live(_))] = at_agent.facts.as_slice() else {
        panic!("no role and registration: {:?}", at_agent.facts);
    };
    assert_eq!(declared.name, name("agent"));
}

/// A `rule` that declares a role named `owner` is refused `built_in`, whoever makes it, and
/// declares nothing.
///
/// Scenario: in a space whose owner declared `agent` and where ana registered `agent/ana`, the
/// owner, acting with no seat, and ana, as `agent/ana`, each declare a role named `owner` whose
/// seats are its keys, any principal eligible (§3.2, §6.1).
///
/// Expected behavior:
/// - each is refused `built_in`, under no rule and with no values;
/// - the space is as it was: no role named `owner`, and no entry of either.
#[test]
fn a_rule_that_declares_a_role_named_owner_is_refused_built_in_whoever_makes_it() {
    let mut world = World::new(&["ana"], &[]);
    let before = world.state.clone();

    let by_owner = world.act("owner", None, owner(declaration()));
    let by_ana = world.act("ana", Some(seat("agent", "ana")), owner(declaration()));

    for came in [by_owner, by_ana] {
        assert_eq!(came, Ok(Err(refusal("built_in"))));
    }
    assert_eq!(world.state, before);
}

/// A role named `owner` that a space already holds is taken and amended by nobody, and a hold of
/// it stays until it ends, as the owner's revoke ends it.
///
/// Scenario: in a space whose owner declared `agent` and where ana and bo registered their agents'
/// seats, the state also holds, as no act now puts it, a role named `owner` declared by bo, its
/// seats its keys, any principal eligible, of two places, and bo's live registration of
/// `owner/work`. ana registers `owner/work`; the owner with no seat, bo as `agent/bo` and ana as
/// `agent/ana` each declare `owner` again with three places; then the owner revokes bo's
/// registration (§3.2, §3.3, §6.1).
///
/// Expected behavior:
/// - ana's take is refused `built_in`, though a place is free, and so is each declaration, ana's
///   too, though she is neither the role's declarer nor the owner, each under no rule and with no
///   values;
/// - the space is as it was: the role as bo declared it, bo's registration live, and no entry;
/// - the owner's revoke is admitted, and ends bo's registration by a revoke.
#[test]
fn a_role_named_owner_a_space_already_holds_is_taken_and_amended_by_nobody() {
    let mut world = World::new(&["ana", "bo"], &[]);
    let earlier = Role {
        name: name(OWNER),
        declarer: principal("bo"),
        places: Places {
            lower: 1,
            upper: Some(2),
        },
        ..agent()
    };
    let held = registration("bo", &owners(), 1);
    world.state.roles.insert(name(OWNER), earlier);
    let live = Fact::Hold(Hold::Live(held.clone()));
    world.state.facts.insert(held.id.clone(), live);
    let before = world.state.clone();
    let three = Declaration {
        places: Some(Places {
            lower: 1,
            upper: Some(3),
        }),
        ..declaration()
    };

    let taken = world.act("ana", None, take(owners()));
    let by_owner = world.act("owner", None, owner(three.clone()));
    let by_bo = world.act("bo", Some(seat("agent", "bo")), owner(three.clone()));
    let by_ana = world.act("ana", Some(seat("agent", "ana")), owner(three));
    let after = world.state.clone();
    let revoke = Revoke {
        hold: held.id.clone(),
        ground: name("policy"),
    };
    let revoked = world.must("owner", None, Stated::Revoke(Revoking::Hold(revoke)));

    for came in [taken, by_owner, by_bo, by_ana] {
        assert_eq!(came, Ok(Err(refusal("built_in"))));
    }
    assert_eq!(after, before);
    let [Fact::Hold(Hold::Ended(ended))] = revoked.facts.as_slice() else {
        panic!("no hold ended: {:?}", revoked.facts);
    };
    assert_eq!(
        (&ended.id, &ended.ending),
        (&held.id, &Ending::Lapse(Lapse::Revoke))
    );
}
