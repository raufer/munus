// SPDX-License-Identifier: Apache-2.0
//! The driver's answers to the chain in a capacity, to the holds a seat holds, to the tasks held
//! under a hold, and to whether a seat is offered to a principal.

use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{Fact, Generation, Id, Name, Time};
use kernel::shape::parties::{Capacity, Chain, Principal};
use kernel::shape::seats::{Ending, Hold, Holder, Live, Region, Seat, Token};
use serde_json::Map;

use super::{Handed, answer};
use crate::driver::{Built, Fault};
use crate::kernel::{Kernel, new};

/// Returns the seat of `role` at `point`, in the kit's space.
fn seat(role: &str, point: &str) -> Seat {
    Seat {
        space: kernel::shape::ledger::Space(Name("kit".to_owned())),
        role: Name(role.to_owned()),
        point: Name(point.to_owned()),
    }
}

/// Returns the live hold `id` of `seat`, held by `holder`.
fn live(id: &str, holder: Holder, at: Seat) -> Live {
    Live {
        id: Id(id.to_owned()),
        holder,
        region: Region::Seat(at),
        units: 1,
        limit: None,
        generation: Generation(1),
        token: Token {
            generation: Generation(1),
            revision: None,
        },
        began: Time(0),
        taken: kernel::shape::ledger::Revision(0),
        renewed: Time(0),
        source: None,
    }
}

/// The driver's answer to the turn `hold-1` has open at `at`, which it must answer.
fn open_turn_of_hold_1(space: &Kernel, at: &Seat) -> Result<Option<Name>, Fault> {
    let key = (Id("hold-1".to_owned()), at.clone());
    let mut into = Answers::default();
    answer(
        space,
        &mut Handed::new(),
        &Question::OpenTurn(key.clone()),
        &mut into,
    )
    .map(|()| {
        into.get::<kind::OpenTurn>(&key)
            .cloned()
            .expect("the question answered")
    })
}

/// The chain in a capacity names the binding of the seat acted as that is the capacity, and
/// the holds a seat holds are its live bindings alone.
///
/// Scenario: a space where ana registers `agent/ana` by `hold-1`; `agent/ana` binds `team/x`
/// by `hold-2`; `agent/bo` binds `team/x` by `hold-3`; and `agent/ana` bound `team/y` by
/// `hold-4`, which has ended. The driver answers ana's chain at `agent/ana` in the capacity
/// of `hold-2`, of `hold-3` and of the seat `team/x`, and the holds `agent/ana` holds (§2).
///
/// Expected behavior:
/// - in the capacity of `hold-2`, and of `team/x`, the chain is `hold-1` with the binding
///   `hold-2`;
/// - in the capacity of `hold-3`, which another seat holds, it is `hold-1` with no binding;
/// - the holds `agent/ana` holds are `hold-2` alone.
#[test]
fn the_chain_in_a_capacity_names_the_seat_s_binding_and_its_holds_are_its_live_bindings() {
    let Ok(Built::Answered(mut space)) = new(&Map::new()) else {
        panic!("no space");
    };
    let (ana, x) = (seat("agent", "ana"), seat("team", "x"));
    let by_ana = Holder::Seat(ana.clone());
    let holds = [
        Hold::Live(live("hold-1", Holder::Principal(principal()), ana.clone())),
        Hold::Live(live("hold-2", by_ana.clone(), x.clone())),
        Hold::Live(live("hold-3", Holder::Seat(seat("agent", "bo")), x.clone())),
        Hold::Ended(kernel::shape::seats::Ended {
            id: Id("hold-4".to_owned()),
            holder: by_ana,
            region: Region::Seat(seat("team", "y")),
            units: 1,
            generation: Generation(1),
            ended: Time(0),
            ending: Ending::Release,
        }),
    ];
    for hold in holds {
        let id = match &hold {
            Hold::Live(live) => live.id.clone(),
            Hold::Ended(ended) => ended.id.clone(),
        };
        space.state.facts.insert(id, Fact::Hold(hold));
    }
    let asked = |space: &Kernel, capacity: Capacity| {
        let key = (principal(), ana.clone(), Some(capacity));
        let mut into = Answers::default();
        answer(
            space,
            &mut Handed::new(),
            &Question::Chain(key.clone()),
            &mut into,
        )
        .unwrap();
        into.get::<kind::Chain>(&key)
            .cloned()
            .flatten()
            .map(|chain| {
                (
                    chain.registration.id.0,
                    chain.binding.map(|binding| binding.id.0),
                )
            })
    };
    let mut held = Answers::default();
    answer(
        &space,
        &mut Handed::new(),
        &Question::Held(ana.clone()),
        &mut held,
    )
    .unwrap();

    let with = |binding: Option<&str>| Some(("hold-1".to_owned(), binding.map(str::to_owned)));
    assert_eq!(
        asked(&space, Capacity::Hold(Id("hold-2".to_owned()))),
        with(Some("hold-2"))
    );
    assert_eq!(asked(&space, Capacity::Seat(x)), with(Some("hold-2")));
    assert_eq!(
        asked(&space, Capacity::Hold(Id("hold-3".to_owned()))),
        with(None)
    );
    assert_eq!(held.get::<kind::Held>(&ana).map(Vec::len), Some(1));
    assert_eq!(
        held.get::<kind::Held>(&ana).and_then(|holds| holds.first()),
        Some(&Hold::Live(live(
            "hold-2",
            Holder::Seat(ana.clone()),
            seat("team", "x")
        )))
    );
}

