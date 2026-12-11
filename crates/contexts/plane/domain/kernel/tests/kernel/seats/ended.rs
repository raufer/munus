// SPDX-License-Identifier: Apache-2.0
//! A hold's end by an act (§3.3, rule 4; §7; §8.1): its holder's `release`, and a `revoke` by the
//! role's declarer or the scope's owner, each at its entry; and where either stops, since what
//! would fall due first on its way is not what the model records.

use munus_kernel::acts::{Made, Releasing, Revoking, Stated};
use munus_kernel::admit::Admit;
use munus_kernel::seats::declare::{self, Declaration};
use munus_kernel::seats::end::{Release, Revoke};
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::{Answers, NotBuilt, kind};
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Effect, Fact, Generation, Id, Revision, Signal, Time};
use munus_kernel::shape::parties::{Author, Chain};
use munus_kernel::shape::seats::{
    Breaks, Ended, Ending, Hold, Holder, Lapse, Lease, Live, Region, Role, Token,
};

use crate::talk::{
    agent, at, converse, declaration, made, name, principal, refusal, registration, scope, seat,
    world,
};

/// The role `team`, declared by the owner, whose seats are not keys.
fn team() -> Role {
    declare::role(
        name("team"),
        &Declaration {
            keys: Some(false),
            ..declaration()
        },
        principal("owner"),
    )
    .unwrap()
}

/// `agent/<who>`'s live binding `hold-7` of `team/x`, taken at revision 4.
fn binding(who: &str) -> Live {
    Live {
        id: Id("hold-7".to_owned()),
        holder: Holder::Seat(seat("agent", who)),
        region: Region::Seat(seat("team", "x")),
        units: 1,
        limit: Some(1),
        generation: Generation(1),
        token: Token {
            generation: Generation(1),
            revision: Some(Revision(4)),
        },
        began: Time(0),
        taken: Revision(4),
        renewed: Time(0),
        source: None,
    }
}

/// A world where ana attends `agent/ana` by her registration, `hold-7` is as `hold` has it,
/// `team` is declared as `role`, the owner is the scope's, and the answers are read at revision 6.
fn ending(hold: Option<Hold>, role: Role) -> Answers {
    let ana = seat("agent", "ana");
    let mut world = world(
        &["ana", "owner", "bo"],
        "e1",
        &[ana.clone(), seat("agent", "bo")],
    );
    world.put::<kind::Chain>(
        (principal("ana"), ana.clone(), None),
        Some(Chain {
            registration: registration("ana", &ana, 3),
            binding: None,
        }),
    );
    world.put::<kind::Holders>(ana.clone(), vec![Hold::Live(registration("ana", &ana, 3))]);
    world.put::<kind::Chain>((principal("bo"), ana, None), None);
    world.put::<kind::Chain>((principal("bo"), seat("agent", "bo"), None), None);
    world.put::<kind::Owner>(scope(), Some(principal("owner")));
    world.put::<kind::Role>(name("agent"), Some(agent()));
    world.put::<kind::Role>(name("team"), Some(role));
    world.put::<kind::Hold>(Id("hold-7".to_owned()), hold);
    world.put::<kind::Sourced>(Id("hold-7".to_owned()), Vec::new());
    world.put::<kind::Signal>((Signal::Heartbeat, Id("hold-7".to_owned())), None);
    world.put::<kind::Worked>(Id("hold-7".to_owned()), None);
    world.put::<kind::Revision>((), at(6));
    world
}

/// `who`'s release of `hold-7` as `agent/<who>`.
fn release(who: &str) -> Made {
    made(
        who,
        Some(seat("agent", who)),
        "e1",
        Stated::Release(Releasing::Hold(Release {
            hold: Id("hold-7".to_owned()),
        })),
    )
}

/// `who`'s revoke of `hold-7` on the ground `policy`, as `seat`.
fn revoke(who: &str, as_seat: Option<munus_kernel::shape::seats::Seat>) -> Made {
    made(
        who,
        as_seat,
        "e1",
        Stated::Revoke(Revoking::Hold(Revoke {
            hold: Id("hold-7".to_owned()),
            ground: name("policy"),
        })),
    )
}

