// SPDX-License-Identifier: Apache-2.0
//! Who sees a thread (§8.3), through a send about it: the address's role is looked up before
//! sight; a former custodian sees the task it held; a selection's addressees and the holders of a
//! copy's seat see its set and its message; and a hold past its lease lets nothing be seen, its end
//! recorded first.

use munus_kernel::acts::{Releasing, Stated, Taking};
use munus_kernel::saying::send::{Addressed, Closing, Send};
use munus_kernel::seats::end::Release;
use munus_kernel::shape::ledger::{Fact, Id, Time};
use munus_kernel::shape::saying::{ClosingRule, Rest, SetDefault};
use munus_kernel::shape::seats::{Breaks, Hold, Holder, Lease, Seat};

use crate::saying::acts::{AGENTS, bare, one, refusal, send};
use crate::saying::joined::about;
use crate::saying::world::{Came, World};
use crate::talk::{name, seat};

/// `who`'s send, as `agent/<who>`, of `x` to `to` about `fact`.
fn said(world: &mut World, who: &str, to: &Seat, fact: &Id) -> Came {
    world.act(
        who,
        Some(seat("agent", who)),
        Stated::Send(about(to, &fact.0)),
    )
}

/// Whether `came` was admitted.
fn admitted(came: &Came) -> bool {
    matches!(came, Ok(Ok(_)))
}

/// The id of the one binding `world` holds, live: bo's of `review/space`.
fn binding(world: &World) -> Id {
    world
        .state
        .facts
        .iter()
        .find_map(|(id, fact)| match fact {
            Fact::Hold(Hold::Live(live)) => match live.holder {
                Holder::Seat(_) => Some(id.clone()),
                Holder::Principal(_) => None,
            },
            Fact::Hold(Hold::Ended(_))
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_) => None,
        })
        .expect("bo's binding")
}

/// A space in which bo's seat binds `review/space` and ana sent `x` to the selection of
/// `review/space` and `agent/cy` under the line `one`. Returns it, the set and its message.
fn selected() -> (World, Id, Id) {
    let mut world = World::new(&AGENTS, &["bo"]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(Send {
            to: Addressed::Selection(vec![seat("review", "space"), seat("agent", "cy")]),
            set: Some(Closing {
                line: ClosingRule::One,
                rest: Rest::Cancel,
                default: SetDefault::Stop,
            }),
            ..send(&seat("agent", "cy"), Vec::new())
        }),
    );
    let found = |fact: fn(&Fact) -> bool| {
        world
            .state
            .facts
            .iter()
            .find_map(|(id, found)| fact(found).then(|| id.clone()))
            .expect("the fact")
    };
    let set = found(|fact| matches!(fact, Fact::Set(_)));
    let message = found(|fact| matches!(fact, Fact::Message(_)));
    (world, set, message)
}

/// The address's role is looked up before the fact a send is about: one about a task its author
/// does not see, to a seat of a role not declared, is refused `undeclared`.
///
/// Scenario: ana sends `x` to bo; cy, as `agent/cy`, sends a message about the task to
/// `nobody/x`, whose role is not declared, and one to `agent/bo` (§8.1, step 5: the lookups an act
/// needs, the address's first; §8.3).
///
/// Expected behavior:
/// - the first is refused `undeclared`, and the second `no_such_fact`.
#[test]
fn a_send_about_a_task_its_author_does_not_see_looks_its_address_up_first() {
    let mut world = World::new(&AGENTS, &[]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );

    let nobody = said(&mut world, "cy", &seat("nobody", "x"), &one());
    let bo = said(&mut world, "cy", &seat("agent", "bo"), &one());

    assert!(
        matches!(&nobody, Ok(Err(refused)) if refused.code == name("undeclared")),
        "{nobody:?}"
    );
    assert_eq!(bo, Ok(Err(refusal("no_such_fact"))));
}

