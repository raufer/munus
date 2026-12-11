// SPDX-License-Identifier: Apache-2.0
//! What a runtime owes before it attends a turn, which a pull's `tasks` says, once: its words, and an
//! agent that keeps to it through the wire after a pull whose answer was lost. It pulls again what
//! that pull named and it still holds, and nothing else, so its `attend` ends what an answer showed
//! it, and never a task it keeps for later.

use munus_machine::Acted;
use serde_json::Value;
use store_suite::Point as Lost;
use wire::Reason;

use super::followed::pulls::{at_work, follow, line, pulled, turns_of};
use super::lived::attending;
use super::moved::{acting, field, lands, position};
use super::signals::{kept, reporting, signalled};
use super::spoken;
use crate::space::World;

/// What a runtime owes before it attends a turn is these words, said in a pull's `tasks` alone.
///
/// Scenario: the published schemas of a signal and of what a signal is answered with. The test
/// below keeps to these words, so a change to them is a change to what it must do.
///
/// Expected behavior:
/// - the description of a pull's `tasks` is the text below, whole;
/// - the description of a pull's answer's `shown` says that an `attend` may end any task it shows,
///   and points at a pull's `tasks` for what a runtime owes.
#[test]
fn what_a_runtime_owes_before_it_attends_is_said_once_in_a_pull_s_tasks() {
    let read = |schema: &str, path: [&str; 4]| -> String {
        let schema: Value = serde_json::from_str(schema).unwrap();
        let [defs, shape, properties, field] = path;
        schema[defs][shape][properties][field]["description"]
            .as_str()
            .unwrap()
            .to_owned()
    };

    let tasks = read(
        wire::SIGNAL_SCHEMA,
        ["$defs", "Pull", "properties", "tasks"],
    );
    let shown = read(
        wire::SIGNALLED_SCHEMA,
        ["$defs", "PullKept", "properties", "shown"],
    );

    assert_eq!(
        tasks,
        "The tasks it fetches, by their ids, in the order named (§4.6). An `attend` may end any task its turn fetched, and the plane cannot know which answers reached the runtime. So before a runtime attends a turn in which a pull went unanswered, or in which it took again a task the turn had fetched, it pulls again in that turn, at the seat each such task is at, naming each task such a pull named, or it took again, that it still holds there, a take whose answer was lost counting as held. It names no other task: one kept for later would be fetched into the turn, for the `attend` to end. A task that pull is refused for, `not_held`, is dropped as that reason's fix says. The duty is met once such a pull is answered, or where nothing named is still held; then the runtime may attend. It is met too once the turn has ended, as a pull refused `turn_ended` tells, since no `attend` can then end anything in it."
    );
    assert!(
        shown.ends_with(
            "An `attend` of the turn may end any of them: what a runtime owes before it attends is said in a pull's `tasks`."
        ),
        "{shown}"
    );
}

/// The tasks a pull's answer shows, by their ids, in its order.
fn shown_in(answer: &str) -> Vec<String> {
    let answer: Value = serde_json::from_str(answer).unwrap();
    (answer["pull"]["shown"].as_array().unwrap().iter())
        .map(|shown| shown["task"].as_str().unwrap().to_owned())
        .collect()
}

/// Keeps to what a pull's `tasks` says a runtime owes, as bo, before he attends `u`, of which a
/// pull of `named`, at `agent/bo`, went unanswered, while he believes he holds `held`: he pulls
/// again the tasks of `named` he holds; where that pull is refused `not_held`, he does what that
/// reason's fix says; where none is held, he owes nothing. After each answer he receives, he shows
/// its tasks, and reports a cursor of the last. Returns the tasks each answer showed, in order.
fn owe(world: &World, named: &[&str], held: &[&str]) -> Vec<Vec<String>> {
    let again: Vec<&str> = (named.iter())
        .filter(|task| held.contains(task))
        .copied()
        .collect();
    if again.is_empty() {
        return Vec::new();
    }
    let answers = match pulled(world, "u", &again) {
        Ok(answer) => vec![answer],
        Err(Reason::NotHeld) => follow(world, "u", &again),
        Err(reason) => panic!("the pull owed was refused {reason:?}"),
    };
    let shown: Vec<Vec<String>> = answers.iter().map(|answer| shown_in(answer)).collect();
    for last in shown.iter().filter_map(|tasks| tasks.last()) {
        kept(signalled(world, "bo", &reporting("agent/bo", last)));
    }
    shown
}

/// A case of a pull whose answer was lost before bo attends.
struct Case {
    /// What happened, in words.
    what: &'static str,
    /// Whether his take of `task-3` lost its answer too.
    take_lost: bool,
    /// The tasks the lost pull named.
    named: &'static [&'static str],
    /// Whether ana cancels `task-3` after it.
    canceled: bool,
    /// Whether bo has learnt that she did.
    learnt: bool,
    /// The tasks each answer of the pull he owes shows.
    shown: &'static [&'static [&'static str]],
    /// The tasks his attend ends.
    ends: &'static [&'static str],
}

