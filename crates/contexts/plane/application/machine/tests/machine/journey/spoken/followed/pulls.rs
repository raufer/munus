// SPDX-License-Identifier: Apache-2.0
//! The fixes of a pull's refusals, `not_held` and `fetch_unnamed`: their words, and what comes of an
//! agent that does what they say in each case the kernel gives the code in. A pull is refused
//! whole, so one task that ended while an answer was lost keeps the others from being shown; an
//! agent that does what the fix says is shown them, in the turn it has open, and takes nothing.

use kernel::acts::{Canceling, Releasing, Stated};
use kernel::project::Seen;
use kernel::saying::turn;
use kernel::shape::ledger::{Id, Name};
use kernel::shape::machine::{self, Values};
use kernel::shape::turn::Turn;
use store_suite::Point as Lost;
use wire::{Reason, Refusal};

use super::{His, assert_in_hand, assert_live, at_one_seat, his, ids, landed, release};
use crate::space::{World, agent, declare, register, send, take};

/// The message, the causes and the fix of `not_held` are these words.
///
/// Scenario: the refusal `not_held` as the wire makes it, and its reason. The tests below do what
/// the fix says, so a change to its words is a change to what those tests must do.
///
/// Expected behavior:
/// - its message, its reason's causes and its fix are the texts below, whole.
#[test]
fn the_texts_of_not_held_are_these_words() {
    let refusal = Refusal::not_held();

    assert_eq!(
        (refusal.message(), Reason::NotHeld.causes(), refusal.fix()),
        (
            "The pull names a task that the puller does not have in custody at the seat it pulls at, so it fetched nothing.",
            "The task was never taken; it has ended, as by a `cancel` since an earlier pull whose answer was lost; it was released, or the hold it was taken under ended; another has it, or the puller took it as another seat; it is at another seat than the one pulled at; or its id was mistyped.",
            "Give up a pull of one task. Make a pull of several again in the same turn, a task at a time, giving up each refused.",
        )
    );
}

/// The message, the causes and the fix of `fetch_unnamed` are these words.
///
/// Scenario: the refusal `fetch_unnamed` as the wire makes it, and its reason. The test below does
/// what the fix says.
///
/// Expected behavior:
/// - its message, its reason's causes and its fix are the texts below, whole.
#[test]
fn the_texts_of_fetch_unnamed_are_these_words() {
    let refusal = Refusal::fetch_unnamed();

    assert_eq!(
        (
            refusal.message(),
            Reason::FetchUnnamed.causes(),
            refusal.fix()
        ),
        (
            "The pull names no task.",
            "The list of tasks is empty: the client found no task to show, or expected a pull to fetch whatever waits at the seat, which a pull never does.",
            "Make the pull again naming the tasks it is to fetch, or give it up where there is none.",
        )
    );
}

/// What bo's pull of `fetch` into `turn`, as and at `agent/bo`, comes to: the turn it keeps, or the
/// code it is refused with, by no guard and with no value.
fn pulled(world: &World, turn: &str, fetch: &[&str]) -> Result<(), String> {
    let heard = world.pull("bo", agent("bo"), turn, fetch).unwrap();
    match heard.kept {
        Ok(kept) => {
            assert!(kept.is_some(), "the pull kept nothing");
            Ok(())
        }
        Err(refusal) => {
            let alone = machine::Refusal {
                code: Name(refusal.code.0.clone()),
                rule: None,
                values: Values::None,
            };
            assert_eq!(refusal, alone);
            Err(refusal.code.0)
        }
    }
}

/// Does what the fix of `not_held` says, as bo, whose pull of `fetch` into `turn` was refused: he
/// gives up a pull of one task, and makes one of several again in that turn, a task at a time,
/// giving up each refused.
fn follow(world: &World, turn: &str, fetch: &[&str]) {
    if fetch.len() < 2 {
        return;
    }
    for task in fetch {
        let _given_up = pulled(world, turn, &[task]);
    }
}

/// The tasks that bo's turn, which is open, has fetched, in its order.
fn fetched(his: &His) -> Vec<String> {
    let Seen::Turn { turn, open: true } = &his.turn else {
        panic!("the turn is not open: {:?}", his.turn);
    };
    (turn::fetched(turn).iter())
        .map(|fetched| fetched.task.0.clone())
        .collect()
}

