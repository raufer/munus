// SPDX-License-Identifier: Apache-2.0
//! The driver's answers to the chain in a capacity and to the holds a seat holds.

use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{Fact, Generation, Id, Name, Time};
use kernel::shape::parties::{Capacity, Principal};
use kernel::shape::seats::{Ending, Hold, Holder, Live, Region, Seat, Token};
use serde_json::Map;

use super::{Handed, answer};
use crate::driver::Built;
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
        generation: Generation(1),
        token: Token {
            generation: Generation(1),
            revision: None,
        },
        began: Time(0),
        renewed: Time(0),
        source: None,
    }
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
/// that seat; a turn of another incarnation, an ended one or one at another seat is none.
///
/// Scenario: a space where ana registers `agent/ana` by `hold-1` at incarnation 1, and turns are
/// kept under `hold-1`: `old` at incarnation 0, `there` at `agent/bo`, and `done`, ended by its
/// `attend`; then `now`, open at `agent/ana` at incarnation 1 (§4.6, §10).
///
/// Expected behavior:
/// - before `now` is kept, the driver answers that `hold-1` has no turn open at `agent/ana`;
/// - once it is, it answers `now`.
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
    let open = |named: &str, incarnation: u64, at: &Seat| Open {
        name: Name(named.to_owned()),
        registration: Id("hold-1".to_owned()),
        incarnation: Generation(incarnation),
        seat: at.clone(),
        opened: Time(0),
        fetched: Vec::new(),
    };
    let done = Turn::Ended(Ended {
        name: Name("done".to_owned()),
        registration: Id("hold-1".to_owned()),
        incarnation: Generation(1),
        seat: ana.clone(),
        opened: Time(0),
        fetched: Vec::new(),
        ended: Time(0),
        by: By::Attend(kernel::shape::ledger::Revision(1)),
    });
    for turn in [
        Turn::Open(open("old", 0, &ana)),
        Turn::Open(open("there", 1, &seat("agent", "bo"))),
        done,
    ] {
        space
            .state
            .turns
            .insert(kernel::saying::turn::key(&turn), turn);
    }
    let asked = |space: &Kernel| {
        let key = (Id("hold-1".to_owned()), ana.clone());
        let mut into = Answers::default();
        answer(
            space,
            &mut Handed::new(),
            &Question::OpenTurn(key.clone()),
            &mut into,
        )
        .map(|()| into.get::<kind::OpenTurn>(&key).cloned())
    };

    let before = asked(&space);
    let now = Turn::Open(open("now", 1, &ana));
    space
        .state
        .turns
        .insert(kernel::saying::turn::key(&now), now);
    let after = asked(&space);

    assert_eq!(before, Ok(Some(None)));
    assert_eq!(after, Ok(Some(Some(Name("now".to_owned())))));
}