/// `hold-7` ended at time 0 as `ending` says.
fn ended(ending: Ending) -> Hold {
    let live = binding("ana");
    Hold::Ended(Ended {
        id: live.id,
        holder: live.holder,
        region: live.region,
        units: live.units,
        generation: live.generation,
        ended: Time(0),
        ending,
    })
}

/// A holder's release ends its hold at its entry, and a revoke by the owner ends it as a lapse.
///
/// Scenario: `agent/ana` binds `team/x` by `hold-7`; ana, as `agent/ana`, releases it; and, in
/// the same world, the scope's owner revokes it on the ground `policy` (§3.3, rule 4; §7).
///
/// Expected behavior:
/// - the release is admitted at revision 7, by ana as `agent/ana`, as the act `release`,
///   stating `released`, whose effect is `hold-7`, and the hold reads as ended at time 0 by its
///   release, serving nothing;
/// - the revoke is admitted by the owner, as the act `revoke`, stating `revoked`, and the hold
///   reads as ended by a revoke, which is a lapse.
#[test]
fn a_release_ends_its_hold_at_its_entry_and_a_revoke_by_the_owner_ends_it_as_a_lapse() {
    let world = ending(Some(Hold::Live(binding("ana"))), team());

    let released = converse::<Admit>(&release("ana"), &world).0.unwrap();
    let revoked = converse::<Admit>(&revoke("owner", None), &world).0.unwrap();

    let entry = released.act.unwrap();
    assert_eq!(
        (
            entry.revision,
            entry.author,
            entry.act,
            entry.declared.said,
            entry.effects
        ),
        (
            Revision(7),
            Author::Principal {
                principal: principal("ana"),
                seat: seat("agent", "ana"),
                capacity: None,
                chain: Vec::new(),
            },
            Act::Release,
            vec![Said::Name(name("released"))],
            vec![Effect::from(Id("hold-7".to_owned()))]
        )
    );
    assert_eq!(released.facts, [Fact::Hold(ended(Ending::Release))]);
    assert_eq!(released.heads, []);
    let entry = revoked.act.unwrap();
    assert_eq!(
        (entry.author, entry.act, entry.declared.said),
        (
            Author::Owner(principal("owner")),
            Act::Revoke,
            vec![Said::Name(name("revoked"))]
        )
    );
    assert_eq!(
        revoked.facts,
        [Fact::Hold(ended(Ending::Lapse(Lapse::Revoke)))]
    );
}

/// A release names the tasks held under its hold among its reads, in the round that names the
/// hold, before any check asks for them.
///
/// Scenario: `agent/ana` binds `team/x` by `hold-7`, and ana, as `agent/ana`, releases it; its
/// end returns each task held under it to its seat (§3.3, rules 4 and 5; §8.1).
///
/// Expected behavior:
/// - the questions of the round that names `hold-7` name the tasks held under it too, and no
///   later round names them alone.
#[test]
fn a_release_names_the_tasks_held_under_its_hold_with_the_hold() {
    let world = ending(Some(Hold::Live(binding("ana"))), team());

    let (_, rounds) = converse::<Admit>(&release("ana"), &world);

    let named: Vec<(bool, bool)> = crate::talk::kinds(&rounds)
        .iter()
        .map(|round| {
            let kinds: Vec<&str> = round.split(' ').collect();
            (kinds.contains(&"Hold"), kinds.contains(&"Sourced"))
        })
        .filter(|(hold, sourced)| *hold || *sourced)
        .collect();
    assert_eq!(named, [(true, true)]);
}

