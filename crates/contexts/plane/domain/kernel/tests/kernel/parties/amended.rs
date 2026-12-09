// SPDX-License-Identifier: Apache-2.0
//! An act made as a seat whose role was amended, since its principal registered the seat, to one
//! whose seats parties hold: a change to a role revokes nobody (§3.3), so its principal still
//! attends the seat, and the model writes the act in that seat's capacity with no seat (§1.1, §2),
//! which no author here can say, so each such act stops as not built where it is admitted; a
//! refused one is answered as before, and at a role never amended, or amended back, each is
//! decided as before.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Releasing, Stated, Taking};
use munus_kernel::seats::declare::Declaration;
use munus_kernel::seats::end::Release;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::ledger::{Id, Time};
use munus_kernel::shape::parties::Author;
use munus_kernel::shape::seats::{Eligible, Places};

use crate::saying::acts::{one, send};
use crate::saying::world::{Came, World};
use crate::talk::{declaration, live_hold, name, principal, seat};

/// The words of the stop of an act made as a seat whose role's seats are no longer its keys.
const UNKEYED: &str = "an act made as a seat whose role's seats are no longer its keys, which the \
                       model writes in that seat's capacity, with no seat (§1.1, §2)";

/// Returns a take of the seat `role/point`.
fn seat_take(role: &str, point: &str) -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat: seat(role, point),
        incarnation: None,
    }))
}

/// Returns the owner's rule that declares `role`, or amends it, as `declared` states.
fn rule(role: &str, declared: Declaration) -> Stated {
    Stated::Rule(Rule::Role {
        name: name(role),
        declaration: declared,
    })
}

