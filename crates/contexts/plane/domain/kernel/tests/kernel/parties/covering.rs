// SPDX-License-Identifier: Apache-2.0
//! An act made as a seat that two registrations of its principal cover, the region of a prefix
//! and the seat itself: it brings both up to date, in the order of their takes, and is made as
//! that seat while either survives (§2; §3.1; §8.1, step 4).

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Stated, Taking};
use munus_kernel::seats::declare::Declaration;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ledger::{Id, Time};
use munus_kernel::shape::parties::Author;
use munus_kernel::shape::seats::{Eligible, Match, Places};

use crate::saying::acts::send;
use crate::saying::world::World;
use crate::talk::{declaration, live_hold, name, principal, seat};

/// Returns a take of the seat `role/point`.
fn seat_take(role: &str, point: &str) -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat: seat(role, point),
        incarnation: None,
    }))
}

/// Returns the owner's rule that declares `role` as `declared` states.
fn rule(role: &str, declared: Declaration) -> Stated {
    Stated::Rule(Rule::Role {
        name: name(role),
        declaration: declared,
    })
}

/// Returns a space where `desk`, a role whose seats are its keys, matched by prefix, of two places
/// and a term of 50, and `bench`, a role whose seats parties hold, of two places, are declared
/// beside `agent`; pi and um register `agent/pi` and `agent/um`; and um registers `first` at 0 and
/// `then` at 30, each a point of `desk`. With the ids of those two registrations.
fn registered(first: &str, then: &str) -> (World, Id, Id) {
    let mut world = World::new(&["pi", "um"], &[]);
    let two = Some(Places {
        lower: 1,
        upper: Some(2),
    });
    let desk = Declaration {
        places: two,
        term: Some(Time(50)),
        matching: Some(Match::Prefix),
        ..declaration()
    };
    let bench = Declaration {
        keys: Some(false),
        eligible: Some(Eligible::Any),
        places: two,
        ..Declaration::default()
    };
    world.must("owner", None, rule("desk", desk));
    world.must("owner", None, rule("bench", bench));
    let one = world.must("um", None, seat_take("desk", first));
    world.now = Time(30);
    let two = world.must("um", None, seat_take("desk", then));
    let held =
        |taken: &munus_kernel::shape::ask::Verdict| taken.facts.iter().find_map(live_hold).unwrap();
    (world, held(&one), held(&two))
}

/// Returns each act um makes as `desk/front/a`, by its name: a send of `x` to `agent/pi`, a take
/// of `bench/one` and a rule that declares `crew`.
fn acts() -> [(&'static str, Stated); 3] {
    [
        (
            "a send",
            Stated::Send(send(&seat("agent", "pi"), Vec::new())),
        ),
        ("a take of a seat", seat_take("bench", "one")),
        ("a rule", rule("crew", declaration())),
    ]
}

/// An act made as a seat that two registrations of its principal cover brings both up to date, in
/// the order of their takes, and is admitted as that seat while one survives, after the other's
/// end; once both have run out, it is refused `not_holder` after both ends.
///
/// Scenario: as `registered`, um registers the region `desk/front` and the seat `desk/front/a`, one
/// at 0 and the other at 30, in either order. At 60, the first run out at 50; or at 90, the second
/// at 80 too; um, as `desk/front/a`, sends `x` to `agent/pi`, takes `bench/one` or declares
/// `crew`, each on its own copy of the space (§2: a principal attends a seat by a registration of
/// it or of a region that covers it; §3.1; §8.1, step 4: its chain, in the order of the takes, then
/// the seat again).
///
/// Expected behavior:
/// - at 60 each is admitted, its entry written by um as `desk/front/a`, in no capacity, after the
///   plane's end of the first registration alone;
/// - at 90 each is refused `not_holder`, and both registrations have ended.
#[test]
fn an_act_brings_every_registration_that_covers_its_seat_and_is_made_while_one_survives() {
    let author = Author::Principal {
        principal: principal("um"),
        seat: seat("desk", "front/a"),
        capacity: None,
        chain: Vec::new(),
    };
    for (first, then) in [("front", "front/a"), ("front/a", "front")] {
        let (world, one, two) = registered(first, then);
        for (named, stated) in acts() {
            let mut at_sixty = world.clone();
            at_sixty.now = Time(60);
            let mut at_ninety = world.clone();
            at_ninety.now = Time(90);

            let admitted = at_sixty.act("um", Some(seat("desk", "front/a")), stated.clone());
            let refused = at_ninety.act("um", Some(seat("desk", "front/a")), stated);

            let (ended, written) = match admitted {
                Ok(Ok(verdict)) => (
                    (verdict.due.iter())
                        .flat_map(|entry| entry.effects.iter().map(|effect| effect.fact.clone()))
                        .collect(),
                    verdict.act.ok().map(|entry| entry.author),
                ),
                Ok(Err(_)) | Err(_) => (Vec::new(), None),
            };
            assert_eq!(ended, vec![one.clone()], "{named}, {first} first");
            assert_eq!(written, Some(author.clone()), "{named}, {first} first");
            let code = match refused {
                Ok(Err(refusal)) => Some(refusal.code.0),
                Ok(Ok(_)) | Err(_) => None,
            };
            assert_eq!(
                code.as_deref(),
                Some("not_holder"),
                "{named}, {first} first"
            );
            let live = |id: &Id| {
                at_ninety
                    .state
                    .facts
                    .get(id)
                    .is_some_and(|fact| live_hold(fact).is_some())
            };
            assert!(!live(&one) && !live(&two), "{named}, {first} first");
        }
    }
}
