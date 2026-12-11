// SPDX-License-Identifier: Apache-2.0
//! The scope's built-in role, `owner`, whose seat is filled by appointment and never taken (§3.2,
//! §6.1): no role is declared under its name, by a `rule` whoever makes it or by the first
//! register in an empty charter; and a role of that name that a space already holds is neither
//! amended, offered nor taken, while a hold of it stays until it ends. Each refusal comes once
//! what fell due on its author's own facts is recorded (§8.1, step 4).

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Assigned, Revoking, Stated, Taking};
use munus_kernel::seats::declare::{Declaration, OWNER};
use munus_kernel::seats::end::Revoke;
use munus_kernel::seats::offer::Assign;
use munus_kernel::seats::read;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ledger::{Fact, Id, Time};
use munus_kernel::shape::seats::{Ending, Hold, Lapse, Match, Places, Role, Seat};

use crate::saying::acts::refusal;
use crate::saying::world::World;
use crate::saying::world::facts::as_hold;
use crate::talk::{agent, declaration, live_hold, name, principal, registration, scope, seat};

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

/// A space at 60 whose owner declared `agent` and `desk`, a role whose seats are its keys, matched
/// by prefix, of two places and a term of 50; where ana and um registered their agents' seats, and
/// um registered `desk/front` at 0 and `desk/front/a` at 30; and whose state also holds, as no act
/// now puts it, a role named `owner` declared by ana, of a term of 50, and ana's registration of
/// `owner/work` begun at 0. With the ids of um's first registration of `desk`, his second, and
/// ana's of `owner/work`: the first and the last have run out at 50.
fn run_out() -> (World, [Id; 3]) {
    let mut world = World::new(&["ana", "um"], &[]);
    let desk = Declaration {
        places: Some(Places {
            lower: 1,
            upper: Some(2),
        }),
        term: Some(Time(50)),
        matching: Some(Match::Prefix),
        ..declaration()
    };
    world.must(
        "owner",
        None,
        Stated::Rule(Rule::Role {
            name: name("desk"),
            declaration: desk,
        }),
    );
    let first = world.must("um", None, take(seat("desk", "front")));
    world.now = Time(30);
    let second = world.must("um", None, take(seat("desk", "front/a")));
    let earlier = Role {
        name: name(OWNER),
        declarer: principal("ana"),
        term: Some(Time(50)),
        ..agent()
    };
    world.state.roles.insert(name(OWNER), earlier);
    let held = registration("ana", &owners(), 1);
    let live = Fact::Hold(Hold::Live(held.clone()));
    world.state.facts.insert(held.id.clone(), live);
    world.now = Time(60);
    let id = |verdict: &munus_kernel::shape::ask::Verdict| {
        verdict.facts.iter().find_map(live_hold).unwrap()
    };
    (world, [id(&first), id(&second), held.id])
}

/// How the hold `id` ended in `world`, or none while it is live or is no hold.
fn ending(world: &World, id: &Id) -> Option<Ending> {
    match world.state.facts.get(id).and_then(as_hold) {
        Some(Hold::Ended(ended)) => Some(ended.ending.clone()),
        Some(Hold::Live(_)) | None => None,
    }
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

/// A take of a seat of a role named `owner` that a space already holds records first what fell
/// due on the taker's own hold of the place, and is then refused `built_in`.
///
/// Scenario: as `run_out`, at 60 ana registers `owner/work` again, in her own name, where her
/// registration of it ran out at 50 by its term (§3.2, §6.1; §8.1, step 4: the holds of the place
/// held as exactly what the take is made as, recorded first; "Whose before what").
///
/// Expected behavior:
/// - the take is refused `built_in`, under no rule and with no values;
/// - ana's registration of `owner/work` has ended by its term, recorded with the refusal;
/// - um's registrations, which the take does not name, are as they were: live.
#[test]
fn a_take_of_a_held_owner_role_records_what_fell_due_on_the_taker_s_hold_before_it_is_refused() {
    let (mut world, [first, second, ana]) = run_out();

    let taken = world.act("ana", None, take(owners()));

    assert_eq!(taken, Ok(Err(refusal("built_in"))));
    assert_eq!(ending(&world, &ana), Some(Ending::Lapse(Lapse::Term)));
    assert_eq!(
        (ending(&world, &first), ending(&world, &second)),
        (None, None)
    );
}

/// A `rule` that declares `owner` records first what fell due on its author's registrations, and
/// is then refused `built_in`, whether the role stands or not.
///
/// Scenario: as `run_out`, at 60, when um's registration of `desk/front` ran out at 50 and of
/// `desk/front/a` has not, um declares `owner` as `desk/front/a`, in that space and in a copy of it
/// that holds no role named `owner` (§3.2, §6.1; §8.1, step 4: the author's own chain, then step 5).
///
/// Expected behavior:
/// - each is refused `built_in`, under no rule and with no values;
/// - in each, um's registration of `desk/front` has ended by its term, recorded with the refusal,
///   and his registration of `desk/front/a` is live.
#[test]
fn a_rule_that_declares_owner_records_what_fell_due_on_its_author_s_chain_before_it_is_refused() {
    let (standing, [first, second, _]) = run_out();
    let mut none = standing.clone();
    none.state.roles.remove(&name(OWNER));

    for (named, mut world) in [("standing", standing), ("none", none)] {
        let declared = world.act("um", Some(seat("desk", "front/a")), owner(declaration()));

        assert_eq!(declared, Ok(Err(refusal("built_in"))), "{named}");
        assert_eq!(
            (ending(&world, &first), ending(&world, &second)),
            (Some(Ending::Lapse(Lapse::Term)), None),
            "{named}"
        );
    }
}

/// An `assign` of a seat of a role named `owner` that a space already holds is refused `built_in`,
/// as a take of it is, once what fell due on its author's registrations is recorded and before
/// its power is judged, and it keeps no offer.
///
/// Scenario: as `run_out`, at 60 the owner, with no seat, offers `owner/work` to cy by `assign`;
/// and um, as `desk/front/a`, neither the role's declarer nor the owner, does the same, when his
/// registration of `desk/front` ran out at 50 (§3.3, rule 1; §6.1; §8.1, steps 4 and 5).
///
/// Expected behavior:
/// - each is refused `built_in`, under no rule and with no values, um's though he has no power;
/// - um's registration of `desk/front` has ended by its term, recorded with his refusal;
/// - no offer stands.
#[test]
fn an_assign_of_a_held_owner_role_s_seat_is_refused_built_in_after_what_fell_due_and_before_power()
{
    let (mut world, [first, _, _]) = run_out();
    let offered = || {
        Stated::Assign(Assigned::Seat(Assign {
            seat: owners(),
            to: principal("cy"),
        }))
    };

    let by_owner = world.act("owner", None, offered());
    let by_um = world.act("um", Some(seat("desk", "front/a")), offered());

    for came in [by_owner, by_um] {
        assert_eq!(came, Ok(Err(refusal("built_in"))));
    }
    assert_eq!(ending(&world, &first), Some(Ending::Lapse(Lapse::Term)));
    assert!(world.state.offers.is_empty(), "{:?}", world.state.offers);
}
