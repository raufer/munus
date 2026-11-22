// SPDX-License-Identifier: Apache-2.0
//! A set's deadline and what follows its close (§4.7, §8.1, step 4; §8.2, steps 5 and 6): the set
//! closes `expired` on an act's way; a late answer of a copy is kept in its set's tally; a close on
//! which an act waits stops; its sender reads it; and the questions a set's acts name at once.

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::project::{Seen, Thing};
use munus_kernel::shape::act::{Gated, Waits};
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Fact, Outcome, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::saying::{Ending, Line, Rest, Set, SetDefault};
use munus_kernel::shape::task::{Canceled, Ending as Ended};

use super::{completes, ended, id, lined, review, set, takes, under};
use crate::saying::acts::{AGENTS, bare, refusal};
use crate::saying::world::World;
use crate::talk::{gated, kinds, principal, seat};

/// A set whose deadline has come on an act's way on a copy closes `expired` first, with its
/// default, and its copies end at the close, `canceled`, or, detached, `expired` at the deadline.
///
/// Scenario: two spaces where cy sent two copies to `review/space` under `one` with the deadline
/// 1000, with `rest: cancel` in one and `rest: detach` in the other; at 1000, ana takes `task-1`, a
/// copy, which names its set (§4.7; §8.1, step 4; §8.2, steps 5 and 6).
///
/// Expected behavior:
/// - the take is refused `closed`, after the plane's `close` of `set-1` `expired`, due at 1000, and
///   the `end` of each copy;
/// - `set-1` is closed `expired` with its default `stop`;
/// - under `cancel` each copy ended `canceled` at the close, its `end` due at the act's time;
/// - under `detach` each copy ended `expired`, its `end` due at the set's deadline.
#[test]
fn a_set_whose_deadline_came_closes_expired_on_an_act_s_way_and_ends_its_copies() {
    for (rest, ending, said) in [
        (Rest::Cancel, Ended::Canceled(Canceled::Close), "canceled"),
        (Rest::Detach, Ended::Expired, "expired"),
    ] {
        let mut world = under(Line::One, rest);
        world.now = Time(1_000);

        let took = world.act(
            "ana",
            Some(seat("agent", "ana")),
            Stated::Take(Taking::Task(id("task-1"))),
        );

        assert_eq!(took, Ok(Err(refusal("closed"))), "{rest:?}");
        let fell: Vec<(String, Vec<Said>, Outcome)> = world.state.entries
            [world.state.entries.len() - 3..]
            .iter()
            .map(|entry| {
                (
                    format!("{:?}", entry.act),
                    entry.declared.said.clone(),
                    entry.outcome,
                )
            })
            .collect();
        assert_eq!(
            fell,
            [
                (
                    format!(
                        "{:?}",
                        munus_kernel::shape::act::Act::Reaction(Reaction::Close)
                    ),
                    vec![bare("expired")],
                    Outcome::Applied { due: Time(1_000) },
                ),
                (
                    format!(
                        "{:?}",
                        munus_kernel::shape::act::Act::Reaction(Reaction::End)
                    ),
                    vec![bare(said)],
                    Outcome::Applied { due: Time(1_000) },
                ),
                (
                    format!(
                        "{:?}",
                        munus_kernel::shape::act::Act::Reaction(Reaction::End)
                    ),
                    vec![bare(said)],
                    Outcome::Applied { due: Time(1_000) },
                ),
            ],
            "{rest:?}"
        );
        let Some(Set::Closed(closed)) = set(&world, &id("set-1")) else {
            panic!("no set closed under {rest:?}");
        };
        assert_eq!(closed.ending, Ending::Expired(SetDefault::Stop));
        for copy in ["task-1", "task-2"] {
            assert_eq!(ended(&world, &id(copy)), Some(ending), "{rest:?}");
        }
    }
}