/// Returns a space where `desk`, a role whose seats are its keys, and `bench`, a role whose seats
/// parties hold, each of two places and any principal eligible, are declared beside `agent`; pi and
/// um register `agent/pi` and `agent/um`; um registers `desk/front`; pi sends `x` to `desk/front`,
/// opening `task-1`; and the owner amends `desk` once for each of `amended`, to a role whose seats
/// are its keys or are not, as each says. With the id of um's registration of `desk/front`.
fn registered(amended: &[bool]) -> (World, Id) {
    let mut world = World::new(&["pi", "um"], &[]);
    let two = Some(Places {
        lower: 1,
        upper: Some(2),
    });
    let desk = Declaration {
        places: two,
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
    let taken = world.must("um", None, seat_take("desk", "front"));
    let registration = taken.facts.iter().find_map(live_hold).unwrap();
    let sent = Stated::Send(send(&seat("desk", "front"), Vec::new()));
    world.must("pi", Some(seat("agent", "pi")), sent);
    for keys in amended {
        let amendment = Declaration {
            keys: Some(*keys),
            ..Declaration::default()
        };
        world.must("owner", None, rule("desk", amendment));
    }
    (world, registration)
}

/// Returns what each act um makes as `desk/front` came to, each on its own copy of `world`: a
/// release of `registration`, a send of `x` to `agent/pi`, a take of `bench/one`, a take of
/// `task-1`, and a rule that declares `crew`; each with its name.
fn as_front(world: &World, registration: &Id) -> Vec<(&'static str, Came)> {
    let release = Stated::Release(Releasing::Hold(Release {
        hold: registration.clone(),
    }));
    let acts = [
        ("a release", release),
        (
            "a send",
            Stated::Send(send(&seat("agent", "pi"), Vec::new())),
        ),
        ("a take of a seat", seat_take("bench", "one")),
        ("a take of a task", Stated::Take(Taking::Task(one()))),
        ("a rule", rule("crew", declaration())),
    ];
    acts.into_iter()
        .map(|(named, stated)| {
            let mut apart = world.clone();
            (named, apart.act("um", Some(seat("desk", "front")), stated))
        })
        .collect()
}

/// An act made as a seat whose role was amended to one whose seats parties hold stops as not
/// built, at every act that writes its author as that seat: a release, a send, a take of a seat,
/// an act on a task and an act that its owner may make in no seat.
///
/// Scenario: as `registered`, `desk` amended to a role whose seats parties hold. um, as
/// `desk/front`, releases her registration of it, sends `x` to `agent/pi`, takes `bench/one`,
/// takes `task-1`, or declares `crew`, each on its own copy of the space (§1.1; §2: the seat acted
/// as, always an agent's; §3.3: a change to a role revokes nobody).
///
/// Expected behavior:
/// - each stops as not built, in words that name an act made as a seat whose role's seats are no
///   longer its keys, which the model writes in that seat's capacity with no seat.
#[test]
fn an_act_made_as_a_seat_whose_role_no_longer_has_keys_stops_as_not_built() {
    let (world, registration) = registered(&[false]);

    let came = as_front(&world, &registration);

    for (named, came) in came {
        assert_eq!(came.map(|_| ()), Err(NotBuilt(UNKEYED)), "{named}");
    }
}

/// The stop is the amendment's alone: an act made as a seat whose role's seats are its keys, never
/// amended or amended back, is decided as before, and its entry's author is its principal at that
/// seat, in no capacity.
///
/// Scenario: as `registered`, `desk` never amended, or amended to a role whose seats parties hold
/// and back. um, as `desk/front`, makes each act of the test before, each on its own copy of the
/// space (§1.1; §2; §3.3).
///
/// Expected behavior:
/// - each is admitted;
/// - its entry's author is um at `desk/front`, in no capacity, with no chain.
#[test]
fn an_act_made_as_a_seat_whose_role_has_keys_is_decided_as_before() {
    let author = Author::Principal {
        principal: principal("um"),
        seat: seat("desk", "front"),
        capacity: None,
        chain: Vec::new(),
    };
    for amended in [&[][..], &[false, true][..]] {
        let (world, registration) = registered(amended);

        let came = as_front(&world, &registration);

        for (named, came) in came {
            let written = match came {
                Ok(Ok(verdict)) => verdict.act.ok().map(|entry| entry.author),
                Ok(Err(_)) | Err(_) => None,
            };
            assert_eq!(written, Some(author.clone()), "{named}, {amended:?}");
        }
    }
}

/// Returns a space as `registered` makes it, `desk` amended once to a role whose seats parties
/// hold, where `desk` holds for a term of 50 and `bench` has one place, which pi takes as
/// `agent/pi` before um registers `desk/front`. With the id of um's registration.
fn refusing() -> (World, Id) {
    let mut world = World::new(&["pi", "um"], &[]);
    let desk = Declaration {
        places: Some(Places {
            lower: 1,
            upper: Some(2),
        }),
        term: Some(Time(50)),
        ..declaration()
    };
    let bench = Declaration {
        keys: Some(false),
        eligible: Some(Eligible::Any),
        places: Some(Places {
            lower: 1,
            upper: Some(1),
        }),
        ..Declaration::default()
    };
    world.must("owner", None, rule("desk", desk));
    world.must("owner", None, rule("bench", bench));
    world.must("pi", Some(seat("agent", "pi")), seat_take("bench", "one"));
    let taken = world.must("um", None, seat_take("desk", "front"));
    let registration = taken.facts.iter().find_map(live_hold).unwrap();
    let amendment = Declaration {
        keys: Some(false),
        ..Declaration::default()
    };
    world.must("owner", None, rule("desk", amendment));
    (world, registration)
}

/// A refused act made as such a seat is answered as any refusal is, in §8.1's order, and does not
/// stop: an act stops only where it would be admitted, its entry written as that seat.
///
/// Scenario: as `refusing`. um, as `desk/front`, takes `bench/one` at 0, whose one place pi holds;
/// or at 60, her registration run out at 50, she sends `x` to `agent/pi` or takes `bench/one`,
/// each on its own copy of the space (§3.3: a change to a role revokes nobody; §8.1: step 4, then
/// the seat again, then a take's `full`; §1.1: a refused act makes no entry, and the ends of its
/// author's own facts stay).
///
/// Expected behavior:
/// - at 0 the take is refused `full`, and um's registration stands;
/// - at 60 each is refused `not_holder`, and um's registration has ended.
#[test]
fn a_refused_act_made_as_a_seat_whose_role_no_longer_has_keys_is_answered_as_before() {
    let (world, registration) = refusing();
    let send_x = Stated::Send(send(&seat("agent", "pi"), Vec::new()));
    let cases = [
        (0, seat_take("bench", "one"), "full", true),
        (60, send_x, "not_holder", false),
        (60, seat_take("bench", "one"), "not_holder", false),
    ];

    for (now, stated, code, stands) in cases {
        let mut apart = world.clone();
        apart.now = Time(now);
        let came = apart.act("um", Some(seat("desk", "front")), stated);

        let refused = match came {
            Ok(Err(refusal)) => Some(refusal.code.0),
            Ok(Ok(_)) | Err(_) => None,
        };
        assert_eq!(refused.as_deref(), Some(code), "{code} at {now}");
        let live = apart
            .state
            .facts
            .get(&registration)
            .is_some_and(|fact| live_hold(fact).is_some());
        assert_eq!(live, stands, "{code} at {now}");
    }
}