/// Each case of [`an_agent_that_keeps_to_what_it_owes_is_shown_what_its_attend_ends`].
const CASES: [Case; 4] = [
    Case {
        what: "the pull's answer was lost",
        take_lost: false,
        named: &["task-3"],
        canceled: false,
        learnt: false,
        shown: &[&["task-1", "task-3"]],
        ends: &["task-1", "task-3"],
    },
    Case {
        what: "the take's answer was lost too",
        take_lost: true,
        named: &["task-3"],
        canceled: false,
        learnt: false,
        shown: &[&["task-1", "task-3"]],
        ends: &["task-1", "task-3"],
    },
    Case {
        what: "the task named was canceled since, which he learnt",
        take_lost: false,
        named: &["task-3"],
        canceled: true,
        learnt: true,
        shown: &[],
        ends: &["task-1"],
    },
    Case {
        what: "a task named was canceled since, which he did not learn",
        take_lost: false,
        named: &["task-3", "task-4"],
        canceled: true,
        learnt: false,
        shown: &[&["task-1", "task-4"]],
        ends: &["task-1", "task-4"],
    },
];

/// The space of [`at_work`], where bo was shown `task-1` and reported a cursor of it, and ana sent
/// him `task-3` and `task-4`, which he took, moved on as `case` says: he pulled its tasks into `u`,
/// and the answer was lost.
fn lost(place: &str, case: &Case) -> World {
    let world = at_work(place);
    kept(signalled(&world, "bo", &reporting("agent/bo", "task-1")));
    for (id, text) in [("a3", "three"), ("a4", "four")] {
        let sent = format!(
            r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{text}"}}"#
        );
        lands(&world, "ana", &sent);
    }
    if case.take_lost {
        world.machine.store().inner().arm(Lost::BeforeTheAnswer);
        let take = spoken(&world, "bo", &acting("bo", "t3", "take", "task-3", ""));
        assert!(take.is_err(), "{}: {take:?}", case.what);
    } else {
        lands(&world, "bo", &acting("bo", "t3", "take", "task-3", ""));
    }
    lands(&world, "bo", &acting("bo", "t4", "take", "task-4", ""));
    world.machine.store().inner().arm(Lost::BeforeTheAnswer);
    let pull = signalled(&world, "bo", &line("u", case.named));
    assert!(pull.is_err(), "{}: {pull:?}", case.what);
    if case.canceled {
        lands(&world, "ana", &acting("ana", "x3", "cancel", "task-3", ""));
    }
    world
}

/// An agent whose pull went unanswered, and that keeps to what it then owes, is shown what its
/// `attend` ends, and a task it keeps for later is left in its hand.
///
/// Scenario: bo is at work at `agent/bo`, with the turn `u` open, which fetched `task-1`, shown to
/// him, and `task-2` in hand, which he keeps for later. Ana sends him `task-3` and `task-4`, which
/// he takes, and he pulls into `u`, through the wire, as each case of [`CASES`] says, and the
/// answer is lost. Then he keeps to what he owes, counting a take whose answer was lost as held,
/// and attends `u`.
///
/// Expected behavior:
/// - his `attend` lands, and ends by attention the tasks the case says, each shown to him in an
///   answer he received, and no other of the four;
/// - `task-2` is fetched by no turn, and is in his hand;
/// - each answer of the pull he owes shows what the case says, and he owes no pull where none of
///   what he named is still held.
#[test]
fn an_agent_that_keeps_to_what_it_owes_is_shown_what_its_attend_ends() {
    for (at, case) in CASES.iter().enumerate() {
        let world = lost(&format!("owed-{at}"), case);
        let held: Vec<&str> = ["task-1", "task-2", "task-3", "task-4"]
            .into_iter()
            .filter(|task| !(case.learnt && *task == "task-3"))
            .collect();

        let shown = owe(&world, case.named, &held);
        let attended = spoken(&world, "bo", &attending("b9", "u"));

        assert!(
            matches!(attended, Ok(Acted::Receipt(_))),
            "{}: {attended:?}",
            case.what
        );
        let ended: Vec<&str> = ["task-1", "task-2", "task-3", "task-4"]
            .into_iter()
            .filter(|task| field(&world, task, "detail").as_deref() == Some("attention"))
            .collect();
        assert_eq!(ended, case.ends, "{}", case.what);
        assert_eq!(
            turns_of(&world, "task-2"),
            Vec::<String>::new(),
            "{}",
            case.what
        );
        assert_eq!(position(&world, "task-2"), "taken", "{}", case.what);
        assert_eq!(shown, case.shown, "{}", case.what);
    }
}
