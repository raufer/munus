// SPDX-License-Identifier: Apache-2.0
//! Who reads a gated act and the draw it holds (§5, §8.3): its author, as the seat it acted as.

use munus_kernel::project::{Project, Read, Reader, Seen, Thing};
use munus_kernel::shape::act::{Ending, Gated};
use munus_kernel::shape::ask::{Answers, NotBuilt, kind};
use munus_kernel::shape::ledger::{Amount, Budget, Carried, Id, Meter, Time};
use munus_kernel::shape::parties::Credential;
use munus_kernel::time::gated::{ended, passed};

use crate::talk::{converse, kinds, line, name, seat, sending};
use crate::time::waits::waiting;

/// Returns `who`'s read of `of`, as its agent's seat, in no capacity.
fn read(who: &str, of: Thing) -> Read {
    Read {
        reader: Reader {
            credential: Credential(who.to_owned()),
            seat: seat("agent", who),
            capacity: None,
        },
        of,
    }
}

/// The world of ana's send to bo, where `gated-1` is `gated`, `gated-9` is no gated act and no
/// task, and `gated-1` holds 4 on `money`, drawn on `parent-1`.
fn world(gated: Gated) -> Answers {
    let mut world = sending(vec![line("repeats")], 0);
    world.put::<kind::Gated>(Id("gated-1".to_owned()), Some(gated));
    world.put::<kind::Gated>(Id("gated-9".to_owned()), None);
    world.put::<kind::Chain>(
        (crate::talk::principal("cy"), seat("agent", "cy"), None),
        None,
    );
    for id in ["gated-1", "gated-9"] {
        world.put::<kind::Task>(Id(id.to_owned()), None);
        world.put::<kind::Budget>((Id(id.to_owned()), Meter(name("money"))), Some(held()));
    }
    world
}

/// The draw `gated-1` holds while it waits: 4 on `money`, drawn on `parent-1`.
fn held() -> Carried {
    Carried {
        carrier: Id("gated-1".to_owned()),
        budget: Budget {
            meter: Meter(name("money")),
            amount: Amount(4),
            drawn_on: Some(Id("parent-1".to_owned())),
        },
        open: true,
        allotted: Amount(0),
        used: Amount(0),
        overrun: false,
    }
}

/// A gated act's author reads it whole, in the seat it acted as; nothing where no gated act has the
/// id read; and any other reader stops as not built.
///
/// Scenario: `gated-1`, ana's send to bo, waits; ana, its author, reads it as `agent/ana` and reads
/// `gated-9`, which does not exist; cy, who attends no seat of the world, reads `gated-1` (§5:
/// until it passes, only its author and those whose record would let it pass see it; §8.3).
///
/// Expected behavior:
/// - ana's read asks, by kind, `Principal`, then `Chain` and `Gated`, and sees the act whole;
/// - she sees nothing of `gated-9`;
/// - cy's read stops as not built, as one by a reader that does not attend the seat it reads as.
#[test]
fn a_gated_act_s_author_reads_it_whole_and_nothing_where_none_is() {
    let world = world(Gated::Waiting(waiting()));

    let (seen, rounds) =
        converse::<Project>(&read("ana", Thing::Gated(Id("gated-1".to_owned()))), &world);
    let (missing, _) =
        converse::<Project>(&read("ana", Thing::Gated(Id("gated-9".to_owned()))), &world);
    let (by_cy, _) =
        converse::<Project>(&read("cy", Thing::Gated(Id("gated-1".to_owned()))), &world);

    assert_eq!(kinds(&rounds), ["Principal", "Chain Gated"]);
    assert_eq!(seen, Ok(Seen::Gated(Gated::Waiting(waiting()))));
    assert_eq!(missing, Ok(Seen::Nothing));
    assert_eq!(
        by_cy,
        Err(NotBuilt(
            "a reader that does not attend the seat it reads as"
        ))
    );
}

/// A reader that attends its seat and is not a gated act's author stops as not built at it.
///
/// Scenario: `gated-1`, ana's send to bo, waits; bo, who attends `agent/bo`, reads it (§5, §8.3).
///
/// Expected behavior:
/// - bo's read stops as not built, as one by a reader of a gated act that is not its author.
#[test]
fn a_reader_of_a_gated_act_that_is_not_its_author_stops_as_not_built() {
    let mut world = world(Gated::Waiting(waiting()));
    world.put::<kind::Chain>(
        (crate::talk::principal("bo"), seat("agent", "bo"), None),
        Some(munus_kernel::shape::parties::Chain {
            registration: crate::talk::registration("bo", &seat("agent", "bo"), 3),
            binding: None,
        }),
    );

    let (by_bo, _) =
        converse::<Project>(&read("bo", Thing::Gated(Id("gated-1".to_owned()))), &world);

    assert_eq!(
        by_bo,
        Err(NotBuilt("a reader of a gated act that is not its author"))
    );
}

/// The author reads the draw its gated act holds while it waits and once it ended without
/// passing, and nothing once it passed, when its task carries the draw.
///
/// Scenario: `gated-1` holds 4 on `money`, drawn on `parent-1`; in turn it waits, it has ended,
/// expired at 0, and it has passed at 0; ana, its author, reads its budget on `money` (§1.5: a gated
/// send holds what it drew while it waits; at its pass each task that opens carries its part).
///
/// Expected behavior:
/// - while it waits, and once it ended, she sees the draw whole;
/// - once it passed, she sees nothing.
#[test]
fn the_author_reads_the_draw_its_gated_act_holds_until_it_passes() {
    let budget = || Thing::Budget(Id("gated-1".to_owned()), Meter(name("money")));
    let seen = |gated| converse::<Project>(&read("ana", budget()), &world(gated)).0;

    assert_eq!(seen(Gated::Waiting(waiting())), Ok(Seen::Budget(held())));
    assert_eq!(
        seen(Gated::Ended(ended(waiting(), Time(0), Ending::Expired))),
        Ok(Seen::Budget(held()))
    );
    assert_eq!(
        seen(Gated::Passed(passed(waiting(), Time(0)))),
        Ok(Seen::Nothing)
    );
}