/// The names of the turns that fetched the task `task`.
fn turns_of(world: &World, task: &str) -> Vec<String> {
    (world.shown(task).into_iter())
        .map(|turn| match turn {
            Turn::Open(open) => open.name.0,
            Turn::Ended(ended) => ended.name.0,
        })
        .collect()
}

/// Acts made on the way to a case, each by its maker, as its own seat or in its own name.
type Acts = Vec<(&'static str, bool, Stated)>;

/// A case in which the kernel refuses bo's pull `not_held`.
struct Case {
    /// What became of the task, in words.
    what: &'static str,
    /// The task's id.
    task: &'static str,
    /// What was done before the pull.
    before: Acts,
    /// What was done since an earlier pull of the task, whose answer was lost; nothing, where there
    /// was no such pull.
    since: Acts,
}

/// Each case in which the kernel refuses `not_held` a pull that bo makes as and at `agent/bo`,
/// where he attends that seat still (§4.6). `task-3` is ana's to him on the way, and `task-2` hers
/// to cy; no task is `task-9`.
fn cases() -> Vec<Case> {
    let id = || Id("task-3".to_owned());
    let cancel = || ("ana", true, Stated::Cancel(Canceling::Task(id())));
    let give_back = ("bo", true, Stated::Release(Releasing::Task(id())));
    let case = |what, task, before, since| Case {
        what,
        task,
        before,
        since,
    };
    let took = || ("bo", true, take("task-3"));
    let cy_took = vec![("cy", true, take("task-2"))];
    vec![
        case(
            "waits at his seat, not taken",
            "task-3",
            Vec::new(),
            Vec::new(),
        ),
        case(
            "was canceled after a pull whose answer was lost",
            "task-3",
            vec![took()],
            vec![cancel()],
        ),
        case(
            "was canceled before he took it",
            "task-3",
            vec![cancel()],
            Vec::new(),
        ),
        case(
            "was released by him",
            "task-3",
            vec![took(), give_back],
            Vec::new(),
        ),
        case("is at another's seat", "task-2", Vec::new(), Vec::new()),
        case("is in another's hand", "task-2", cy_took, Vec::new()),
        case("is no task", "task-9", Vec::new(), Vec::new()),
    ]
}

/// The space of [`at_one_seat`] where ana sent `task-3` and `task-4` to `agent/bo` and bo took
/// `task-4`, moved on as `case` says: where the task was pulled before, it was into `u`, with those
/// `beside` it.
fn moved(place: &str, case: Case, beside: &[&str]) -> World {
    let mut world = at_one_seat(place, declare());
    landed(
        &mut world,
        vec![
            ("ana", true, send(agent("bo"), "three")),
            ("ana", true, send(agent("bo"), "four")),
            ("bo", true, take("task-4")),
        ],
    );
    landed(&mut world, case.before);
    if !case.since.is_empty() {
        world.machine.store().inner().arm(Lost::BeforeTheAnswer);
        let fetch = [&[case.task], beside].concat();
        let unsure = world.pull("bo", agent("bo"), "u", &fetch);
        assert!(unsure.is_err(), "the task {}: {unsure:?}", case.what);
    }
    landed(&mut world, case.since);
    world
}

/// An agent at work, refused `not_held`, does what the fix says: it is shown what it has in hand, in
/// the turn it has open, and takes nothing.
///
/// Scenario: bo is at work at `agent/bo`, with the turn `u` open, which fetched `task-1`, and
/// `task-4` in hand, which no turn has shown. In a space of its own for each case of [`cases`], he
/// pulls into `u` the task of the case, alone, and then, in another, with `task-4` after it; and
/// does what the fix says.
///
/// Expected behavior:
/// - each pull is refused `not_held`, by no guard;
/// - the ledger gains nothing, and his registration and `task-1` read as they did before;
/// - `u` is open: where the pull named the one task, it has fetched what it had; where it named
///   `task-4` too, that as well, once;
/// - no other turn has fetched `task-4`;
/// - `task-1` is in his hand.
#[test]
fn an_agent_refused_not_held_is_shown_what_it_has_in_hand_and_takes_nothing() {
    for beside in [&[][..], &["task-4"]] {
        for (at, case) in cases().into_iter().enumerate() {
            let said = format!("the task {}, with {beside:?}", case.what);
            let fetch = [&[case.task], beside].concat();
            let place = format!("followed-pulls-{at}-{}", beside.len());
            let world = moved(&place, case, beside);
            let had = his(&world, "hold-2", "u", None);
            let recorded = ids(&world);

            let refused = pulled(&world, "u", &fetch);
            follow(&world, "u", &fetch);

            assert_eq!(refused, Err("not_held".to_owned()), "{said}");
            assert_eq!(ids(&world), recorded, "{said}");
            let has = his(&world, "hold-2", "u", None);
            assert_eq!(
                (&has.registration, &has.task),
                (&had.registration, &had.task),
                "{said}"
            );
            let mut expected = fetched(&had);
            for shown in beside {
                if !expected.iter().any(|task| task == shown) {
                    expected.push((*shown).to_owned());
                }
                assert_eq!(turns_of(&world, shown), ["u"], "{said}");
            }
            assert_eq!(fetched(&has), expected, "{said}");
            assert_in_hand(&world, "task-1", &said);
        }
    }
}

/// An agent whose task went back to its seat with the registration it was taken under, refused
/// `not_held`, gives the pull up and can take the task again.
///
/// Scenario: bo, at work at `agent/bo` with `task-1` in hand, left his seat and came back, so that
/// `task-1` waits there (§3.3). He pulls it into the turn `v`, and gives the pull up, as the fix
/// says. Then he takes it, and makes the pull again.
///
/// Expected behavior:
/// - the first pull is refused `not_held`, by no guard, and opens no turn;
/// - the ledger gains nothing by it, and his registration is live;
/// - after his take the pull is kept.
#[test]
fn an_agent_refused_not_held_over_what_went_back_to_its_seat_can_take_it_again() {
    let mut world = at_one_seat("followed-pulls-came-back", declare());
    landed(
        &mut world,
        vec![
            ("bo", true, release("hold-2")),
            ("bo", false, register("bo")),
        ],
    );
    let recorded = ids(&world);

    let refused = pulled(&world, "v", &["task-1"]);
    follow(&world, "v", &["task-1"]);

    assert_eq!(refused, Err("not_held".to_owned()));
    assert_eq!(ids(&world), recorded);
    assert_live(&world, "bo", "bo", "hold-5");
    assert_eq!(turns_of(&world, "task-1"), ["u"]);
    landed(&mut world, vec![("bo", true, take("task-1"))]);
    assert_eq!(pulled(&world, "v", &["task-1"]), Ok(()));
}

/// An agent refused `fetch_unnamed` does what the fix says: it names what it has to show, or gives
/// the pull up.
///
/// Scenario: bo is at work at `agent/bo`, with the turn `u` open, which fetched `task-1`. He pulls
/// into `u` with an empty list, in one space with `task-3`, sent to him, in hand and not yet shown,
/// and in another with nothing more to show; and does what the fix says.
///
/// Expected behavior:
/// - the pull is refused `fetch_unnamed`, by no guard;
/// - the ledger gains nothing, and his registration and `task-1` read as they did before;
/// - `u` is open, and has fetched `task-1`, then `task-3` where he had it to show, and nothing more
///   otherwise;
/// - `task-1` is in his hand.
#[test]
fn an_agent_refused_fetch_unnamed_names_what_it_has_to_show_or_gives_the_pull_up() {
    for to_show in [&["task-3"][..], &[]] {
        let mut world = at_one_seat(&format!("followed-pulls-none-{}", to_show.len()), declare());
        if !to_show.is_empty() {
            landed(
                &mut world,
                vec![
                    ("ana", true, send(agent("bo"), "three")),
                    ("bo", true, take("task-3")),
                ],
            );
        }
        let had = his(&world, "hold-2", "u", None);
        let recorded = ids(&world);

        let refused = pulled(&world, "u", &[]);
        if !to_show.is_empty() {
            assert_eq!(pulled(&world, "u", to_show), Ok(()));
        }

        assert_eq!(refused, Err("fetch_unnamed".to_owned()));
        assert_eq!(ids(&world), recorded, "{to_show:?}");
        let has = his(&world, "hold-2", "u", None);
        assert_eq!(
            (&has.registration, &has.task),
            (&had.registration, &had.task)
        );
        assert_eq!(fetched(&has), [&["task-1"], to_show].concat());
        assert_in_hand(&world, "task-1", "an empty pull");
    }
}