/// Returns the principal `ana`.
fn principal() -> Principal {
    Principal(Name("ana".to_owned()))
}

/// The turn a registration has open at a seat is one of its incarnation now, within its hour, at
/// a seat the registration covers; a turn of another incarnation or an ended one is none, and no
/// turn is open at a seat the registration does not cover.
///
/// Scenario: a space where ana registers `agent/ana` by `hold-1` at incarnation 1, and turns are
/// kept under `hold-1`: `old` at incarnation 0 and `done`, ended by its `attend`; then `now`, open
/// at incarnation 1 (§4.6, §10).
///
/// Expected behavior:
/// - before `now` is kept, the driver answers that `hold-1` has no turn open at `agent/ana`;
/// - once it is, it answers `now` at `agent/ana`, and none at `agent/bo`, which `hold-1` does not
///   cover.
#[test]
fn the_turn_open_at_a_seat_is_one_of_its_registration_s_incarnation_now() {
    use kernel::shape::turn::{By, Ended, Open, Turn};
    let Ok(Built::Answered(mut space)) = new(&Map::new()) else {
        panic!("no space");
    };
    let ana = seat("agent", "ana");
    let registration = live("hold-1", Holder::Principal(principal()), ana.clone());
    space.state.facts.insert(
        Id("hold-1".to_owned()),
        Fact::Hold(Hold::Live(registration)),
    );
    let open = |named: &str, incarnation: u64| Open {
        name: Name(named.to_owned()),
        registration: Id("hold-1".to_owned()),
        incarnation: Generation(incarnation),
        opened: Time(0),
        fetched: Vec::new(),
    };
    let done = Turn::Ended(Ended {
        name: Name("done".to_owned()),
        registration: Id("hold-1".to_owned()),
        incarnation: Generation(1),
        opened: Time(0),
        fetched: Vec::new(),
        ended: Time(0),
        by: By::Attend(kernel::shape::ledger::Revision(1)),
    });
    for turn in [Turn::Open(open("old", 0)), done] {
        space
            .state
            .turns
            .insert(kernel::saying::turn::key(&turn), turn);
    }
    let asked = |space: &Kernel, at: &Seat| open_turn_of_hold_1(space, at);

    let before = asked(&space, &ana);
    let now = Turn::Open(open("now", 1));
    space
        .state
        .turns
        .insert(kernel::saying::turn::key(&now), now);
    let after = asked(&space, &ana);
    let elsewhere = asked(&space, &seat("agent", "bo"));

    assert_eq!(before, Ok(None));
    assert_eq!(after, Ok(Some(Name("now".to_owned()))));
    assert_eq!(elsewhere, Ok(None));
}