/// An answer of a copy that ended keeps its principal in its set's `late`, and counts for nothing.
///
/// Scenario: cy sent two copies to `review/space` under `one`; ana takes `task-1` and completes it,
/// which closes the set and ends `task-2` at the close; then bo, who holds `review/space`, answers
/// `task-2` (§4.5, §4.7).
///
/// Expected behavior:
/// - bo's answer records one entry, `answer` stating `late`;
/// - `set-1` keeps bo as late, counted ana alone, and is still closed `completed`.
#[test]
fn a_late_answer_of_a_copy_is_kept_in_its_set_s_late() {
    let mut world = under(Line::One, Rest::Cancel);
    takes(&mut world, "ana", "task-1");
    completes(&mut world, "ana", "task-1").unwrap().unwrap();

    let answered = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Answer(id("task-2")),
    );

    assert_eq!(
        crate::saying::acts::words(&answered),
        [(munus_kernel::shape::act::Act::Answer, vec![bare("late")])]
    );
    let Some(Set::Closed(closed)) = set(&world, &id("set-1")) else {
        panic!("no set closed");
    };
    assert_eq!(closed.tally.late, [principal("bo")]);
    assert_eq!(closed.tally.counted, [principal("ana")]);
    assert_eq!(closed.ending, Ending::Completed);
}

/// An answer of a copy refused `not_custodian` keeps nothing in its set; one that comes as the set
/// closes at its deadline on the answer's way is late, and is kept in the set as that close left it.
///
/// Scenario: cy sent two copies to `review/space` under `one`, its deadline 1000; di, who holds
/// neither `task-2` nor its seat, answers it; then at 1000 bo, who holds `review/space`, answers it,
/// and the set's deadline comes on the way (§4.5, §4.7; §8.1, step 4).
///
/// Expected behavior:
/// - di's answer is refused `not_custodian`, and `set-1` stays open with nothing late;
/// - bo's answer records the plane's `close` of `set-1` `expired`, the `end` of each copy, and its
///   own `answer` stating `late`;
/// - `set-1` is closed `expired` with bo late.
#[test]
fn a_refused_answer_keeps_nothing_and_one_late_on_the_close_s_way_is_kept_as_the_close_left_it() {
    let mut world = under(Line::One, Rest::Cancel);

    let stranger = world.act(
        "di",
        Some(seat("agent", "di")),
        Stated::Answer(id("task-2")),
    );
    let before = set(&world, &id("set-1"));
    world.now = Time(1_000);
    let answered = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Answer(id("task-2")),
    );

    assert_eq!(stranger, Ok(Err(refusal("not_custodian"))));
    let Some(Set::Open(open)) = before else {
        panic!("no set open");
    };
    assert_eq!(open.tally.late, Vec::new());
    assert_eq!(
        crate::saying::acts::words(&answered),
        [
            (
                munus_kernel::shape::act::Act::Reaction(Reaction::Close),
                vec![bare("expired")]
            ),
            (
                munus_kernel::shape::act::Act::Reaction(Reaction::End),
                vec![bare("canceled")]
            ),
            (
                munus_kernel::shape::act::Act::Reaction(Reaction::End),
                vec![bare("canceled")]
            ),
            (munus_kernel::shape::act::Act::Answer, vec![bare("late")]),
        ]
    );
    let Some(Set::Closed(closed)) = set(&world, &id("set-1")) else {
        panic!("no set closed");
    };
    assert_eq!(closed.ending, Ending::Expired(SetDefault::Stop));
    assert_eq!(closed.tally.late, [principal("bo")]);
}

/// A cancel of a set whose deadline came closes it `expired` on its way, and is refused `closed`;
/// one made as another seat of its sender's principal stops as not built.
///
/// Scenario: cy sent two copies to `review/space` under `one`, its deadline 1000; cy registers a
/// second agent's seat, `agent/cy2`, and cancels `set-1` as it; then at 1000 cy cancels `set-1` as
/// `agent/cy` (§4.7; §8.1, step 4; §2, an act is made as the seat it names).
///
/// Expected behavior:
/// - the cancel as `agent/cy2` stops as an act on a set made as another seat than it was sent as;
/// - the cancel at 1000 is refused `closed`, after the plane's `close` of `set-1` `expired`;
/// - `set-1` is closed `expired`, not `canceled`.
#[test]
fn a_cancel_of_a_set_whose_deadline_came_is_refused_closed_and_another_seat_s_stops() {
    let mut world = under(Line::One, Rest::Cancel);
    let cy2 = seat("agent", "cy2");
    world.must(
        "cy",
        None,
        Stated::Take(Taking::Seat(munus_kernel::seats::take::Take {
            seat: cy2.clone(),
            incarnation: None,
        })),
    );
    let cancel = || Stated::Cancel(munus_kernel::acts::Canceling::Set(id("set-1")));

    let other = world.act("cy", Some(cy2), cancel());
    world.now = Time(1_000);
    let late = world.act("cy", Some(seat("agent", "cy")), cancel());

    assert_eq!(
        other,
        Err(NotBuilt(
            "an act on a set made as a seat other than the one it was sent as"
        ))
    );
    assert_eq!(late, Ok(Err(refusal("closed"))));
    let Some(Set::Closed(closed)) = set(&world, &id("set-1")) else {
        panic!("no set closed");
    };
    assert_eq!(closed.ending, Ending::Expired(SetDefault::Stop));
    assert_eq!(
        world
            .state
            .entries
            .iter()
            .rev()
            .nth(2)
            .map(|entry| entry.act),
        Some(munus_kernel::shape::act::Act::Reaction(Reaction::Close))
    );
}

