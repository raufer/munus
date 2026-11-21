// SPDX-License-Identifier: Apache-2.0
//! A take beyond a free place (§3.3, §8.1): a take of a hold its taker already has, a full place
//! and who holds it, what falls due on the take's way first, a role that matches by prefix, and
//! the first register in an empty charter.

use munus_kernel::acts::{Made, Stated, Taking};
use munus_kernel::admit::Admit;
use munus_kernel::seats::declare::{self, Declaration};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::{Verdict, kind};
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Effect, Fact, Generation, Id, Outcome, Revision, Time};
use munus_kernel::shape::machine::{Reaction, Values};
use munus_kernel::shape::parties::{Author, Plane};
use munus_kernel::shape::seats::{
    Breaks, Ended, Ending, Hold, Holder, Lapse, Lease, Live, Match, Region, Role, Token,
};
use munus_kernel::shape::turn::{Item, Served};

use crate::bind::{bind, binding_world, team};
use crate::seats::walk::Walk;
use crate::take::{agent_with, take, taking};
use crate::talk::{agent, converse, name, principal, registration, seat, space};

/// ana's take of `agent/ana` presenting `incarnation`.
fn presenting(incarnation: Option<Generation>) -> Made {
    let mut made = take();
    made.stated = Stated::Take(Taking::Seat(Take {
        seat: seat("agent", "ana"),
        incarnation,
    }));
    made
}

/// `live` ended at time 0 as `ending` says.
fn ended(live: &Live, ending: Ending) -> Hold {
    Hold::Ended(Ended {
        id: live.id.clone(),
        holder: live.holder.clone(),
        region: live.region.clone(),
        units: live.units,
        generation: live.generation,
        ended: Time(0),
        ending,
    })
}

/// The code and the values of a verdict's refusal, where it is one.
fn refused(verdict: &Verdict) -> Option<(&str, &Values)> {
    verdict
        .act
        .as_ref()
        .err()
        .map(|refusal| (refusal.code.0.as_str(), &refusal.values))
}

/// `agent` under a lease that work breaks, of no silence and kept alive by no heartbeat, so that
/// each of its holds has run out by the time of any act, and with `delay` before a lapsed place is
/// free.
fn run_out(delay: Option<Time>) -> Role {
    agent_with(|role| {
        role.lease = Some(Lease {
            silence: Time(0),
            breaks: Breaks::Work,
        });
        role.keepalive = false;
        role.delay = delay;
    })
}

/// The plane's end of `live` by its lease at revision `revision`, due at time 0.
fn end_of(live: &Live, revision: u64) -> (Revision, Author, Act, Outcome, Vec<Effect>, Id) {
    (
        Revision(revision),
        Author::Plane(Plane),
        Act::Reaction(Reaction::End),
        Outcome::Applied { due: Time(0) },
        vec![Effect::from(live.id.clone())],
        Id(format!("end:{}:1", live.id.0)),
    )
}

/// The parts of each entry that fell due on a verdict's way that `end_of` names.
fn due(verdict: &Verdict) -> Vec<(Revision, Author, Act, Outcome, Vec<Effect>, Id)> {
    verdict
        .due
        .iter()
        .map(|entry| {
            (
                entry.revision,
                entry.author.clone(),
                entry.act,
                entry.outcome,
                entry.effects.clone(),
                entry.id.clone(),
            )
        })
        .collect()
}

/// A take of a registration its taker already has starts it again where it presents no
/// incarnation or another than the live one, renews it where it presents the live one, and is
/// superseded where it presents an older one.
///
/// Scenario: ana holds `agent/ana` by her registration of generation 1, taken at revision 1, and
/// takes it again at time 0, the answers read at revision 1, presenting no incarnation, the
/// incarnation 2, the incarnation 1, and the incarnation 0 (§3.3, rule 1 and its sentence on the
/// same principal; §8.1).
///
/// Expected behavior:
/// - with none, and with 2, the registration is started again: generation 2, its token fixed by
///   this take's entry at revision 2, its first take and its start kept, and its receipt is it;
/// - with 1, it is renewed: its generation and its token as they were;
/// - with 0, the take is refused `superseded`, with no rule.
#[test]
fn a_take_of_its_own_registration_starts_it_again_renews_it_or_is_superseded() {
    let own = registration("ana", &seat("agent", "ana"), 1);
    let world = taking(Some(agent()), vec![Hold::Live(own.clone())], 1);
    let started = Hold::Live(Live {
        generation: Generation(2),
        token: Token {
            generation: Generation(1),
            revision: Some(Revision(2)),
        },
        ..own.clone()
    });
    let decided = |incarnation| {
        converse::<Admit>(&presenting(incarnation), &world)
            .0
            .unwrap()
    };

    for incarnation in [None, Some(Generation(2))] {
        let again = decided(incarnation);
        assert_eq!(
            again.facts,
            [Fact::Hold(started.clone())],
            "{incarnation:?}"
        );
        assert_eq!(
            again.receipt.map(|receipt| receipt.refers),
            Some(own.id.clone())
        );
    }
    assert_eq!(
        decided(Some(Generation(1))).facts,
        [Fact::Hold(Hold::Live(own.clone()))]
    );
    let old = decided(Some(Generation(0)));
    assert_eq!(refused(&old), Some(("superseded", &Values::None)));
}

