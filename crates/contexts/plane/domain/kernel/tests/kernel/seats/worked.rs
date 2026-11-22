// SPDX-License-Identifier: Apache-2.0
//! Work under a hold (§3.2): when a lease's silence last began, the latest of the take or renewal,
//! the last heartbeat where the role keeps the lease alive by one, and the last work; what the
//! plane keeps of work; and what falls due on a hold once work is kept.

use munus_kernel::ledger::{State, apply};
use munus_kernel::seats::end;
use munus_kernel::seats::read::{Broken, silent};
use munus_kernel::seats::work;
use munus_kernel::shape::ledger::{Id, Time};
use munus_kernel::shape::seats::{Breaks, Lapse, Lease, Role, Worked};

use crate::talk::{agent, registration, seat};

/// Returns the agent's role with the lease `lease` and the term `term`, kept alive by a heartbeat.
fn role(lease: Option<(u64, Breaks)>, term: Option<u64>) -> Role {
    Role {
        lease: lease.map(|(silence, breaks)| Lease {
            silence: Time(silence),
            breaks,
        }),
        term: term.map(Time),
        keepalive: true,
        ..agent()
    }
}

/// A lease's silence begins at the latest of the renewal, the heartbeat where `keepalive` says so,
/// and the work, whatever `keepalive` says.
///
/// Scenario: ana's registration of `agent/ana`, renewed at 40, under a lease of 30 that work
/// breaks; a table of the last heartbeat, the last work and `keepalive` (§3.2). What varies is the
/// three.
///
/// Expected behavior:
/// - with neither kept, the silence begins at the renewal, 40;
/// - a heartbeat at 50 moves it to 50, and to 40 where `keepalive` is no;
/// - work at 60 moves it to 60, with `keepalive` yes or no;
/// - with a heartbeat at 70 and work at 60 it begins at 70, and with work at 80 at 80;
/// - a heartbeat or work before the renewal leaves it at 40.
#[test]
fn a_lease_s_silence_begins_at_the_latest_of_the_renewal_the_heartbeat_and_the_work() {
    let mut live = registration("ana", &seat("agent", "ana"), 1);
    live.renewed = Time(40);
    let at = |beat: Option<u64>, work: Option<u64>| Broken {
        beat: beat.map(Time),
        work: work.map(Time),
    };
    let cases = [
        (at(None, None), true, 40),
        (at(Some(50), None), true, 50),
        (at(Some(50), None), false, 40),
        (at(None, Some(60)), true, 60),
        (at(None, Some(60)), false, 60),
        (at(Some(70), Some(60)), true, 70),
        (at(Some(70), Some(80)), true, 80),
        (at(Some(20), Some(30)), true, 40),
    ];
    for (broken, keepalive, expected) in cases {
        let leased = Role {
            keepalive,
            ..role(Some((30, Breaks::Work)), None)
        };
        assert_eq!(
            silent(&leased, &live, broken),
            Time(expected),
            "{broken:?} {keepalive}"
        );
    }
}

/// What the plane keeps of work states the hold's next due time, its lease's silence from the work,
/// capped by its term, and none where its role states neither.
///
/// Scenario: ana's registration of `agent/ana`, taken and renewed at 1260, worked under at 1270;
/// its role states a lease of 100 that work breaks; the same with a term of 300, and of 50; a term
/// of 50 alone; neither (§3.2, §5). What varies is the role.
///
/// Expected behavior:
/// - each keeps the hold's id and the time 1270;
/// - under the lease alone it next falls due at 1370, and with a term of 300 still at 1370;
/// - with a term of 50 beside the lease, or alone, at 1310, the term's end;
/// - under neither, never.
#[test]
fn work_states_the_hold_s_next_due_time_from_the_work_capped_by_its_term() {
    let mut live = registration("ana", &seat("agent", "ana"), 1);
    live.began = Time(1260);
    live.renewed = Time(1260);
    let lease = Some((100, Breaks::Work));
    let cases = [
        (role(lease, None), Some(1370)),
        (role(lease, Some(300)), Some(1370)),
        (role(lease, Some(50)), Some(1310)),
        (role(None, Some(50)), Some(1310)),
        (role(None, None), None),
    ];
    for (role, expected) in cases {
        assert_eq!(
            work::kept(&role, &live, Time(1270)),
            Worked {
                hold: live.id.clone(),
                at: Time(1270),
                due: expected.map(Time),
            },
            "{role:?}"
        );
    }
}

