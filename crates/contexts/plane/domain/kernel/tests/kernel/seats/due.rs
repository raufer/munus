// SPDX-License-Identifier: Apache-2.0
//! When a live hold next falls due by the clock (§3.2): its lease's silence from when it was last
//! renewed, its term from its take, the earlier of the two.

use munus_kernel::seats::end;
use munus_kernel::seats::read::{Broken, due};
use munus_kernel::shape::ledger::Time;
use munus_kernel::shape::seats::{Breaks, Lapse, Lease, Role};

use crate::talk::{agent, registration, seat};

/// Returns the agent's role with the lease `lease` and the term `term`, in seconds.
fn role(lease: Option<(u64, Breaks)>, term: Option<u64>) -> Role {
    Role {
        lease: lease.map(|(silence, breaks)| Lease {
            silence: Time(silence),
            breaks,
        }),
        term: term.map(Time),
        ..agent()
    }
}

/// A hold falls due at the earlier of its lease's silence from its last renewal and its term
/// from its take, and never where its role states neither.
///
/// Scenario: ana's registration of `agent/ana`, taken at 10 and last renewed at 40, under a
/// role that states a table of leases and terms: none; a lease of 30 broken by work; the same
/// lease and a term of 50; a term of 50 alone; a lease of 30 broken by presence (§3.2). What
/// varies is the role.
///
/// Expected behavior:
/// - with neither, it never falls due;
/// - a lease falls due 30 after the renewal, at 70, by work or by presence;
/// - with a term of 50 beside it, at 60, the term's end being the earlier;
/// - a term alone falls due 50 after the take, at 60.
#[test]
fn a_hold_falls_due_at_the_earlier_of_its_lease_and_its_term() {
    let mut live = registration("ana", &seat("agent", "ana"), 1);
    live.began = Time(10);
    live.renewed = Time(40);
    let cases = [
        (role(None, None), None),
        (role(Some((30, Breaks::Work)), None), Some(Time(70))),
        (role(Some((30, Breaks::Work)), Some(50)), Some(Time(60))),
        (role(None, Some(50)), Some(Time(60))),
        (role(Some((30, Breaks::Presence)), None), Some(Time(70))),
    ];
    for (role, expected) in cases {
        assert_eq!(due(&role, &live), expected, "{role:?}");
    }
}

/// What has fallen due on a live hold by an act's time: its lease at its instant, counted from a
/// heartbeat where the role keeps it alive by one; its term; and a binding whose seat no principal
/// attends, where presence breaks its lease.
///
/// Scenario: ana's registration of `agent/ana`, taken and renewed at 0, asked at a table of
/// times: under a lease of 10 broken by work, at 9 and at 10; the same, kept alive by a heartbeat
/// at 8, at 12; the same with no heartbeat kept alive, at 12; a term of 15, at 15; and a lease of
/// no silence broken by presence, its seat attended, unattended, and with nothing known of who
/// attends (§3.2; §8.1, step 4). What varies is the role, the heartbeat and the time.
///
/// Expected behavior:
/// - at 9 nothing; at 10 the lease, due at 10;
/// - with the heartbeat at 8, nothing at 12; with the role kept alive by none, the lease, due at 10;
/// - the term, due at 15;
/// - attended, nothing; unattended, the lease, due at the act's time; with nothing known, a stop.
#[test]
fn what_has_fallen_due_by_an_act_s_time_is_its_lease_its_term_or_its_absence() {
    let live = registration("ana", &seat("agent", "ana"), 1);
    let work = |keepalive| Role {
        keepalive,
        ..role(Some((10, Breaks::Work)), None)
    };
    let present = role(Some((0, Breaks::Presence)), None);
    let cases = [
        (work(true), None, None, 9, Ok(None)),
        (
            work(true),
            None,
            None,
            10,
            Ok(Some((Time(10), Lapse::Lease))),
        ),
        (work(true), Some(Time(8)), None, 12, Ok(None)),
        (
            work(false),
            Some(Time(8)),
            None,
            12,
            Ok(Some((Time(10), Lapse::Lease))),
        ),
        (
            role(None, Some(15)),
            None,
            None,
            15,
            Ok(Some((Time(15), Lapse::Term))),
        ),
        (present.clone(), None, Some(true), 4, Ok(None)),
        (
            present.clone(),
            None,
            Some(false),
            4,
            Ok(Some((Time(4), Lapse::Lease))),
        ),
        (present, None, None, 4, Err("a lease broken by presence")),
    ];

    for (role, beat, attended, now, expected) in cases {
        assert_eq!(
            end::due(
                &role,
                &live,
                Broken { beat, work: None },
                attended,
                Time(now)
            ),
            expected,
            "{now} {beat:?} {attended:?}"
        );
    }
}

