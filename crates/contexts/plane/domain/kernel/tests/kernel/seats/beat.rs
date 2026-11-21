// SPDX-License-Identifier: Apache-2.0
//! The decider of a heartbeat (§1.3, §3.2): whose heartbeat breaks a hold's lease, what the plane
//! keeps of it, and when the hold next falls due with it.

use munus_kernel::admit::beat::Beat;
use munus_kernel::seats::beat::{self, Heartbeat};
use munus_kernel::shape::ask::{Answers, Heard, NotBuilt, kind};
use munus_kernel::shape::ledger::{Id, Kept, Signalled, Time};
use munus_kernel::shape::parties::{Chain, Credential};
use munus_kernel::shape::seats::{Breaks, Ending, Hold, Holder, Lease, Live, Region, Role};

use crate::bind::team;
use crate::take::agent_with;
use crate::talk::{converse, name, principal, registration, seat, world};

/// `role` kept alive by a heartbeat, under a lease of 30 that work breaks.
fn leased(role: Role) -> Role {
    Role {
        lease: Some(Lease {
            silence: Time(30),
            breaks: Breaks::Work,
        }),
        keepalive: true,
        ..role
    }
}

/// `agent/ana`'s binding `hold-7` of `team/x`.
fn binding() -> Live {
    Live {
        id: Id("hold-7".to_owned()),
        holder: Holder::Seat(seat("agent", "ana")),
        region: Region::Seat(seat("team", "x")),
        ..registration("ana", &seat("agent", "ana"), 2)
    }
}

/// A world where ana and bo are principals, ana attends `agent/ana` by her registration and bo
/// attends no seat, `hold-7` is `hold`, `agent` is `agent` and `team` is `team`.
fn hearing(hold: Option<Hold>, agent: Role, team: Role) -> Answers {
    let ana = seat("agent", "ana");
    let mut world = world(&["ana", "bo"], "beat", &[]);
    world.put::<kind::Hold>(Id("hold-7".to_owned()), hold);
    world.put::<kind::Role>(name("agent"), Some(agent));
    world.put::<kind::Role>(name("team"), Some(team));
    world.put::<kind::Chain>(
        (principal("ana"), ana.clone(), None),
        Some(Chain {
            registration: registration("ana", &ana, 1),
            binding: None,
            custody: None,
        }),
    );
    world.put::<kind::Chain>((principal("bo"), ana, None), None);
    world
}

/// `who`'s heartbeat about `hold-7`.
fn beat(who: &str) -> Heartbeat {
    Heartbeat {
        credential: Credential(who.to_owned()),
        hold: Id("hold-7".to_owned()),
    }
}

/// What the plane keeps of the heartbeat that names `hold-7` at time 0, under a lease of 30.
fn kept() -> Signalled {
    Signalled::Heartbeat {
        hold: Id("hold-7".to_owned()),
        kept: Kept {
            at: Time(0),
            due: Some(Time(30)),
        },
    }
}

/// A heartbeat by the registrant of the hold it names, or by a principal attending the seat that
/// holds it, is kept with the hold's next due time, and nothing follows it.
///
/// Scenario: ana's registration of `agent/ana` is `hold-7`, under a lease of 30 that `agent` keeps
/// alive by a heartbeat, and ana's heartbeat names it at time 0; then `hold-7` is `agent/ana`'s
/// binding of `team/x`, under the same lease of `team`, and ana, who attends `agent/ana`, sends it
/// (§1.3, §3.2).
///
/// Expected behavior:
/// - each is kept, at 0, the hold next due at 30;
/// - nothing fell due on its way, and it serves nothing.
#[test]
fn a_heartbeat_by_its_holder_or_a_principal_attending_the_holding_seat_is_kept() {
    let own = registration("ana", &seat("agent", "ana"), 1);
    let registered = hearing(
        Some(Hold::Live(Live {
            id: Id("hold-7".to_owned()),
            ..own
        })),
        leased(agent_with(|_| ())),
        team(1),
    );
    let bound = hearing(
        Some(Hold::Live(binding())),
        agent_with(|_| ()),
        leased(team(1)),
    );

    for world in [registered, bound] {
        let heard = converse::<Beat>(&beat("ana"), &world).0.unwrap();
        assert_eq!(
            heard,
            Heard {
                kept: Ok(Some(kept())),
                due: Vec::new(),
                facts: Vec::new(),
                heads: Vec::new(),
            }
        );
    }
}

