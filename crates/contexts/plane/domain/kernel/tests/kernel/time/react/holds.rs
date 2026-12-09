// SPDX-License-Identifier: Apache-2.0
//! Step 1 of the courier's pass (§8.2): the ends of holds by lease or term, each returning what
//! was in hand to its seat, in the order of the takes that began them, each the same entry as an
//! act records of the same end on its way (§8.1, step 4).

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::saying::task::{self, Position};
use munus_kernel::shape::ledger::{Entry, Time};
use munus_kernel::shape::seats::Hold;

use super::{end, ends, leased, registration};
use crate::saying::acts::{one, send};
use crate::talk::seat;

/// A hold whose lease ran out ends at the courier's pass, each in the order of the takes that
/// began them, and what was in hand under it returns to its seat.
///
/// Scenario: under a lease of 10 that work breaks, ana and then bo registered their agents' seats
/// at 0; ana sent bo `task-1` and bo took it, both at 0; the courier passes at 15 (§3.2; §3.3,
/// rule 5; §5; §8.2, step 1).
///
/// Expected behavior:
/// - the pass records the plane's `end` of ana's registration and then of bo's, each `lapsed`, due
///   at 10 and recorded at 15, and nothing else;
/// - `task-1` is back with the plane at bo's seat, waiting.
#[test]
fn a_hold_whose_lease_ran_out_ends_at_the_pass_in_the_order_of_the_takes_and_returns_its_tasks() {
    let mut world = leased(10, None, &["ana", "bo"]);
    let (ana, bo) = (registration(&world, "ana"), registration(&world, "bo"));
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    let before = world.state.entries.len();
    world.now = Time(15);

    let reacted = world.react().expect("a pass built");

    assert_eq!(
        ends(&world, before),
        [end("lapsed", 10, 15, &ana), end("lapsed", 10, 15, &bo)]
    );
    assert_eq!(reacted.due.len(), 2);
    let back = world.task(&one()).expect("task-1");
    assert_eq!(task::position(back), Position::Waiting);
}

/// A hold ends at the first of its ends, and at its lease's where its lease and its term end at
/// one instant.
///
/// Scenario: under a lease of 10 that work breaks, bo registered his agent's seat at 0, under a
/// term of 5, of 10 and of 20 in turn; the courier passes at 25 (§3.2; §5; §8.2, step 1). What
/// varies is the term.
///
/// Expected behavior:
/// - the pass records one `end` of bo's registration: `expired` due at 5 under a
///   term of 5; `lapsed` due at 10 under a term of 10 and under one of 20.
#[test]
fn a_hold_ends_at_the_first_of_its_ends_and_at_its_lease_s_where_both_end_at_one_instant() {
    for (term, word, due) in [(5, "expired", 5), (10, "lapsed", 10), (20, "lapsed", 10)] {
        let mut world = leased(10, Some(term), &["bo"]);
        let bo = registration(&world, "bo");
        let before = world.state.entries.len();
        world.now = Time(25);

        world.react().expect("a pass built");

        assert_eq!(
            ends(&world, before),
            [end(word, due, 25, &bo)],
            "a term of {term}"
        );
    }
}

/// Holds whose ends fall due in one pass end in the order of the takes that began them, whatever
/// the order of their ids.
///
/// Scenario: under a lease of 10 that work breaks, twelve principals registered their agents'
/// seats at 0, one after another, so that their holds' ids, `hold-1` to `hold-12`, do not sort as
/// their takes do; the courier passes at 15 (§8.2: "Within one kind, reactions follow the order of
/// the revisions that made the facts").
///
/// Expected behavior:
/// - the pass records twelve `end`s, one of each registration, in the order of
///   the takes.
#[test]
fn holds_that_end_in_one_pass_end_in_the_order_of_their_takes_whatever_their_ids() {
    let agents: Vec<String> = (1..=12).map(|n| format!("p{n}")).collect();
    let named: Vec<&str> = agents.iter().map(String::as_str).collect();
    let mut world = leased(10, None, &named);
    let taken: Vec<_> = named.iter().map(|who| registration(&world, who)).collect();
    let before = world.state.entries.len();
    world.now = Time(15);

    world.react().expect("a pass built");

    let ended: Vec<_> = ends(&world, before)
        .into_iter()
        .map(|(_, _, _, effects)| effects[0].fact.clone())
        .collect();
    assert_eq!(ended, taken);
}

/// Holds that end in one pass end in the order of their takes' bookmarks, the generation first,
/// as tasks end in the order of the bookmarks of the entries that made them.
///
/// Scenario: under a lease of 10 that work breaks, ana and then bo registered their agents' seats
/// at 0; ana's registration is then put back as shown under a token of the space's generation 2,
/// so that the generations of the two takes order them otherwise than their revisions do, which
/// no ledger makes, since a restore ends every hold made under an earlier generation; the courier
/// passes at 15 (§1.1: "Pairs are ordered by the generation first"; §8.2; §9, clause 4).
///
/// Expected behavior:
/// - the pass records the `end` of bo's registration, then of ana's.
#[test]
fn holds_that_end_in_one_pass_end_in_the_order_of_their_takes_by_generation_first() {
    use munus_kernel::shape::ledger::{Fact, Generation};
    let mut world = leased(10, None, &["ana", "bo"]);
    let (ana, bo) = (registration(&world, "ana"), registration(&world, "bo"));
    let Some(Fact::Hold(Hold::Live(mut later))) = world.state.facts.get(&ana).cloned() else {
        panic!("ana's live registration");
    };
    later.token.generation = Generation(2);
    let facts = [Fact::Hold(Hold::Live(later))];
    world.state = munus_kernel::ledger::state::stated(core::mem::take(&mut world.state), &facts);
    let before = world.state.entries.len();
    world.now = Time(15);

    world.react().expect("a pass built");

    let ended: Vec<_> = ends(&world, before)
        .into_iter()
        .map(|(_, _, _, effects)| effects[0].fact.clone())
        .collect();
    assert_eq!(ended, [bo, ana]);
}

/// The end of a hold recorded by the courier is the very entry an act records of it on its way,
/// but for its place in the order: its id is derived from the hold and the space's generation.
///
/// Scenario: under a lease of 10 that work breaks, bo registered his agent's seat at 0. At 15,
/// in one space, the courier passes; in another, bo releases a task he does not hold as his
/// agent's seat, an act that names his chain and so records first what fell due on it (§8.1, step
/// 4; §8.2).
///
/// Expected behavior:
/// - each records one `end` of bo's registration, and the two are the same in
///   all but their revision: id, time, author, act, what it states, its outcome and its effects.
#[test]
fn the_end_of_a_hold_at_the_pass_is_the_entry_an_act_records_of_it_on_its_way() {
    let mut passed = leased(10, None, &["bo"]);
    let mut acted = passed.clone();
    passed.now = Time(15);
    acted.now = Time(15);

    let reacted = passed.react().expect("a pass built");
    let came = acted.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );

    assert!(matches!(came, Ok(Err(_))), "{came:?}");
    let on_its_way = acted.state.entries.last().cloned().expect("an end");
    assert_eq!(reacted.due.len(), 1);
    assert_eq!(but_its_place(&reacted.due[0]), but_its_place(&on_its_way));
}

/// An entry with its revision set apart.
fn but_its_place(entry: &Entry) -> Entry {
    Entry {
        revision: munus_kernel::shape::ledger::Revision(0),
        ..entry.clone()
    }
}
