// SPDX-License-Identifier: Apache-2.0
//! The kept form of each key, held to a literal, so that a change of the form is seen as one.

use kernel::shape::ledger::{Digest, Generation, Grouped, Id, Name, Signal, Space};
use kernel::shape::parties::{Author, Capacity, Party, Plane, Principal, Selection};
use kernel::shape::rules::{Compartment, Enactment, Installation, Scope};
use kernel::shape::seats::{Region, Seat};
use store::Error;

use super::{author, group, natural, number, party, region, rule, seat, signal, space};

/// Returns the space of the given name.
fn named(name: &str) -> Space {
    Space(Name(name.to_owned()))
}

/// Returns the seat of a role at a point, in space `a`.
fn at(role: &str, point: &str) -> Seat {
    Seat {
        space: named("a"),
        role: Name(role.to_owned()),
        point: Name(point.to_owned()),
    }
}

/// Returns the principal `p` acting as the seat given, in the capacity and under the chain
/// given.
fn principal(seat: Seat, capacity: Option<Capacity>, chain: Vec<Generation>) -> Author {
    Author::Principal {
        principal: Principal(Name("p".to_owned())),
        seat,
        capacity,
        chain,
    }
}

/// A space and a seat are kept as these literals.
///
/// Scenario: the space `a`, and the seat of the role `agent` at the point `x/é` in it, whose
/// last character takes two bytes.
///
/// Expected behavior:
/// - the space is kept as its name, `a`;
/// - the seat is kept as `1:a5:agent4:x/é`: each text by its length in bytes.
#[test]
fn a_space_and_a_seat_are_kept_as_these_literals() {
    let a = named("a");

    let kept = (space(&a), seat(&at("agent", "x/é")));

    assert_eq!(kept, ("a", "1:a5:agent4:x/é".to_owned()));
}

/// An author is kept as the principal and its seat, whatever its capacity and chain, or the
/// plane.
///
/// Scenario: the principal `p` at the seat of `agent` at `p`, with no capacity and no chain; the
/// same in the capacity of another seat under a chain of one hold (§9, clause 3); and the plane.
///
/// Expected behavior:
/// - the first two are both kept as `principal(1:p1:a5:agent1:p)`;
/// - the plane is kept as `plane()`.
#[test]
fn an_author_is_kept_as_the_principal_and_its_seat_whatever_its_capacity_and_chain_or_the_plane() {
    let plain = principal(at("agent", "p"), None, Vec::new());
    let held = principal(
        at("agent", "p"),
        Some(Capacity::Seat(at("lock", "x"))),
        vec![Generation(3)],
    );

    let kept = [author(&plain), author(&held), author(&Author::Plane(Plane))];

    assert_eq!(
        kept,
        [
            "principal(1:p1:a5:agent1:p)",
            "principal(1:p1:a5:agent1:p)",
            "plane()"
        ]
    );
}

/// The scope's owner is kept as its principal, apart from the same principal at a seat.
///
/// Scenario: the principal `p` as the scope's owner, and `p` at the seat of `agent` at `p`.
///
/// Expected behavior:
/// - the owner is kept as `owner(1:p)`, and the principal at the seat as
///   `principal(1:p1:a5:agent1:p)`: two authors, kept apart.
#[test]
fn the_scope_s_owner_is_kept_as_its_principal_apart_from_the_same_principal_at_a_seat() {
    let owner = Author::Owner(Principal(Name("p".to_owned())));
    let at_seat = principal(at("agent", "p"), None, Vec::new());

    let kept = [author(&owner), author(&at_seat)];

    assert_eq!(kept, ["owner(1:p)", "principal(1:p1:a5:agent1:p)"]);
}

/// Each member of a party is kept as its literal.
///
/// Scenario: a party of each member: a seat; a selection of two seats with its digest; a scope
/// of each of its four members, the installation, a space, a compartment and an enactment; and
/// the plane.
///
/// Expected behavior:
/// - each is kept as the literal beside it, its member's word with its fields in brackets.
#[test]
fn each_member_of_a_party_is_kept_as_its_literal() {
    let parties = [
        Party::Seat(at("agent", "x")),
        Party::Selection(Selection {
            seats: vec![at("agent", "x"), at("agent", "y")],
            digest: Digest("d1".to_owned()),
        }),
        Party::Scope(Scope::Installation(Installation(Name("i".to_owned())))),
        Party::Scope(Scope::Space(named("a"))),
        Party::Scope(Scope::Compartment(Compartment {
            space: named("a"),
            name: Name("c".to_owned()),
        })),
        Party::Scope(Scope::Enactment(Enactment {
            space: named("a"),
            protocol: Name("review".to_owned()),
            key: Name("k".to_owned()),
        })),
        Party::Plane(Plane),
    ];

    let kept = parties.each_ref().map(party);

    assert_eq!(
        kept,
        [
            "seat(1:a5:agent1:x)",
            "selection(2*1:a5:agent1:x1:a5:agent1:y2:d1)",
            "scope(installation(1:i))",
            "scope(space(1:a))",
            "scope(compartment(1:a1:c))",
            "scope(enactment(1:a6:review1:k))",
            "plane()"
        ]
    );
}