/// A release by no holder of the hold, and a revoke by a party without the power or of a hold
/// that has ended, are refused.
///
/// Scenario: a table, each in the world above with one thing changed: bo, who attends no seat,
/// releases `hold-7`; ana releases it where `agent/bo` holds it; ana releases it where it is bo's
/// registration of `agent/ana`; ana releases it once it has ended; ana, as `agent/ana`, revokes it though she neither declared `team` nor owns the scope;
/// and the owner revokes it once it has ended (§2; §3.3, rule 4; §8.1; §12). What varies is that
/// thing.
///
/// Expected behavior:
/// - the releases are refused `not_holder`, each with no rule;
/// - the revoke by ana is refused `no_power`, and the owner's of an ended hold `closed`.
#[test]
fn a_release_by_no_holder_and_a_revoke_without_the_power_or_of_an_ended_hold_are_refused() {
    let live = || Some(Hold::Live(binding("ana")));
    let gone = || Some(ended(Ending::Release));
    let cases = [
        (release("bo"), ending(live(), team()), "not_holder"),
        (
            release("ana"),
            ending(Some(Hold::Live(binding("bo"))), team()),
            "not_holder",
        ),
        (
            release("ana"),
            ending(
                Some(Hold::Live(registration("bo", &seat("agent", "ana"), 2))),
                team(),
            ),
            "not_holder",
        ),
        (release("ana"), ending(gone(), team()), "not_holder"),
        (
            revoke("ana", Some(seat("agent", "ana"))),
            ending(live(), team()),
            "no_power",
        ),
        (revoke("owner", None), ending(gone(), team()), "closed"),
    ];

    for (act, world, code) in cases {
        let (verdict, _) = converse::<Admit>(&act, &world);
        assert_eq!(refusal(&verdict.unwrap()), Some((code, None)), "{code}");
    }
}

/// An end by an act of a hold that does not exist, or that is past its due time, stops as not
/// built.
///
/// Scenario: ana releases `hold-7` where no such hold exists; and where `team`'s lease, broken by
/// work, has a silence of nought, so that the hold has run out by the release: §8.1's step 4
/// ends it first, and the model then refuses the release `not_holder` (§8.1).
///
/// Expected behavior:
/// - the first stops as an end by an act of a hold that does not exist;
/// - the second as an end by an act of a hold past its due time.
#[test]
fn an_end_by_an_act_of_no_hold_or_of_one_past_its_due_time_stops_as_not_built() {
    let leased = Role {
        lease: Some(Lease {
            silence: Time(0),
            breaks: Breaks::Work,
        }),
        ..team()
    };
    let none = ending(None, team());
    let past = ending(Some(Hold::Live(binding("ana"))), leased);

    let (missing, _) = converse::<Admit>(&release("ana"), &none);
    let (lapsed, _) = converse::<Admit>(&release("ana"), &past);

    assert_eq!(
        missing.map(|_| ()),
        Err(NotBuilt("an end by an act of a hold that does not exist"))
    );
    assert_eq!(
        lapsed.map(|_| ()),
        Err(NotBuilt(
            "an end by an act of a hold past its due time, which §8.1, step 4 ends first, the act \
             then refused"
        ))
    );
}

/// A revoke by the role's declarer, as a seat it attends, ends the hold; an end by an act in a
/// capacity stops as not built.
///
/// Scenario: `team` declared by ana; ana, as `agent/ana`, revokes `hold-7`; and, in the world
/// where the owner declared it, ana releases `hold-7` in the capacity of the seat `team/x`
/// (§2; §3.3, rule 4; §12).
///
/// Expected behavior:
/// - the revoke is admitted, by ana as `agent/ana`, and ends the hold as a lapse by a revoke;
/// - the release stops as not built, as an act in a capacity.
#[test]
fn a_revoke_by_the_role_s_declarer_ends_the_hold_and_an_end_in_a_capacity_stops() {
    let declared = Role {
        declarer: principal("ana"),
        ..team()
    };
    let mut lent = release("ana");
    lent.capacity = Some(munus_kernel::shape::parties::Capacity::Seat(seat(
        "team", "x",
    )));

    let (revoked, _) = converse::<Admit>(
        &revoke("ana", Some(seat("agent", "ana"))),
        &ending(Some(Hold::Live(binding("ana"))), declared),
    );
    let (stopped, _) = converse::<Admit>(&lent, &ending(Some(Hold::Live(binding("ana"))), team()));

    assert_eq!(
        revoked.unwrap().facts,
        [Fact::Hold(ended(Ending::Lapse(Lapse::Revoke)))]
    );
    assert_eq!(stopped.map(|_| ()), Err(NotBuilt("an act in a capacity")));
}