/// The prefix `a` of `agent` in the space `kit`.
fn prefix_a() -> Region {
    Region::Prefix {
        space: kernel::shape::ledger::Space(Name("kit".to_owned())),
        role: Name("agent".to_owned()),
        prefix: Name("a".to_owned()),
    }
}

/// A turn of a registration of a region is open at every seat the region covers, and at no other.
///
/// Scenario: a space where ana registers the prefix `a` of `agent` by `hold-1`, at incarnation 1,
/// and the turn `u` is kept open under it; the driver is asked for the turn open at `agent/a`,
/// `agent/a/one`, `agent/a/two` and `agent/b` (§4.6, §10).
///
/// Expected behavior:
/// - it answers `u` at `agent/a`, `agent/a/one` and `agent/a/two`, and none at `agent/b`.
#[test]
fn a_turn_of_a_region_s_registration_is_open_at_every_seat_the_region_covers() {
    use kernel::shape::turn::{Open, Turn};
    let Ok(Built::Answered(mut space)) = new(&Map::new()) else {
        panic!("no space");
    };
    let region = prefix_a();
    let registration = Live {
        region,
        ..live("hold-1", Holder::Principal(principal()), seat("agent", "a"))
    };
    space.state.facts.insert(
        Id("hold-1".to_owned()),
        Fact::Hold(Hold::Live(registration)),
    );
    let turn = Turn::Open(Open {
        name: Name("u".to_owned()),
        registration: Id("hold-1".to_owned()),
        incarnation: Generation(1),
        opened: Time(0),
        fetched: Vec::new(),
    });
    space
        .state
        .turns
        .insert(kernel::saying::turn::key(&turn), turn);

    let open: Vec<_> = ["a", "a/one", "a/two", "b"]
        .into_iter()
        .map(|point| open_turn_of_hold_1(&space, &seat("agent", point)))
        .collect();

    let u = Some(Name("u".to_owned()));
    assert_eq!(open, [Ok(u.clone()), Ok(u.clone()), Ok(u), Ok(None)]);
}