/// A former custodian sees the task it held, as the seat it held it as, once it holds neither the
/// task nor its seat.
///
/// Scenario: bo's seat binds `review/space`; ana sends `x` there, which bo takes as `agent/bo`
/// and releases; bo then releases the binding. As `agent/bo`, bo sends `agent/cy` a message about
/// the task, and di, as `agent/di`, does the same (§8.3: a task is seen by the seat each of its
/// custodians held it as).
///
/// Expected behavior:
/// - bo's is admitted, and di's refused `no_such_fact`.
#[test]
fn a_former_custodian_sees_the_task_it_held() {
    let mut world = World::new(&AGENTS, &["bo"]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("review", "space"), Vec::new())),
    );
    let hold = binding(&world);
    for stated in [
        Stated::Take(Taking::Task(one())),
        Stated::Release(Releasing::Task(one())),
        Stated::Release(Releasing::Hold(Release { hold })),
    ] {
        world.must("bo", Some(seat("agent", "bo")), stated);
    }

    let former = said(&mut world, "bo", &seat("agent", "cy"), &one());
    let stranger = said(&mut world, "di", &seat("agent", "cy"), &one());

    assert!(admitted(&former), "{former:?}");
    assert_eq!(stranger, Ok(Err(refusal("no_such_fact"))));
}

/// A selection's set and its message are seen by each of its addressees and by each seat that
/// holds one.
///
/// Scenario: bo's seat binds `review/space`; ana sends `x` to the selection of `review/space` and
/// `agent/cy` under the line `one`. bo as `agent/bo`, cy as `agent/cy` and di as `agent/di` each
/// send `agent/ana` a message about the set, then about its message (§4.2: a copy's stakeholders
/// may read its message; §4.7; §8.3).
///
/// Expected behavior:
/// - bo's and cy's are admitted, and di's refused `no_such_fact`.
#[test]
fn a_selection_s_addressees_and_the_holders_of_a_copy_s_seat_see_its_set_and_its_message() {
    let (mut world, set, message) = selected();

    for fact in [&set, &message] {
        let mut by = |who: &str| said(&mut world, who, &seat("agent", "ana"), fact);
        let (bo, cy, di) = (by("bo"), by("cy"), by("di"));

        assert!(admitted(&bo), "{fact:?}: {bo:?}");
        assert!(admitted(&cy), "{fact:?}: {cy:?}");
        assert_eq!(di, Ok(Err(refusal("no_such_fact"))), "{fact:?}");
    }
}

/// A hold whose lease has run out lets nothing be seen: sight records its end first, its author's
/// own fact, and the message is refused as about no fact.
///
/// Scenario: as above, with `review` stating a lease of 100 that work breaks; at 150, with nothing
/// brought up to date since, bo, as `agent/bo`, sends `agent/ana` a message about the set (§2;
/// §8.1, step 4; §8.3).
///
/// Expected behavior:
/// - it is refused `no_such_fact`, recording the end of bo's binding, `lapsed`, alone.
#[test]
fn a_hold_past_its_lease_lets_nothing_be_seen_and_its_end_is_recorded_first() {
    let (mut world, set, _) = selected();
    if let Some(role) = world.state.roles.get_mut(&name("review")) {
        role.lease = Some(Lease {
            silence: Time(100),
            breaks: Breaks::Work,
        });
    }
    world.now = Time(150);
    let before = world.state.entries.len();

    let lapsed = said(&mut world, "bo", &seat("agent", "ana"), &set);

    assert_eq!(lapsed, Ok(Err(refusal("no_such_fact"))));
    assert_eq!(
        world.state.entries[before..]
            .iter()
            .map(|entry| entry.declared.said[0].clone())
            .collect::<Vec<_>>(),
        vec![bare("lapsed")]
    );
}

/// A selection's addressee sees its message as a seat the message is to, and not only through the
/// copy it holds: with its copies no longer stored, it still sees it.
///
/// Scenario: as above; then the selection's copies leave the store, as a closed task may (§4.2).
/// cy as `agent/cy` and di as `agent/di` each send `agent/ana` a message about the selection's
/// message (§8.3: a message is seen by each seat it is to).
///
/// Expected behavior:
/// - cy's is admitted, and di's refused `no_such_fact`.
#[test]
fn a_selection_s_addressee_sees_its_message_as_a_seat_it_is_to() {
    let (mut world, _, message) = selected();
    world
        .state
        .facts
        .retain(|_, fact| !matches!(fact, Fact::Task(_)));

    let cy = said(&mut world, "cy", &seat("agent", "ana"), &message);
    let di = said(&mut world, "di", &seat("agent", "ana"), &message);

    assert!(admitted(&cy), "{cy:?}");
    assert_eq!(di, Ok(Err(refusal("no_such_fact"))));
}