/// A hold ends at the first of its ends: where its lease and its term have both run out by an
/// act's time, the earlier ends it, the lease at one instant; and a lease broken by presence leaves
/// its term to end it.
///
/// Scenario: ana's registration of `agent/ana`, taken and renewed at 0, looked at 200: under a
/// lease of 140 broken by work and a term of 100; under a lease of 100 and a term of 140; under a
/// lease and a term both of 100; under the first, looked at 120, when only the term has run out;
/// and under a lease of no silence broken by presence and a term of 15, its seat attended, looked
/// at 20 (§3.2; §5, a fact ends at the first of its ends; §8.1, step 4).
///
/// Expected behavior:
/// - with the term the earlier, it expires at 100, which is when it first fell due;
/// - with the lease the earlier, it lapses at 100, which is when it first fell due;
/// - with both at 100, it lapses at 100;
/// - at 120 it expires at 100;
/// - broken by presence and attended, it expires at its term, 15.
#[test]
fn a_hold_ends_at_the_first_of_its_ends_and_presence_leaves_its_term() {
    let live = registration("ana", &seat("agent", "ana"), 1);
    let term_first = role(Some((140, Breaks::Work)), Some(100));
    let lease_first = role(Some((100, Breaks::Work)), Some(140));
    let at_once = role(Some((100, Breaks::Work)), Some(100));
    let present = role(Some((0, Breaks::Presence)), Some(15));

    let ended = |role: &Role, now: u64| end::due(role, &live, Broken::default(), None, Time(now));

    assert_eq!(
        (ended(&term_first, 200), due(&term_first, &live)),
        (Ok(Some((Time(100), Lapse::Term))), Some(Time(100)))
    );
    assert_eq!(
        (ended(&lease_first, 200), due(&lease_first, &live)),
        (Ok(Some((Time(100), Lapse::Lease))), Some(Time(100)))
    );
    assert_eq!(ended(&at_once, 200), Ok(Some((Time(100), Lapse::Lease))));
    assert_eq!(ended(&term_first, 120), Ok(Some((Time(100), Lapse::Term))));
    assert_eq!(
        end::due(&present, &live, Broken::default(), Some(true), Time(20)),
        Ok(Some((Time(15), Lapse::Term)))
    );
}

/// A term counts from the take, whatever renewed the hold since.
///
/// Scenario: ana's registration of `agent/ana`, taken at 0 and renewed at 50, under a term of 100
/// and no lease, looked at 100 (§3.2).
///
/// Expected behavior:
/// - it expires at 100, which is also when it first fell due.
#[test]
fn a_term_counts_from_the_take_whatever_renewed_the_hold_since() {
    let mut live = registration("ana", &seat("agent", "ana"), 1);
    live.renewed = Time(50);
    let termed = role(None, Some(100));

    assert_eq!(
        (
            end::due(&termed, &live, Broken::default(), None, Time(100)),
            due(&termed, &live)
        ),
        (Ok(Some((Time(100), Lapse::Term))), Some(Time(100)))
    );
}