/// The driver answers the store's read by overlap of regions with every live hold and every
/// lapsed one, and counts the holds begun at one exact region.
///
/// Scenario: a space where ana registers the prefix `a` of `agent` by `hold-1`; bo `agent/a/x` by
/// `hold-2`; cy registered `agent/a/y` by `hold-3`, which lapsed; and dee `agent/a/z` by `hold-4`,
/// which was released. The driver answers the holds that overlap the prefix `a`, and how many
/// began at it, at `agent/a/x` and at `agent/a` (§3.3, rules 2 and 3).
///
/// Expected behavior:
/// - the prefix meets `hold-1`, `hold-2` and the lapsed `hold-3`, and not the released `hold-4`;
/// - one hold began at the prefix, one at `agent/a/x`, and none at `agent/a`.
#[test]
fn the_holds_a_region_meets_keep_each_lapse_and_a_count_is_of_one_exact_region() {
    let Ok(Built::Answered(mut space)) = new(&Map::new()) else {
        panic!("no space");
    };
    let prefix = prefix_a();
    let who = |name: &str| Holder::Principal(Principal(Name(name.to_owned())));
    let gone = |id: &str, name: &str, point: &str, ending: Ending| {
        Hold::Ended(kernel::shape::seats::Ended {
            id: Id(id.to_owned()),
            holder: who(name),
            region: Region::Seat(seat("agent", point)),
            units: 1,
            generation: Generation(1),
            ended: Time(0),
            ending,
        })
    };
    let holds = [
        Hold::Live(Live {
            region: prefix.clone(),
            ..live("hold-1", who("ana"), seat("agent", "a"))
        }),
        Hold::Live(live("hold-2", who("bo"), seat("agent", "a/x"))),
        gone(
            "hold-3",
            "cy",
            "a/y",
            Ending::Lapse(kernel::shape::seats::Lapse::Lease),
        ),
        gone("hold-4", "dee", "a/z", Ending::Release),
    ];
    space.state.facts.extend(holds.into_iter().map(|hold| {
        let (Hold::Live(Live { id, .. }) | Hold::Ended(kernel::shape::seats::Ended { id, .. })) =
            hold.clone();
        (id, Fact::Hold(hold))
    }));
    let mut into = Answers::default();
    let regions = [
        prefix.clone(),
        Region::Seat(seat("agent", "a/x")),
        Region::Seat(seat("agent", "a")),
    ];
    let mut asked = vec![Question::Overlapping(prefix.clone())];
    asked.extend(regions.iter().cloned().map(Question::Begun));
    for question in &asked {
        answer(&space, &mut Handed::new(), question, &mut into).unwrap();
    }

    let met: Option<Vec<&str>> = into.get::<kind::Overlapping>(&prefix).map(|holds| {
        holds
            .iter()
            .map(|hold| match hold {
                Hold::Live(live) => live.id.0.as_str(),
                Hold::Ended(ended) => ended.id.0.as_str(),
            })
            .collect()
    });
    assert_eq!(met, Some(vec!["hold-1", "hold-2", "hold-3"]));
    let begun: Vec<Option<u64>> = regions
        .iter()
        .map(|region| into.get::<kind::Begun>(region).copied())
        .collect();
    assert_eq!(begun, [Some(1), Some(1), Some(0)]);
}

/// Returns a space where ana and bo register their agents' seats, ana binds `review/space` as
/// `agent/ana`, bo sends `x` to `agent/ana` and `y` to `review/space` with a deadline of 30, and
/// ana takes both: `task-1` under her registration and `task-2` under her binding.
fn held_under_two() -> Kernel {
    use crate::kernel::tests::{after, unlined};
    after(
        &unlined(),
        &[
            serde_json::json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
            serde_json::json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "review", "declaration": {"eligible": "any"}}),
            serde_json::json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
            serde_json::json!({"do": "act", "act": "take", "by": "bo", "as": null, "seat": "agent/bo"}),
            serde_json::json!({"do": "act", "act": "take", "by": "ana", "as": "agent/ana", "seat": "review/space"}),
            serde_json::json!({"do": "act", "act": "send", "by": "bo", "as": "agent/bo", "to": "agent/ana", "content": "x"}),
            serde_json::json!({"do": "act", "act": "send", "by": "bo", "as": "agent/bo", "to": "review/space", "content": "y", "deadline": 30}),
            serde_json::json!({"do": "act", "act": "take", "by": "ana", "as": "agent/ana", "task": "task-1"}),
            serde_json::json!({"do": "act", "act": "take", "by": "ana", "as": "agent/ana", "task": "task-2"}),
        ],
    )
}

/// Returns the id of the live hold whose region is the seat `role/point`.
fn hold_of(space: &Kernel, role: &str, point: &str) -> Id {
    space
        .state
        .facts
        .values()
        .filter_map(super::facts::as_hold)
        .find_map(|hold| match hold {
            Hold::Live(live) if live.region == Region::Seat(seat(role, point)) => {
                Some(live.id.clone())
            }
            Hold::Live(_) | Hold::Ended(_) => None,
        })
        .unwrap()
}