/// A hold whose lease work breaks lapses its silence after its last work, and work moves nothing
/// of a lease that presence breaks.
///
/// Scenario: ana's registration of `agent/ana`, taken at 1260 under a lease of 100 that work
/// breaks and that no heartbeat keeps alive, worked under at 1270, asked at 1360, 1369 and 1370;
/// the same with no work kept, at 1360; and under a lease of no silence that presence breaks, its
/// seat unattended, worked under at 1270, asked at 1300 (§3.2, §5). What varies is the work kept
/// and the time.
///
/// Expected behavior:
/// - with the work kept, nothing has fallen due at 1360 or at 1369, and at 1370 its lease, at 1370;
/// - with no work kept, its lease has fallen due at 1360;
/// - under the lease that presence breaks, its lease falls due at 1300, the work counting for
///   nothing.
#[test]
fn a_hold_whose_lease_work_breaks_lapses_its_silence_after_its_last_work() {
    let mut live = registration("ana", &seat("agent", "ana"), 1);
    live.began = Time(1260);
    live.renewed = Time(1260);
    let leased = Role {
        keepalive: false,
        ..role(Some((100, Breaks::Work)), None)
    };
    let worked = Broken {
        beat: None,
        work: Some(Time(1270)),
    };
    let due = |role: &Role, broken: Broken, attended: Option<bool>, now: u64| {
        end::due(role, &live, broken, attended, Time(now))
    };

    assert_eq!(due(&leased, worked, None, 1360), Ok(None));
    assert_eq!(due(&leased, worked, None, 1369), Ok(None));
    assert_eq!(
        due(&leased, worked, None, 1370),
        Ok(Some((Time(1370), Lapse::Lease)))
    );
    assert_eq!(
        due(&leased, Broken::default(), None, 1360),
        Ok(Some((Time(1360), Lapse::Lease)))
    );
    let present = role(Some((0, Breaks::Presence)), None);
    assert_eq!(
        due(&present, worked, Some(false), 1300),
        Ok(Some((Time(1300), Lapse::Lease)))
    );
}

/// The fold keeps the last work under each hold that a verdict carries, and a verdict that carries
/// none leaves it as it was.
///
/// Scenario: a space's state, to which a verdict that keeps work under `hold-7` at 10 is applied,
/// then one that keeps work under it at 20, then one that keeps no work (§3.2, §9, clause 10).
///
/// Expected behavior:
/// - after the first, the work under `hold-7` reads 10;
/// - after the second, 20;
/// - after the third, still 20, and no other hold has work kept.
#[test]
fn the_fold_keeps_the_last_work_under_each_hold_a_verdict_carries() {
    let hold = Id("hold-7".to_owned());
    let keeping = |at: Option<u64>| {
        let mut verdict = crate::fold::verdict(
            Vec::new(),
            Ok(crate::fold::entry(2)),
            Vec::new(),
            Vec::new(),
        );
        verdict.worked = at.map(|at| Worked {
            hold: hold.clone(),
            at: Time(at),
            due: Some(Time(at + 100)),
        });
        verdict
    };

    let first = apply(State::default(), &keeping(Some(10)));
    let second = apply(first.clone(), &keeping(Some(20)));
    let third = apply(second.clone(), &keeping(None));

    assert_eq!(first.worked.get(&hold), Some(&Time(10)));
    assert_eq!(second.worked.get(&hold), Some(&Time(20)));
    assert_eq!(third.worked.get(&hold), Some(&Time(20)));
    assert_eq!(third.worked.len(), 1);
}
