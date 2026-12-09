// SPDX-License-Identifier: Apache-2.0
//! What falls due on a take's way on the chain at the seat it is made as and on the holds of the
//! place it would take, brought up to date together, in the order of the takes that began them,
//! until none is left (§8.1, step 4; §8.2); refused, the take keeps what fell due on its own holds
//! alone (§8.1, "Whose before what").

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Stated, Taking};
use munus_kernel::seats::declare::Declaration;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Effect, Id, Outcome, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::seats::{Breaks, Eligible, Lease, Places};

use crate::saying::world::World;
use crate::talk::{declaration, live_hold, name, seat};

/// How `desk` holds: for a term of 100, or under a lease of no silence that presence breaks.
#[derive(Clone, Copy, Debug)]
enum Desk {
    /// For a term of 100.
    Term,
    /// Under a lease of no silence that presence breaks.
    Presence,
}

/// Whose the first hold of `desk/front` is: qu's, as `bot/q`, or ra's, as `agent/ra`.
#[derive(Clone, Copy, Debug)]
enum Whose {
    /// qu's, as `bot/q`.
    Qu,
    /// ra's, as `agent/ra`.
    Ra,
}

/// Returns a take of the seat `role/point`.
fn seat_take(role: &str, point: &str) -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat: seat(role, point),
        incarnation: None,
    }))
}

/// Returns a space where `bot`, a role whose seats are its keys, holds for a term of 50, and
/// `desk`, a role whose seats parties hold, as `desk` says, each of two places, any principal
/// eligible; qu and ra register `agent/qu` and `agent/ra`; at 0 qu takes `bot/q`, and the first
/// hold of `desk/front` is taken, as `whose` says; at 60 qu takes `bot/q` again, until 110; and the
/// clock is at 115. With the ids of qu's second registration and of that binding.
fn bound(desk: Desk, whose: Whose) -> (World, Id, Id) {
    let mut world = World::default();
    let two = Some(Places {
        lower: 1,
        upper: Some(2),
    });
    let bot = Declaration {
        places: two,
        term: Some(Time(50)),
        ..declaration()
    };
    let lease = Lease {
        silence: Time(0),
        breaks: Breaks::Presence,
    };
    let (term, lease) = match desk {
        Desk::Term => (Some(Time(100)), None),
        Desk::Presence => (None, Some(lease)),
    };
    let held = Declaration {
        keys: Some(false),
        eligible: Some(Eligible::Any),
        places: two,
        term,
        lease,
        keepalive: Some(false),
        ..Declaration::default()
    };
    for (named, declared) in [("agent", declaration()), ("bot", bot), ("desk", held)] {
        let rule = Rule::Role {
            name: name(named),
            declaration: declared,
        };
        world.must("owner", None, Stated::Rule(rule));
    }
    for who in ["qu", "ra"] {
        world.must(who, None, seat_take("agent", who));
    }
    world.must("qu", None, seat_take("bot", "q"));
    let (who, by) = match whose {
        Whose::Qu => ("qu", seat("bot", "q")),
        Whose::Ra => ("ra", seat("agent", "ra")),
    };
    let bound = world.must(who, Some(by), seat_take("desk", "front"));
    let binding = bound.facts.iter().find_map(live_hold).unwrap();
    world.now = Time(60);
    let again = world.must("qu", None, seat_take("bot", "q"));
    let registration = again.facts.iter().find_map(live_hold).unwrap();
    world.now = Time(115);
    (world, registration, binding)
}

/// A take records the ends of its chain and of the holds of its place in one step, in the order
/// of the takes that began them, until none is left: a binding of the place taken before the
/// taker's registration ends first where it ran out first, and after it where the registration's
/// end lapses it; refused, the take keeps the end of its own registration and binding alone.
///
/// Scenario: as `bound`, `desk` holding for a term of 100 or under a lease presence breaks, and
/// the first hold of `desk/front` qu's or ra's. At 115, as `bot/q`, qu takes `desk/front`, his
/// registration run out at 110 (§3.2; §8.1, step 4: the author's own chain and every hold that
/// covers the place, the ends in the order of the takes, until none is left; "Whose before
/// what").
///
/// Expected behavior:
/// - each is refused `not_holder`;
/// - qu's binding under a term: the take records the binding's end, `expired` due at 100, then
///   the registration's, `expired` due at 110;
/// - qu's binding under a lease presence breaks: the registration's end, `expired` due at 110,
///   then the binding's, `lapsed` due at 115;
/// - ra's binding, under either: the registration's end alone, `expired` due at 110.
#[test]
fn a_take_brings_its_chain_and_its_place_together_in_the_order_of_their_takes() {
    let end = |id: &Id, word: &str, due: u64| {
        (
            Act::Reaction(Reaction::End),
            vec![Said::Name(name(word))],
            Outcome::Applied { due: Time(due) },
            vec![Effect::from(id.clone())],
        )
    };
    for (desk, whose) in [
        (Desk::Term, Whose::Qu),
        (Desk::Presence, Whose::Qu),
        (Desk::Term, Whose::Ra),
        (Desk::Presence, Whose::Ra),
    ] {
        let (mut world, registration, binding) = bound(desk, whose);
        let before = world.state.entries.len();

        let came = world.act("qu", Some(seat("bot", "q")), seat_take("desk", "front"));

        let code = came.map(|came| came.err().map(|refusal| refusal.code));
        let recorded: Vec<_> = world.state.entries[before..]
            .iter()
            .map(|entry| {
                (
                    entry.act,
                    entry.declared.said.clone(),
                    entry.outcome,
                    entry.effects.clone(),
                )
            })
            .collect();
        let expected = match (desk, whose) {
            (Desk::Term, Whose::Qu) => vec![
                end(&binding, "expired", 100),
                end(&registration, "expired", 110),
            ],
            (Desk::Presence, Whose::Qu) => vec![
                end(&registration, "expired", 110),
                end(&binding, "lapsed", 115),
            ],
            (Desk::Term | Desk::Presence, Whose::Ra) => vec![end(&registration, "expired", 110)],
        };
        assert_eq!(
            (code, recorded),
            (Ok(Some(name("not_holder"))), expected),
            "{desk:?}, {whose:?}"
        );
    }
}
