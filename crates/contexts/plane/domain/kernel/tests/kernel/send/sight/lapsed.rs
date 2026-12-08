// SPDX-License-Identifier: Apache-2.0
//! An act that asks sight, by an author whose registration ends on its way (§8.1, step 4; §8.3).
//! The holds that sight rests on belong to step 4, so they are brought up to date with its chain
//! before the seat is judged again. The refusal then keeps their ends with the registration's, all
//! of them its author's own facts, in the order of the takes that began them. This holds on every
//! path that asks sight: an `assign`, a message about a task, a set or a message, and an answer of
//! a set.

use munus_kernel::acts::{Answering, Assigned, Stated};
use munus_kernel::saying::ask::Answer;
use munus_kernel::saying::send::{Addressed, Closing, Send};
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Digest, Fact, Id, Time};
use munus_kernel::shape::saying::{ClosingRule, Rest, SetDefault};
use munus_kernel::shape::seats::{Breaks, Hold, Holder, Lease};

use crate::saying::acts::{AGENTS, bare, one, send};
use crate::saying::joined::about;
use crate::saying::world::{Came, World};
use crate::talk::{name, principal, seat};

/// The id of the first fact of `world` that `fact` matches.
fn found(world: &World, fact: fn(&Fact) -> bool) -> Id {
    world
        .state
        .facts
        .iter()
        .find_map(|(id, each)| fact(each).then(|| id.clone()))
        .expect("the fact")
}

/// A space in which bo binds `review/space` as `agent/bo`. ana sent `x` to `review/space`, opening
/// `task-1`, then `either of you` to the selection of `review/space` and `agent/cy` under the line
/// `one`. `agent` and `review` then take a lease of 100 seconds of silence that work breaks, and
/// the time is 150: bo's registration and its hold of `review/space` have both lapsed. Returns
/// the space, the message that opened `task-1` and the selection's set.
fn lapsing() -> (World, Id, Id) {
    let mut world = World::new(&AGENTS, &["bo"]);
    let ana = Some(seat("agent", "ana"));
    world.must(
        "ana",
        ana.clone(),
        Stated::Send(send(&seat("review", "space"), Vec::new())),
    );
    let message = found(&world, |fact| matches!(fact, Fact::Message(_)));
    let selection = Send {
        to: Addressed::Selection(vec![seat("review", "space"), seat("agent", "cy")]),
        set: Some(Closing {
            line: ClosingRule::One,
            rest: Rest::Cancel,
            default: SetDefault::Stop,
        }),
        content: Digest("either of you".to_owned()),
        ..send(&seat("agent", "cy"), Vec::new())
    };
    world.must("ana", ana, Stated::Send(selection));
    let set = found(&world, |fact| matches!(fact, Fact::Set(_)));
    for role in ["agent", "review"] {
        if let Some(role) = world.state.roles.get_mut(&name(role)) {
            role.lease = Some(Lease {
                silence: Time(100),
                breaks: Breaks::Work,
            });
        }
    }
    world.now = Time(150);
    (world, message, set)
}

/// The id of bo's live hold that `holder` matches: its registration, or its binding.
fn bos(world: &World, holder: fn(&Holder) -> bool) -> Id {
    world
        .state
        .facts
        .iter()
        .find_map(|(id, fact)| match fact {
            Fact::Hold(Hold::Live(live)) => holder(&live.holder).then(|| id.clone()),
            Fact::Hold(Hold::Ended(_))
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_) => None,
        })
        .expect("bo's hold")
}

/// The code of `came`'s refusal, and what each entry appended since `before` said first, with the
/// facts it names.
fn kept(world: &World, before: usize, came: &Came) -> (Option<String>, Vec<(Said, Vec<Id>)>) {
    let code = match came {
        Ok(Ok(_)) => Some("admitted".to_owned()),
        Ok(Err(refusal)) => Some(refusal.code.0.clone()),
        Err(_) => None,
    };
    let said = world.state.entries[before..]
        .iter()
        .map(|entry| {
            let named = entry.effects.iter().map(|effect| effect.fact.clone());
            (entry.declared.said[0].clone(), named.collect())
        })
        .collect();
    (code, said)
}

/// An act that asks sight, by an author whose registration and whose hold of the thread's seat
/// lapsed together, is refused `not_holder` with both ends, the registration's first.
///
/// Scenario: as `lapsing`. At 150, as `agent/bo`, bo makes one act: it assigns `task-1`, sends
/// `agent/cy` a message about `task-1`, about the set or about the message that opened `task-1`,
/// or answers the set (§8.1, step 4: the seat again once what fell due on its way is recorded;
/// §8.3: the holds that sight rests on are step 4's). What varies is the act.
///
/// Expected behavior:
/// - each is refused `not_holder`;
/// - each records the end of bo's registration, `lapsed`, then the end of its hold of
///   `review/space`, `lapsed`, in the order of their takes, and nothing else.
#[test]
fn an_act_asking_sight_whose_author_s_registration_and_hold_lapsed_together_keeps_both_ends() {
    let (world, message, set) = lapsing();
    let registration = bos(&world, |holder| {
        *holder == Holder::Principal(principal("bo"))
    });
    let binding = bos(&world, |holder| matches!(holder, Holder::Seat(_)));
    let cy = seat("agent", "cy");
    let acts = [
        Stated::Assign(Assigned::Task(one())),
        Stated::Send(about(&cy, &one().0)),
        Stated::Send(about(&cy, &set.0)),
        Stated::Send(about(&cy, &message.0)),
        Stated::Answer(Answering::Set(Answer {
            set: set.clone(),
            kind: name("answer"),
        })),
    ];

    for stated in acts {
        let mut world = world.clone();
        let before = world.state.entries.len();
        let came = world.act("bo", Some(seat("agent", "bo")), stated.clone());

        assert_eq!(
            kept(&world, before, &came),
            (
                Some("not_holder".to_owned()),
                vec![
                    (bare("lapsed"), vec![registration.clone()]),
                    (bare("lapsed"), vec![binding.clone()])
                ]
            ),
            "{stated:?}"
        );
    }
}