/// A take of a full place is refused with who holds it, a lapse inside its role's delay among
/// them; a released hold, a lapse with no delay and a place to spare take no place.
///
/// Scenario: a table of ana's take of `agent/ana`, of one place, where bo's registration of it
/// is live; has lapsed at time 0 under a delay of 10; has lapsed with no delay; was released
/// under a delay of 10; and is live where `agent` has two places (§3.3, rules 1 and 2). What
/// varies is bo's hold and the role.
///
/// Expected behavior:
/// - the first two are refused `full`, naming bo as the holder;
/// - each other is admitted.
#[test]
fn a_full_place_is_refused_with_its_holders_and_a_lapse_inside_its_delay_among_them() {
    let bo = registration("bo", &seat("agent", "ana"), 1);
    let delayed = || agent_with(|role| role.delay = Some(Time(10)));
    let two = agent_with(|role| role.places.upper = Some(2));
    let full = Values::Holders(vec![Holder::Principal(principal("bo"))]);
    let cases = [
        (agent(), Hold::Live(bo.clone()), Some(("full", &full))),
        (
            delayed(),
            ended(&bo, Ending::Lapse(Lapse::Lease)),
            Some(("full", &full)),
        ),
        (agent(), ended(&bo, Ending::Lapse(Lapse::Lease)), None),
        (delayed(), ended(&bo, Ending::Release), None),
        (two, Hold::Live(bo.clone()), None),
    ];

    for (role, hold, expected) in cases {
        let world = taking(Some(role), vec![hold.clone()], 1);
        let verdict = converse::<Admit>(&take(), &world).0.unwrap();
        assert_eq!(refused(&verdict), expected, "{hold:?}");
    }
}

/// What fell due on the holds a take's place meets is recorded first, and frees the place unless
/// the role's delay keeps it; the end stays when the take is refused.
///
/// Scenario: bo's registration of `agent/ana`, of one place, has run out by its lease at time 0;
/// ana takes the seat, the answers read at revision 1, where `agent` keeps no delay, and where it
/// keeps one of 10 (§3.3, rule 2; §8.1, step 4; §8.2).
///
/// Expected behavior:
/// - in both, the plane's end of bo's hold comes first, at revision 2, by the plane, due at 0,
///   under the id the plane derives, and bo's hold is put as lapsed by its lease;
/// - with no delay, ana's take is admitted after it, at revision 3, and begins her registration
///   at generation 2;
/// - with a delay, it is refused `full`, naming bo, and carries the end and the ended hold alone.
#[test]
fn what_fell_due_at_the_place_comes_first_and_frees_it_unless_its_delay_keeps_it() {
    let bo = registration("bo", &seat("agent", "ana"), 1);
    let lapsed = Fact::Hold(ended(&bo, Ending::Lapse(Lapse::Lease)));
    let world = |delay| taking(Some(run_out(delay)), vec![Hold::Live(bo.clone())], 1);

    let freed = converse::<Admit>(&take(), &world(None)).0.unwrap();
    let kept = converse::<Admit>(&take(), &world(Some(Time(10))))
        .0
        .unwrap();

    assert_eq!(due(&freed), [end_of(&bo, 2)]);
    assert_eq!(
        freed.act.as_ref().map(|entry| entry.revision),
        Ok(Revision(3))
    );
    let [first, Fact::Hold(Hold::Live(taken))] = freed.facts.as_slice() else {
        panic!("no hold begun: {:?}", freed.facts);
    };
    assert_eq!(
        (first, &taken.holder, taken.generation),
        (&lapsed, &Holder::Principal(principal("ana")), Generation(2))
    );
    assert_eq!(due(&kept), [end_of(&bo, 2)]);
    assert_eq!(
        refused(&kept),
        Some((
            "full",
            &Values::Holders(vec![Holder::Principal(principal("bo"))])
        ))
    );
    assert_eq!(kept.facts, [lapsed]);
}