/// The driver answers the tasks held under a hold with those whose custody's source it is, and
/// no task held under another.
///
/// Scenario: ana holds `task-1` under her registration of `agent/ana` and `task-2` under her
/// binding of `review/space` (§3.3, rule 5; §4.4). The driver is asked the tasks held under each.
///
/// Expected behavior:
/// - under the registration, `task-1` alone;
/// - under the binding, `task-2` alone.
#[test]
fn the_tasks_held_under_a_hold_are_those_whose_custody_s_source_it_is() {
    let space = held_under_two();
    let ids = |under: &Id| {
        let mut into = Answers::default();
        answer(
            &space,
            &mut Handed::new(),
            &Question::Sourced(under.clone()),
            &mut into,
        )
        .unwrap();
        into.get::<kind::Sourced>(under).map(|tasks| {
            tasks
                .iter()
                .map(|found| kernel::saying::task::id(found).0.clone())
                .collect::<Vec<_>>()
        })
    };

    let registration = ids(&hold_of(&space, "agent", "ana"));
    let binding = ids(&hold_of(&space, "review", "space"));

    assert_eq!(registration, Some(vec!["task-1".to_owned()]));
    assert_eq!(binding, Some(vec!["task-2".to_owned()]));
}

/// The driver answers the last work under a hold as the kernel's fold keeps it, and none for a
/// hold under which no work came.
///
/// Scenario: a space where ana registers `agent/ana` and bo `agent/bo`; `team` states a lease of
/// 100 that work breaks, and `agent/ana` binds `team/x`; at 20 ana sends `x` to bo as `agent/ana`
/// in the capacity of that binding (§3.2, work under a hold). The driver is asked the last work
/// under the binding and under ana's registration.
///
/// Expected behavior:
/// - under the binding, 20;
/// - under the registration, none.
#[test]
fn the_last_work_under_a_hold_is_answered_as_the_fold_keeps_it() {
    use crate::kernel::tests::{after, unlined};
    let mut space = after(
        &unlined(),
        &[
            serde_json::json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
            serde_json::json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "team", "declaration": {"eligible": "any", "lease": 100}}),
            serde_json::json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
            serde_json::json!({"do": "act", "act": "take", "by": "bo", "as": null, "seat": "agent/bo"}),
            serde_json::json!({"do": "act", "act": "take", "by": "ana", "as": "agent/ana", "seat": "team/x"}),
        ],
    );
    let binding = hold_of(&space, "team", "x");
    space.now = Time(20);
    let input = serde_json::json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "agent/bo", "content": "x", "capacity": binding.0});
    let taken = crate::kernel::step::<kernel::admit::Admit>(space, input.as_object().unwrap());
    let Ok(Built::Answered((space, _))) = taken else {
        panic!("the send was not taken: {taken:?}");
    };
    let worked = |under: &Id| {
        let mut into = Answers::default();
        answer(
            &space,
            &mut Handed::new(),
            &Question::Worked(under.clone()),
            &mut into,
        )
        .unwrap();
        into.get::<kind::Worked>(under).copied()
    };

    assert_eq!(worked(&binding), Some(Some(Time(20))));
    assert_eq!(worked(&hold_of(&space, "agent", "ana")), Some(None));
}

