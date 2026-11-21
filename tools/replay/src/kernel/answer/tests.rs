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