/// A heartbeat the plane keeps nothing of is heard and dropped, refused by nothing.
///
/// Scenario: a table of heartbeats about `hold-7`: bo's, about ana's registration, though bo is
/// not its registrant; bo's about `agent/ana`'s binding, though he attends no seat; ana's where
/// `team` keeps its lease alive by no heartbeat; and ana's about a hold that has ended
/// (§1.3, §3.2). What varies is that thing.
///
/// Expected behavior:
/// - each keeps nothing, and nothing follows it.
#[test]
fn a_heartbeat_by_no_holder_or_of_a_role_kept_alive_by_none_or_of_no_live_hold_keeps_nothing() {
    let theirs = Live {
        id: Id("hold-7".to_owned()),
        ..registration("ana", &seat("agent", "ana"), 1)
    };
    let alive = || leased(team(1));
    let agent = || leased(agent_with(|_| ()));
    let gone = Hold::Ended(munus_kernel::shape::seats::Ended {
        id: Id("hold-7".to_owned()),
        holder: Holder::Seat(seat("agent", "ana")),
        region: Region::Seat(seat("team", "x")),
        units: 1,
        generation: munus_kernel::shape::ledger::Generation(1),
        ended: Time(0),
        ending: Ending::Release,
    });
    let cases = [
        ("bo", hearing(Some(Hold::Live(theirs)), agent(), alive())),
        ("bo", hearing(Some(Hold::Live(binding())), agent(), alive())),
        (
            "ana",
            hearing(
                Some(Hold::Live(binding())),
                agent(),
                Role {
                    keepalive: false,
                    ..leased(team(1))
                },
            ),
        ),
        ("ana", hearing(Some(gone), agent(), alive())),
    ];

    for (who, world) in cases {
        let heard = converse::<Beat>(&beat(who), &world).0.unwrap();
        assert_eq!(
            heard,
            Heard {
                kept: Ok(None),
                due: Vec::new(),
                facts: Vec::new(),
                heads: Vec::new(),
            },
            "{who}"
        );
    }
}

/// A heartbeat that names no hold stops as not built, and one kept later counts the hold's next
/// due time from itself.
///
/// Scenario: ana's heartbeat about `hold-7` where no such hold exists, for which the model has no
/// answer; and what the plane keeps of a heartbeat that breaks the lease of 30 of a registration
/// last renewed at 0, kept at 20 (§1.3, §3.2).
///
/// Expected behavior:
/// - the first stops as not built, as a heartbeat that names no hold;
/// - the second is kept at 20, the hold next due at 50.
#[test]
fn a_heartbeat_of_no_hold_stops_and_one_kept_counts_the_next_due_time_from_itself() {
    let none = hearing(None, leased(agent_with(|_| ())), leased(team(1)));
    let own = Live {
        id: Id("hold-7".to_owned()),
        ..registration("ana", &seat("agent", "ana"), 1)
    };

    let stopped = converse::<Beat>(&beat("ana"), &none).0;
    let later = beat::kept(&leased(agent_with(|_| ())), &own, Time(20));

    assert_eq!(stopped, Err(NotBuilt("a heartbeat that names no hold")));
    assert_eq!(
        later,
        Signalled::Heartbeat {
            hold: Id("hold-7".to_owned()),
            kept: Kept {
                at: Time(20),
                due: Some(Time(50)),
            },
        }
    );
}