/// A binding whose taker's registration fell due on its way is refused `not_holder`, after the
/// registration's end.
///
/// Scenario: bo attends `agent/bo` by a registration taken at revision 3, under a lease of no
/// silence that work breaks, so that it has run out by time 0; bo takes `team/x` as that seat, the
/// answers read at revision 6 (§2; §8.1, step 4).
///
/// Expected behavior:
/// - the plane's end of bo's registration is recorded at revision 7, and the registration put as
///   lapsed by its lease;
/// - the take is refused `not_holder`.
#[test]
fn a_binding_whose_registration_fell_due_on_its_way_is_refused_not_holder_after_its_end() {
    let registration = registration("bo", &seat("agent", "bo"), 3);
    let mut world = binding_world(Some(team(1)), Vec::new(), 0);
    world.put::<kind::Role>(name("agent"), Some(run_out(None)));

    let verdict = converse::<Admit>(&bind(), &world).0.unwrap();

    assert_eq!(due(&verdict), [end_of(&registration, 7)]);
    assert_eq!(
        verdict.facts,
        [Fact::Hold(ended(
            &registration,
            Ending::Lapse(Lapse::Lease)
        ))]
    );
    assert_eq!(refused(&verdict), Some(("not_holder", &Values::None)));
}

/// A take of a role that matches by prefix holds the prefix, and meets a hold of a seat under it.
///
/// Scenario: `agent` matches by prefix, of one place; ana takes `agent/ana`, where nothing is
/// held under it, and where bo's registration holds `agent/ana/x` (§3.1, §3.2, `match`).
///
/// Expected behavior:
/// - the first begins ana's registration of the prefix `ana` of `agent`;
/// - the second is refused `full`, naming bo.
#[test]
fn a_take_of_a_role_that_matches_by_prefix_holds_the_prefix_and_meets_a_seat_under_it() {
    let prefix = Region::Prefix {
        space: space(),
        role: name("agent"),
        prefix: name("ana"),
    };
    let under = registration("bo", &seat("agent", "ana/x"), 1);
    let world = |holds: Vec<Hold>| {
        let mut world = taking(
            Some(agent_with(|role| role.matching = Match::Prefix)),
            Vec::new(),
            0,
        );
        world.put::<kind::Overlapping>(prefix.clone(), holds);
        world.put::<kind::Begun>(prefix.clone(), 0);
        world
    };

    let free = converse::<Admit>(&take(), &world(Vec::new())).0.unwrap();
    let met = converse::<Admit>(&take(), &world(vec![Hold::Live(under)]))
        .0
        .unwrap();

    let [Fact::Hold(Hold::Live(taken))] = free.facts.as_slice() else {
        panic!("no hold begun: {:?}", free.facts);
    };
    assert_eq!(taken.region, prefix);
    assert_eq!(
        refused(&met),
        Some((
            "full",
            &Values::Holders(vec![Holder::Principal(principal("bo"))])
        ))
    );
}

/// The first register in an empty charter declares its role, and a take of a role not declared
/// otherwise is refused `undeclared` with the nearest names.
///
/// Scenario: ana takes `agent/ana` where the space declares no role at all; where it declares
/// `agents` alone; and, as `agent/ana`, where it declares none (§3.2, the paragraph on the first
/// register; §8.1).
///
/// Expected behavior:
/// - the first is admitted: it declares `agent` as an agent, its declarer ana, with the defaults,
///   states the pair `declared` and `agent`, and begins ana's registration of `agent/ana`;
/// - the second is refused `undeclared`, its nearest names `agents`;
/// - the third, made as a seat, is no register, and is refused `undeclared` with no name near.
#[test]
fn the_first_register_declares_its_role_and_another_take_of_no_role_is_undeclared() {
    let empty = || {
        let mut world = taking(None, Vec::new(), 0);
        world.put::<kind::Roles>((), Vec::new());
        world.put::<kind::Chain>((principal("ana"), seat("agent", "ana"), None), None);
        world
    };
    let mut near = empty();
    near.put::<kind::Roles>((), vec![name("agents")]);
    let mut as_seat = take();
    as_seat.seat = Some(seat("agent", "ana"));

    let first = converse::<Admit>(&take(), &empty()).0.unwrap();
    let missed = converse::<Admit>(&take(), &near).0.unwrap();
    let seated = converse::<Admit>(&as_seat, &empty()).0.unwrap();

    let declared = declare::role(
        name("agent"),
        &Declaration {
            keys: true,
            ..Declaration::default()
        },
        principal("ana"),
    );
    let [Fact::Role(role), Fact::Hold(Hold::Live(taken))] = first.facts.as_slice() else {
        panic!("no role and hold: {:?}", first.facts);
    };
    assert_eq!(
        (role, &taken.holder, &taken.region),
        (
            &declared,
            &Holder::Principal(principal("ana")),
            &Region::Seat(seat("agent", "ana"))
        )
    );
    assert_eq!(
        first.act.map(|entry| entry.declared.fields),
        Ok(vec![(name("declared"), Said::Name(name("agent")))])
    );
    assert_eq!(
        refused(&missed),
        Some(("undeclared", &Values::Nearest(vec![name("agents")])))
    );
    assert_eq!(
        refused(&seated),
        Some(("undeclared", &Values::Nearest(Vec::new())))
    );
}

