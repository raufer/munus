// SPDX-License-Identifier: Apache-2.0
//! The fixes of a pull's refusals, `not_held` and `fetch_unnamed`: their words, and what comes of an
//! agent that does what they say in each case the kernel gives the code in, each pull made through
//! the wire as a runtime makes it. A pull is refused whole, so one task that ended while an answer
//! was lost keeps the others from being shown; an agent that does what the fix says is shown them,
//! in the turn it has open, and takes nothing.

use kernel::project::Seen;
use kernel::saying::turn;
use kernel::shape::turn::Turn;
use munus_machine::{Failed, Heard};
use store_suite::Point as Lost;
use wire::{Open, Reason, Refusal};

use super::super::moved::{acting, lands};
use super::super::signals::{showing, signalled, taken};
use super::{His, assert_in_hand, assert_live, his, ids};
use crate::space::World;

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

/// A pull by bo, as and at `agent/bo`, into `turn`, fetching `fetch`, as the wire writes it.
fn line(turn: &str, fetch: &[&str]) -> String {
    let fetch: Vec<String> = fetch.iter().map(|task| format!(r#""{task}""#)).collect();
    format!(
        r#"{{"pull":{{"as":{{"seat":"agent/bo"}},"turn":"{turn}","tasks":[{}]}}}}"#,
        fetch.join(",")
    )
}

/// What bo's pull of `fetch` into `turn`, through the wire, comes to: the line of what munus kept
/// of it, or the reason of the refusal it is answered with, which carries no guard and the
/// registry's texts of its reason.
fn pulled(world: &World, turn: &str, fetch: &[&str]) -> Result<String, Reason> {
    match signalled(world, "bo", &line(turn, fetch)) {
        Ok(Heard::Kept(kept)) => Ok(serde_json::to_string(&kept).unwrap()),
        Ok(Heard::Refused { refusal, rule }) => {
            let Open::Known(reason) = *refusal.reason() else {
                panic!("a reason the registry does not hold: {refusal:?}");
            };
            let texts = (refusal.message(), refusal.fix(), rule);
            assert_eq!(texts, (reason.message(), reason.fix(), None), "{fetch:?}");
            Err(reason)
        }
        other => panic!("the pull of {fetch:?} came to {other:?}"),
    }
}

/// Does what the fix of `not_held` says, as bo, whose pull of `fetch` into `turn` was refused: he
/// gives up a pull of one task, and makes one of several again in that turn, a task at a time,
/// giving up each refused. Returns what the last pull kept shows, where one was kept.
fn follow(world: &World, turn: &str, fetch: &[&str]) -> Option<String> {
    if fetch.len() < 2 {
        return None;
    }
    let mut shown = None;
    for task in fetch {
        if let Ok(kept) = pulled(world, turn, &[task]) {
            shown = Some(kept);
        }
    }
    shown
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

/// A space where, each act made through the wire, bo and ana registered, `hold-1` and `hold-2`,
/// ana sent bo `task-1` and `task-2` and bo took both, and bo pulled `task-1` into the turn `u`.
fn at_work(place: &str) -> World {
    let world = taken(place);
    assert!(pulled(&world, "u", &["task-1"]).is_ok());
    world
}

/// Acts made on the way to a case, each by its maker, through the wire.
type Acts = Vec<(&'static str, String)>;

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
/// where he attends that seat still (§4.6). `task-3` is ana's to him on the way, and `task-4` hers
/// to cy, who registered; no task is `task-9`.
fn cases() -> Vec<Case> {
    let took = || ("bo", acting("bo", "t3", "take", "task-3", ""));
    let cancel = || ("ana", acting("ana", "x3", "cancel", "task-3", ""));
    let give_back = ("bo", acting("bo", "r3", "release", "task-3", ""));
    let cy_took = vec![("cy", acting("cy", "c4", "take", "task-4", ""))];
    let case = |what, task, before, since| Case {
        what,
        task,
        before,
        since,
    };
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
        case("is at another's seat", "task-4", Vec::new(), Vec::new()),
        case("is in another's hand", "task-4", cy_took, Vec::new()),
        case("is no task", "task-9", Vec::new(), Vec::new()),
    ]
}

/// The space of [`at_work`] where cy registered and ana sent `task-3` to `agent/bo` and `task-4`
/// to `agent/cy`, moved on as `case` says: where the task was pulled before, it was into `u`, with
/// those `beside` it, and the answer was lost.
fn moved(place: &str, case: &Case, beside: &[&str]) -> World {
    let world = at_work(place);
    let sends = [
        (
            "cy",
            r#"{"id":"c1","act":"take","as":{"seat":"agent/cy"},"declared":["agent/cy"]}"#,
        ),
        (
            "ana",
            r#"{"id":"a3","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"three"}"#,
        ),
        (
            "ana",
            r#"{"id":"a4","act":"send","as":{"seat":"agent/ana"},"declared":["agent/cy"],"content":"four"}"#,
        ),
    ];
    for (who, act) in sends {
        lands(&world, who, act);
    }
    for (who, act) in &case.before {
        lands(&world, who, act);
    }
    if !case.since.is_empty() {
        world.machine.store().inner().arm(Lost::BeforeTheAnswer);
        let fetch = [&[case.task], beside].concat();
        let unsure = signalled(&world, "bo", &line("u", &fetch));
        assert!(
            matches!(unsure, Err(Failed::Unsure(_))),
            "the task {}: {unsure:?}",
            case.what
        );
    }
    for (who, act) in &case.since {
        lands(&world, who, act);
    }
    world
}

/// An agent at work, refused `not_held`, does what the fix says: it is shown what it has in hand, in
/// the turn it has open, and takes nothing.
///
/// Scenario: bo is at work at `agent/bo`, with the turn `u` open, which fetched `task-1`, and
/// `task-2` in hand, which no turn has shown. In a space of its own for each case of [`cases`], he
/// pulls into `u`, through the wire, the task of the case, alone, and then, in another, with
/// `task-2` after it; and does what the fix says.
///
/// Expected behavior:
/// - each pull is answered the refusal `not_held`, by no guard;
/// - where it named one task, nothing more is kept; where it named `task-2` too, the last pull he
///   makes again is answered `task-1` and `task-2`, each with its message, and `u` has fetched
///   `task-2` once;
/// - the ledger gains nothing, and his registration and `task-1` read as they did before;
/// - `u` is open, and has fetched what it had, and `task-2` where he named it;
/// - `task-1` is in his hand.
#[test]
fn an_agent_refused_not_held_is_shown_what_it_has_in_hand_and_takes_nothing() {
    for beside in [&[][..], &["task-2"]] {
        for (at, case) in cases().into_iter().enumerate() {
            let said = format!("the task {}, with {beside:?}", case.what);
            let fetch = [&[case.task], beside].concat();
            let place = format!("followed-pulls-{at}-{}", beside.len());
            let world = moved(&place, &case, beside);
            let had = his(&world, "hold-1", "u", None);
            let recorded = ids(&world);

            let refused = pulled(&world, "u", &fetch);
            let shown = follow(&world, "u", &fetch);

            assert_eq!(refused, Err(Reason::NotHeld), "{said}");
            let mut expected = fetched(&had);
            if beside.is_empty() {
                assert_eq!(shown, None, "{said}");
            } else {
                assert_eq!(shown, Some(showing(&["task-1", "task-2"])), "{said}");
                assert_eq!(turns_of(&world, "task-2"), ["u"], "{said}");
                if !expected.iter().any(|task| task == "task-2") {
                    expected.push("task-2".to_owned());
                }
            }
            assert_eq!(ids(&world), recorded, "{said}");
            let has = his(&world, "hold-1", "u", None);
            assert_eq!(
                (&has.registration, &has.task),
                (&had.registration, &had.task),
                "{said}"
            );
            assert_eq!(fetched(&has), expected, "{said}");
            assert_in_hand(&world, "task-1", &said);
        }
    }
}

/// An agent whose task went back to its seat with the registration it was taken under, refused
/// `not_held`, gives the pull up and can take the task again.
///
/// Scenario: bo, at work at `agent/bo` with `task-1` in hand, left his seat and came back, so that
/// `task-1` waits there (§3.3). He pulls it into the turn `v` through the wire, and gives the pull
/// up, as the fix says. Then he takes it, and makes the pull again.
///
/// Expected behavior:
/// - the first pull is answered the refusal `not_held`, by no guard, and opens no turn;
/// - the ledger gains nothing by it, and his registration is live;
/// - after his take the pull is kept, and shows `task-1` with its message in `v`.
#[test]
fn an_agent_refused_not_held_over_what_went_back_to_its_seat_can_take_it_again() {
    let world = at_work("followed-pulls-came-back");
    let release =
        r#"{"id":"b8","act":"release","as":{"seat":"agent/bo"},"declared":[["hold","hold-1"]]}"#;
    let again = r#"{"id":"b9","act":"take","as":{"seat":"agent/bo"},"declared":["agent/bo"]}"#;
    lands(&world, "bo", release);
    lands(&world, "bo", again);
    let recorded = ids(&world);

    let refused = pulled(&world, "v", &["task-1"]);
    let shown = follow(&world, "v", &["task-1"]);

    assert_eq!(refused, Err(Reason::NotHeld));
    assert_eq!(shown, None);
    assert_eq!(ids(&world), recorded);
    assert_live(&world, "bo", "bo", "hold-3");
    assert_eq!(turns_of(&world, "task-1"), ["u"]);
    lands(&world, "bo", &acting("bo", "b10", "take", "task-1", ""));
    let in_v = showing(&["task-1"]).replace(r#""turn":"u""#, r#""turn":"v""#);
    assert_eq!(pulled(&world, "v", &["task-1"]), Ok(in_v));
}

/// An agent refused `fetch_unnamed` does what the fix says: it names what it has to show, or gives
/// the pull up.
///
/// Scenario: bo is at work at `agent/bo`, with the turn `u` open, which fetched `task-1`. Through
/// the wire, he pulls into `u` with an empty list: in one space with `task-2` in hand and not yet
/// shown, which he then names; in another once `u` has fetched `task-2` too, with nothing more to
/// show, so that he gives the pull up.
///
/// Expected behavior:
/// - the empty pull is answered the refusal `fetch_unnamed`, by no guard;
/// - where he had `task-2` to show, the pull that names it shows `task-1` and `task-2`, each with
///   its message;
/// - the ledger gains nothing, and his registration and `task-1` read as they did before;
/// - `u` is open, and has fetched `task-1` and `task-2`, once each;
/// - `task-1` is in his hand.
#[test]
fn an_agent_refused_fetch_unnamed_names_what_it_has_to_show_or_gives_the_pull_up() {
    for to_show in [&["task-2"][..], &[]] {
        let world = at_work(&format!("followed-pulls-none-{}", to_show.len()));
        if to_show.is_empty() {
            assert!(pulled(&world, "u", &["task-2"]).is_ok());
        }
        let had = his(&world, "hold-1", "u", None);
        let recorded = ids(&world);

        let refused = pulled(&world, "u", &[]);
        let shown = (!to_show.is_empty()).then(|| pulled(&world, "u", to_show));

        assert_eq!(refused, Err(Reason::FetchUnnamed), "{to_show:?}");
        if !to_show.is_empty() {
            assert_eq!(shown, Some(Ok(showing(&["task-1", "task-2"]))));
        }
        assert_eq!(ids(&world), recorded, "{to_show:?}");
        let has = his(&world, "hold-1", "u", None);
        assert_eq!(
            (&has.registration, &has.task),
            (&had.registration, &had.task)
        );
        assert_eq!(fetched(&has), ["task-1", "task-2"]);
        assert_in_hand(&world, "task-1", "an empty pull");
    }
}