/// A measure's group is kept as its count and its values in their order.
///
/// Scenario: the values a measure is grouped by, in the kernel's terms (§1.4, §6.7): a group of
/// a seat and a content's digest, the same two in the other order, a group of what a message is
/// about and of none, and a group of no value.
///
/// Expected behavior:
/// - the first is `2*party(seat(1:a5:agent1:x))digest(1:d)`, the second the same values the
///   other way round;
/// - the third is `2*about(1:t)about()`;
/// - the group of no value is `0*`.
#[test]
fn a_measure_s_group_is_kept_as_its_count_and_its_values_in_their_order() {
    let x = Grouped::Party(Party::Seat(at("agent", "x")));
    let d = Grouped::Digest(Digest("d".to_owned()));
    let about = [
        Grouped::About(Some(Id("t".to_owned()))),
        Grouped::About(None),
    ];

    let kept = [
        group(&[x.clone(), d.clone()]),
        group(&[d, x]),
        group(&about),
        group(&[]),
    ];

    assert_eq!(
        kept,
        [
            "2*party(seat(1:a5:agent1:x))digest(1:d)",
            "2*digest(1:d)party(seat(1:a5:agent1:x))",
            "2*about(1:t)about()",
            "0*"
        ]
    );
}

/// A number past what SQLite's integer holds is too large, and one below zero does not read back.
///
/// Scenario: the largest number SQLite's integer holds, 2^63 - 1, and the one after it, kept;
/// and 7 and -1, read back.
///
/// Expected behavior:
/// - the largest is kept as itself, and the one after answers `too_large`;
/// - 7 reads back as 7, and -1 answers `unreadable`.
#[test]
fn a_number_past_what_sqlite_s_integer_holds_is_too_large_and_one_below_zero_does_not_read_back() {
    let largest = u64::try_from(i64::MAX).unwrap();

    let kept = (number(largest), number(largest + 1));
    let read = (natural(7), natural(-1));

    assert_eq!(kept, (Ok(i64::MAX), Err(Error::TooLarge)));
    assert_eq!(read, (Ok(7), Err(Error::Unreadable)));
}

/// A region is kept as its role and its point, every seat of a role at `every()`, and a prefix and
/// an interval are not kept.
///
/// Scenario: the seat of `lock` at `x` in space `a`, every seat of `lock` in `a`, and the seats of
/// `lock` in `a` whose point begins with `x`, and those of the type `slot` from 0 up to 12 (§3.1).
///
/// Expected behavior:
/// - the seat is kept under the role `1:a4:lock` at the point `point(1:x)`;
/// - every seat of the role under the same role, at `every()`;
/// - the prefix and the interval are kept as nothing.
#[test]
fn a_region_is_kept_as_its_role_and_its_point_and_a_prefix_and_an_interval_are_not() {
    let (a, lock) = (named("a"), Name("lock".to_owned()));
    let regions = [
        Region::Seat(at("lock", "x")),
        Region::All {
            space: a.clone(),
            role: lock.clone(),
        },
        Region::Prefix {
            space: a.clone(),
            role: lock.clone(),
            prefix: Name("x".to_owned()),
        },
        Region::Interval {
            space: a,
            role: lock,
            within: Name("slot".to_owned()),
            from: 0,
            to: 12,
        },
    ];

    let kept: Vec<_> = regions.iter().map(region).collect();

    let role = || "1:a4:lock".to_owned();
    assert_eq!(
        kept,
        [
            Some((role(), "point(1:x)".to_owned())),
            Some((role(), "every()".to_owned())),
            None,
            None
        ]
    );
}

/// A signal is kept as its word, and a refusal's rule as `rule(…)` or `none()`.
///
/// Scenario: each of the five signals (§1.3), and a refusal's rule named `places`, named `none`,
/// and none.
///
/// Expected behavior:
/// - the signals are `heartbeat`, `progress`, `cursor`, `pull` and `wait`;
/// - the rules are `rule(6:places)`, `rule(4:none)` and `none()`.
#[test]
fn a_signal_is_kept_as_its_word_and_a_refusal_s_rule_as_rule_or_none() {
    let signals = [
        Signal::Heartbeat,
        Signal::Progress,
        Signal::Cursor,
        Signal::Pull,
        Signal::Wait,
    ];
    let (places, none) = (Name("places".to_owned()), Name("none".to_owned()));

    let words = signals.map(signal);
    let rules = [rule(Some(&places)), rule(Some(&none)), rule(None)];

    assert_eq!(words, ["heartbeat", "progress", "cursor", "pull", "wait"]);
    assert_eq!(rules, ["rule(6:places)", "rule(4:none)", "none()"]);
}