/// `who`'s registration of the prefix `point` of `agent`, taken at revision `revision`.
fn of_prefix(who: &str, point: &str, revision: u64) -> Live {
    Live {
        region: Region::Prefix {
            space: space(),
            role: name("agent"),
            prefix: name(point),
        },
        ..registration(who, &seat("agent", point), revision)
    }
}

/// A world for ana's take of the prefix `ana` of `agent`, matched by prefix with `upper` places,
/// whose region meets `holds`.
fn by_prefix(upper: u32, holds: Vec<Hold>) -> munus_kernel::shape::ask::Answers {
    let prefix = Region::Prefix {
        space: space(),
        role: name("agent"),
        prefix: name("ana"),
    };
    let mut world = taking(
        Some(agent_with(|role| {
            role.matching = Match::Prefix;
            role.places.upper = Some(upper);
        })),
        Vec::new(),
        0,
    );
    world.put::<kind::Overlapping>(prefix.clone(), holds);
    world.put::<kind::Begun>(prefix, 0);
    world
}

/// The places a take counts are those of its deepest seat; a full refusal names its holders in
/// order; and a hold of another region of the same taker is no renewal.
///
/// Scenario: `agent` matched by prefix; ana takes the prefix `ana`: with two places, where cy holds
/// `ana/y` and bo `ana/x`, two seats apart under it; with one place, where the same two hold; and
/// with two places, where ana's own registration holds `ana/x` (§3.1; §3.3, rules 1 and 2).
///
/// Expected behavior:
/// - beside two seats apart, no seat holds more than two, and the take begins a new hold;
/// - with one place it is refused `full`, naming bo, then cy;
/// - beside her own registration of `ana/x`, it begins a new hold, and renews nothing.
#[test]
fn a_take_counts_its_deepest_seat_names_its_holders_in_order_and_renews_only_its_own_region() {
    let apart = || {
        vec![
            Hold::Live(of_prefix("cy", "ana/y", 2)),
            Hold::Live(of_prefix("bo", "ana/x", 1)),
        ]
    };
    let begun = |verdict: &Verdict| match verdict.facts.as_slice() {
        [Fact::Hold(Hold::Live(taken))] => Some(taken.id.clone()),
        _ => None,
    };

    let two = converse::<Admit>(&take(), &by_prefix(2, apart()))
        .0
        .unwrap();
    let one = converse::<Admit>(&take(), &by_prefix(1, apart()))
        .0
        .unwrap();
    let own = converse::<Admit>(
        &take(),
        &by_prefix(2, vec![Hold::Live(of_prefix("ana", "ana/x", 1))]),
    )
    .0
    .unwrap();

    assert_eq!(begun(&two), Some(Id("hold-1".to_owned())));
    assert_eq!(
        refused(&one),
        Some((
            "full",
            &Values::Holders(vec![
                Holder::Principal(principal("bo")),
                Holder::Principal(principal("cy")),
            ])
        ))
    );
    assert_eq!(begun(&own), Some(Id("hold-1".to_owned())));
}