/// Among several bindings of the seat acted as that cover the seat named as a capacity, the chain
/// names the one of exactly that seat, and else the one taken first, whatever their ids.
///
/// Scenario: ana registers `agent/ana` by `hold-0`, and `agent/ana` binds, of `team`, the seat
/// `a/x` by `hold-5`, taken at revision 5, and the prefix `a` by `hold-1`, taken at revision 1; in
/// a second space alike, `agent/ana` binds the prefix `a` by `hold-1`, taken at revision 3, and by
/// `hold-9`, taken at revision 2; in a third, the prefix `a` by `hold-1`, taken at revision 1, and
/// the prefix `a/x`, the region a take of `team/a/x` covers where `team` matches by prefix, by
/// `hold-7`, taken at revision 7 (§2; §3.1). The driver answers ana's chain at `agent/ana` in the
/// capacity of the seat `team/a/x` in each.
///
/// Expected behavior:
/// - with a binding of exactly `team/a/x`, the chain names `hold-5`;
/// - with two that only cover it, the chain names `hold-9`, taken first;
/// - with one taken of exactly `team/a/x` by prefix, the chain names `hold-7`.
#[test]
fn among_bindings_that_cover_a_seat_the_chain_names_the_exact_one_else_the_first_taken() {
    let ana = seat("agent", "ana");
    let prefix = Region::Prefix {
        space: kernel::shape::ledger::Space(Name("kit".to_owned())),
        role: Name("team".to_owned()),
        prefix: Name("a".to_owned()),
    };
    let bound = |id: &str, region: &Region, taken: u64| Live {
        region: region.clone(),
        taken: kernel::shape::ledger::Revision(taken),
        ..live(id, Holder::Seat(ana.clone()), seat("team", "a/x"))
    };
    let named = |holds: Vec<Live>| {
        let Ok(Built::Answered(mut space)) = new(&Map::new()) else {
            panic!("no space");
        };
        let registration = live("hold-0", Holder::Principal(principal()), ana.clone());
        for hold in holds.into_iter().chain([registration]) {
            space
                .state
                .facts
                .insert(hold.id.clone(), Fact::Hold(Hold::Live(hold)));
        }
        let key = (
            principal(),
            ana.clone(),
            Some(Capacity::Seat(seat("team", "a/x"))),
        );
        let question = Question::Chain(key.clone());
        let mut into = Answers::default();
        answer(&space, &mut Handed::new(), &question, &mut into).unwrap();
        let found: Option<Chain> = into.get::<kind::Chain>(&key).cloned().flatten();
        found
            .and_then(|chain| chain.binding)
            .map(|binding| binding.id.0)
    };

    let exact = named(vec![
        bound("hold-5", &Region::Seat(seat("team", "a/x")), 5),
        bound("hold-1", &prefix, 1),
    ]);
    let covering = named(vec![
        bound("hold-1", &prefix, 3),
        bound("hold-9", &prefix, 2),
    ]);

    let under = Region::Prefix {
        space: kernel::shape::ledger::Space(Name("kit".to_owned())),
        role: Name("team".to_owned()),
        prefix: Name("a/x".to_owned()),
    };
    let exact_by_prefix = named(vec![
        bound("hold-1", &prefix, 1),
        bound("hold-7", &under, 7),
    ]);

    assert_eq!(exact, Some("hold-5".to_owned()));
    assert_eq!(covering, Some("hold-9".to_owned()));
    assert_eq!(exact_by_prefix, Some("hold-7".to_owned()));
}

/// The driver answers that a seat is offered to a principal only for the seat and the principal
/// an assign named, together.
///
/// Scenario: a space where the owner declared `desk`, whose seats are no agent's, eligible to its
/// declarer and to whom it or the owner offers, and assigned `desk/front` to bo (§3.2; §3.3, rule
/// 1). The driver is asked whether `desk/front` is offered to bo, whether `desk/back` is, and
/// whether `desk/front` is offered to cy.
///
/// Expected behavior:
/// - `desk/front` to bo: yes;
/// - `desk/back` to bo: no;
/// - `desk/front` to cy: no.
#[test]
fn a_seat_is_offered_to_a_principal_only_as_an_assign_named_both() {
    use crate::kernel::tests::{after, unlined};
    let space = after(
        &unlined(),
        &[
            serde_json::json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "desk", "declaration": {"eligible": "registrant"}}),
            serde_json::json!({"do": "act", "act": "assign", "by": "owner", "as": null, "seat": "desk/front", "to": "bo"}),
        ],
    );
    let offered = |at: &str, to: &str| {
        let key = (seat("desk", at), Principal(Name(to.to_owned())));
        let mut into = Answers::default();
        answer(
            &space,
            &mut Handed::new(),
            &Question::Offered(key.clone()),
            &mut into,
        )
        .unwrap();
        into.get::<kind::Offered>(&key).copied()
    };

    assert_eq!(offered("front", "bo"), Some(true));
    assert_eq!(offered("back", "bo"), Some(false));
    assert_eq!(offered("front", "cy"), Some(false));
}