/// A close of a set on which an act waits stops as not built: what follows is its default's.
///
/// Scenario: cy sent two copies to `review/space` under `one`, and the space holds a gated act that
/// waits on the close of `set-1`; ana takes `task-1` and completes it, which would close the set
/// (§4.7; §5, an act gated after a set's close).
///
/// Expected behavior:
/// - the completion stops as a close of a set on which an act waits;
/// - `set-1` stays open.
#[test]
fn a_close_of_a_set_on_which_an_act_waits_stops_as_not_built() {
    let mut world = under(Line::One, Rest::Cancel);
    let Gated::Waiting(mut waiting) = gated("gated-1") else {
        panic!("no gated act waiting");
    };
    waiting.waits = Waits::Set(id("set-1"));
    world
        .state
        .facts
        .insert(id("gated-1"), Fact::Gated(Gated::Waiting(waiting)));
    takes(&mut world, "ana", "task-1");

    let closing = completes(&mut world, "ana", "task-1");

    assert_eq!(
        closing,
        Err(NotBuilt(
            "a close of a set on which an act waits, which its default decides (§4.7, §5)"
        ))
    );
    assert!(matches!(set(&world, &id("set-1")), Some(Set::Open(_))));
}

/// A set is read by its sender, as the seat it sent as, as the space holds it.
///
/// Scenario: cy sent two copies to `review/space` under `one`; cy reads `set-1` as `agent/cy`
/// (§8.3, a fact's stakeholders; §4.7).
///
/// Expected behavior:
/// - cy sees `set-1` whole, as the space holds it.
#[test]
fn a_set_is_read_by_its_sender() {
    let world = under(Line::One, Rest::Cancel);

    let seen = world.seen("cy", &seat("agent", "cy"), Thing::Set(id("set-1")));

    assert_eq!(seen, Seen::Set(set(&world, &id("set-1")).unwrap()));
}

/// A send under a line names its set's id in its first half, and an act on a copy names the set,
/// its root's copies and what waits on it once the copy is known.
///
/// Scenario: ana and bo bind `review/space`; the rounds of cy's send of two copies there under
/// `one`; then, the send made, the rounds of ana's take of `task-1` (the kernel's two halves; §4.7).
///
/// Expected behavior:
/// - the send's fourth round names the ids of its second copy and of its set, once the address's
///   role is known, beside the turn its registration has open;
/// - the take's fourth round names `Copies`, `Set` and `Waiting` beside the binding's reads.
#[test]
fn a_send_under_a_line_and_an_act_on_a_copy_name_the_set_s_reads_in_their_first_half() {
    let fresh = World::new(&AGENTS, &AGENTS[..2]);

    let sending = fresh.rounds(
        "cy",
        Some(seat("agent", "cy")),
        lined(&review(), 2, Line::One, Rest::Cancel),
    );
    let sent = under(Line::One, Rest::Cancel);
    let taking = sent.rounds(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Take(Taking::Task(id("task-1"))),
    );

    assert_eq!(
        kinds(&sending),
        [
            "Principal",
            "Entry",
            "Chain Role Role Rules Measure Holders Revision Made Made",
            "Made Made OpenTurn"
        ]
    );
    assert_eq!(
        kinds(&taking),
        [
            "Principal",
            "Entry",
            "Chain Role Task Revision",
            "Copies Set Waiting Role Chain"
        ]
    );
}