/// What falls due at a place ends in the order of the takes that began the holds, and a crossing
/// serves the crossed holds in the order of their takes.
///
/// Scenario: two registrations of `agent/ana`, bo's taken at revision 3 and cy's at 1, both run
/// out by their lease of no silence, given in that order, ana taking the seat of two places; and
/// bo's take of `team/x` as `agent/bo`, of no upper end, where `agent/cy` bound it at revision 4
/// and `agent/dee` at revision 2, given in that order (§3.3, rule 6; §4.6; §8.2).
///
/// Expected behavior:
/// - the ends come cy's first, then bo's;
/// - the crossings come for `agent/dee`'s binding first, then `agent/cy`'s, each pair the holder's
///   and then the taker's.
#[test]
fn ends_and_crossings_come_in_the_order_of_the_takes_that_began_their_holds() {
    let (bo, cy) = (
        registration("bo", &seat("agent", "ana"), 3),
        registration("cy", &seat("agent", "ana"), 1),
    );
    let two = agent_with(|role| {
        role.lease = Some(Lease {
            silence: Time(0),
            breaks: Breaks::Work,
        });
        role.keepalive = false;
        role.places.upper = Some(2);
    });
    let bound = |who: &str, revision: u64| Live {
        id: Id(format!("{who}'s binding")),
        holder: Holder::Seat(seat("agent", who)),
        region: Region::Seat(seat("team", "x")),
        limit: None,
        token: Token {
            generation: Generation(1),
            revision: None,
        },
        ..registration(who, &seat("agent", who), revision)
    };
    let any = Role {
        places: munus_kernel::shape::seats::Places {
            lower: 0,
            upper: None,
        },
        ..team(1)
    };
    let crossed = vec![Hold::Live(bound("cy", 4)), Hold::Live(bound("dee", 2))];

    let lapsed = converse::<Admit>(
        &take(),
        &taking(
            Some(two),
            vec![Hold::Live(bo.clone()), Hold::Live(cy.clone())],
            2,
        ),
    )
    .0
    .unwrap();
    let crossing = converse::<Admit>(&bind(), &binding_world(Some(any), crossed, 2))
        .0
        .unwrap();

    let ended: Vec<Vec<Effect>> = lapsed
        .due
        .iter()
        .map(|entry| entry.effects.clone())
        .collect();
    assert_eq!(
        ended,
        [
            vec![Effect::from(cy.id.clone())],
            vec![Effect::from(bo.id.clone())]
        ]
    );
    let served = |at: &str, fact: &str| Served {
        seat: seat("agent", at),
        word: Item::Crossing,
        fact: Id(fact.to_owned()),
    };
    assert_eq!(
        crossing.heads,
        [
            served("dee", "hold-5"),
            served("bo", "dee's binding"),
            served("cy", "hold-5"),
            served("bo", "cy's binding"),
        ]
    );
}

/// A renewal starts its lease's silence again.
///
/// Scenario: on a walk of `agent` of one place, under a lease of 10 that work breaks and no
/// heartbeat keeps alive, ana takes `agent/a` at 0; at 6 she takes it again presenting her live
/// incarnation, which renews it; at 12 bo takes the seat (§3.2; §3.3, rule 1).
///
/// Expected behavior:
/// - ana's second take renews her hold, renewed at 6, at its generation;
/// - bo's take is refused `full`, since ana's lease now runs out at 16, and nothing has ended.
#[test]
fn a_renewal_starts_its_lease_s_silence_again() {
    let role = agent_with(|role| {
        role.name = name("agent");
        role.eligible = munus_kernel::shape::seats::Eligible::Any;
        role.lease = Some(Lease {
            silence: Time(10),
            breaks: Breaks::Work,
        });
        role.keepalive = false;
    });
    let mut walk = Walk::new(role);
    let taking_a = |incarnation| {
        Stated::Take(Taking::Seat(Take {
            seat: seat("agent", "a"),
            incarnation,
        }))
    };

    let first = walk.act("ana", None, taking_a(None)).unwrap();
    walk.wait(6);
    let renewed = walk
        .act("ana", None, taking_a(Some(Generation(1))))
        .unwrap();
    walk.wait(6);
    let refused_bo = walk.act("bo", None, taking_a(None)).unwrap();

    assert!(first.act.is_ok());
    let [Fact::Hold(Hold::Live(again))] = renewed.facts.as_slice() else {
        panic!("no renewal: {:?}", renewed.facts);
    };
    assert_eq!((again.renewed, again.generation), (Time(6), Generation(1)));
    assert_eq!(refused(&refused_bo).map(|(code, _)| code), Some("full"));
    assert_eq!(refused_bo.due, []);
}

/// A take that renews a hold at a seat of no upper end serves no crossing, and one that starts a
/// registration again there crosses as a new hold does.
///
/// Scenario: `team`'s `places` is `any`; bo takes `team/x` as `agent/bo`, where `agent/bo` already
/// binds it and `agent/cy` binds it too. And `agent`'s `places` is `any`; ana takes `agent/ana`
/// where her registration and bo's both hold it, presenting her live incarnation, presenting none,
/// and presenting another (§3.3, rules 1 and 6; §4.6).
///
/// Expected behavior:
/// - the binding's renewal is admitted, and serves nothing;
/// - the registration's renewal is admitted, and serves nothing;
/// - each new start stops as not built, as a crossing of a registration, which the model serves
///   to its principal and to no seat's head.
#[test]
fn a_renewal_serves_no_crossing_and_a_new_start_crosses_as_a_new_hold() {
    let any = munus_kernel::shape::seats::Places {
        lower: 0,
        upper: None,
    };
    let bound = |who: &str| Live {
        id: Id(format!("{who}'s binding")),
        holder: Holder::Seat(seat("agent", who)),
        region: Region::Seat(seat("team", "x")),
        ..registration(who, &seat("agent", who), 4)
    };
    let bindings = vec![Hold::Live(bound("bo")), Hold::Live(bound("cy"))];
    let own = registration("ana", &seat("agent", "ana"), 1);
    let registrations = vec![
        Hold::Live(own.clone()),
        Hold::Live(registration("bo", &seat("agent", "ana"), 2)),
    ];
    let pool = agent_with(|role| role.places = any);

    let renewed = converse::<Admit>(
        &bind(),
        &binding_world(
            Some(Role {
                places: any,
                ..team(1)
            }),
            bindings,
            2,
        ),
    )
    .0
    .unwrap();
    let again = converse::<Admit>(
        &presenting(Some(own.generation)),
        &taking(Some(pool.clone()), registrations.clone(), 2),
    )
    .0
    .unwrap();
    let started = |incarnation| {
        converse::<Admit>(
            &presenting(incarnation),
            &taking(Some(pool.clone()), registrations.clone(), 2),
        )
        .0
        .map(|_| ())
    };

    assert_eq!((renewed.act.is_ok(), renewed.heads.len()), (true, 0));
    assert_eq!((again.act.is_ok(), again.heads.len()), (true, 0));
    let unserved = Err(munus_kernel::shape::ask::NotBuilt(
        "a crossing of a registration, served to its principal and no seat",
    ));
    assert_eq!(started(None), unserved);
    assert_eq!(started(Some(Generation(2))), unserved);
}

/// The plane's end of a hold that fell due before the act that meets it is recorded at the act's
/// time, applied as due at the hold's own end.
///
/// Scenario: on a walk of `agent` of one place, under a lease of 10 that work breaks and no
/// heartbeat keeps alive, ana takes `agent/a` at 0; at 25 bo takes the seat (§8.1, step 4; §8.2).
///
/// Expected behavior:
/// - bo's take is admitted after the plane's end of ana's hold, whose entry's time is 25 and which
///   is applied as due at 10;
/// - ana's hold is put as lapsed at 10.
#[test]
fn an_end_met_late_is_recorded_at_the_act_s_time_and_applied_as_due_at_its_own() {
    let mut walk = Walk::new(agent_with(|role| {
        role.eligible = munus_kernel::shape::seats::Eligible::Any;
        role.lease = Some(Lease {
            silence: Time(10),
            breaks: Breaks::Work,
        });
        role.keepalive = false;
    }));
    let taking_a = || {
        Stated::Take(Taking::Seat(Take {
            seat: seat("agent", "a"),
            incarnation: None,
        }))
    };

    walk.act("ana", None, taking_a()).unwrap();
    walk.wait(25);
    let taken = walk.act("bo", None, taking_a()).unwrap();

    let ends: Vec<(Time, Outcome)> = taken
        .due
        .iter()
        .map(|entry| (entry.time, entry.outcome))
        .collect();
    assert_eq!(ends, [(Time(25), Outcome::Applied { due: Time(10) })]);
    assert!(taken.act.is_ok());
    let lapsed = taken.facts.iter().find_map(|fact| match fact {
        Fact::Hold(Hold::Ended(ended)) => Some((ended.ended, ended.ending.clone())),
        Fact::Hold(Hold::Live(_)) | Fact::Role(_) | Fact::Message(_) | Fact::Task(_) => None,
    });
    assert_eq!(lapsed, Some((Time(10), Ending::Lapse(Lapse::Lease))));
}
