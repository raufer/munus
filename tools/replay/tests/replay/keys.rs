// SPDX-License-Identifier: Apache-2.0
//! The kernel's keys of a fact against the driver's answers, over the floor: each vector of
//! `spec/passed.txt` replayed on the kernel's driver, and at each step each question the kernel
//! asked of the kinds a store answers from the keys it keeps (`Holders`, `Held`, `Overlapping`,
//! `Measure`, `Without`) answered again from the keys `kernel::ledger::keys::of` gives each fact
//! of the space the step was decided over, and put beside the driver's answer.
//!
//! A measure's window is applied to the keys as the store applies it at its read,
//! `store::kept::count::within`, whose rule is restated here because the replayer imports no
//! store: a fact counts in a rolling window while what it counts began less than the window's
//! length before the read, and in a fixed one while that began inside it.

use std::collections::{BTreeMap, BTreeSet};

use kernel::ledger::keys::{self, With};
use kernel::rules::guards;
use kernel::saying::task;
use kernel::seats::read;
use kernel::seats::region::{covers, of, overlaps};
use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{Fact, Grouped, Id, Keys, Measure, Time, Window};
use kernel::shape::parties::Party;
use kernel::shape::seats::Hold;
use replay::driver::{Built, Driver, Fault, Observation};
use replay::floor;
use replay::form::{self, Query};
use replay::kernel::answer::Transcript;
use replay::kernel::{Kernel, KernelDriver};
use replay::replay::{Replayed, vector};
use serde_json::{Map, Value};

/// An answer to a question a store answers from the keys it keeps: holds, compared in their order of ids, or a count.
#[derive(Debug, PartialEq, Eq)]
enum Answer {
    /// The holds it found.
    Holds(Vec<Hold>),
    /// The count of one group.
    Count(i64),
}

/// The facts of a space as the keys find them: each with its id, the hold it is where it is one,
/// and its keys; and the space's `repeats` line, the window of the repeats guard.
#[derive(Debug)]
struct Keyed {
    /// Each fact's id, its hold, and its keys.
    facts: Vec<(Id, Option<Hold>, Keys)>,
    /// The length of the window of the repeats guard, where its line stands.
    repeats: Option<Time>,
}

impl Keyed {
    /// The facts of `space` with the keys the kernel gives each, with what they need of the
    /// state: a hold's role, by its region, and a task's message.
    fn new(space: &Kernel) -> Self {
        let state = &space.state;
        let facts = state
            .facts
            .iter()
            .map(|(id, fact)| {
                let hold = held(fact);
                let role = hold.and_then(|hold| state.roles.get(of(read::held(hold).1).1));
                let message = task::of(fact).and_then(|found| {
                    state
                        .facts
                        .get(task::message(found))
                        .and_then(|said| match said {
                            Fact::Message(message) => Some(message),
                            Fact::Role(_)
                            | Fact::Hold(_)
                            | Fact::Task(_)
                            | Fact::Gated(_)
                            | Fact::Offer(_)
                            | Fact::Set(_)
                            | Fact::Clause(_) => None,
                        })
                });
                let keys = keys::of(fact, &With { role, message });
                (id.clone(), hold.cloned(), keys)
            })
            .collect();
        Self {
            facts,
            repeats: space.repeats(),
        }
    }
}

/// The kernel's driver, which answers each question a store answers from keys a second time from
/// the keys of the facts of the space it was asked of, and keeps each difference.
#[derive(Debug)]
struct Agreeing {
    /// The kernel's own driver.
    driver: KernelDriver,
    /// What the driver answered of each space it made, which listens.
    transcript: Transcript,
    /// The keys of the space the reads since the last step were asked of, once one asked.
    keyed: Option<Keyed>,
    /// How many questions of each kind were answered both ways.
    asked: BTreeMap<&'static str, usize>,
    /// Each difference, in words.
    differences: Vec<String>,
}

impl Agreeing {
    /// Puts the keys' answer to each question of `asked` beside the driver's, from `keyed`.
    fn agree(&mut self, keyed: &Keyed, asked: &[(Question, Answers)]) {
        for (question, answers) in asked {
            let Some((name, by_keys, by_driver)) = both(keyed, question, answers) else {
                continue;
            };
            *self.asked.entry(name).or_default() += 1;
            if by_keys != by_driver {
                self.differences.push(format!(
                    "{question:?}: the keys answer {by_keys:?}, the driver {by_driver:?}"
                ));
            }
        }
    }
}

impl Driver for Agreeing {
    type State = Kernel;

    fn new(&mut self, settings: &Map<String, Value>) -> Result<Built<Kernel>, Fault> {
        self.keyed = None;
        Ok(match self.driver.new(settings)? {
            Built::Answered(mut space) => {
                space.transcript = self.transcript.clone();
                Built::Answered(space)
            }
            Built::NotBuilt(what) => Built::NotBuilt(what),
        })
    }

    fn step(
        &mut self,
        space: Kernel,
        input: &Map<String, Value>,
    ) -> Result<Built<(Kernel, Observation)>, Fault> {
        let keyed = self.keyed.take().unwrap_or_else(|| Keyed::new(&space));
        let taken = self.driver.step(space, input);
        self.agree(&keyed, &self.transcript.take());
        taken
    }

    fn read(&mut self, space: &Kernel, query: &Query) -> Result<Built<Value>, Fault> {
        let seen = self.driver.read(space, query);
        let keyed = self.keyed.take().unwrap_or_else(|| Keyed::new(space));
        self.agree(&keyed, &self.transcript.take());
        self.keyed = Some(keyed);
        seen
    }
}

/// The hold a fact is, where it is one.
const fn held(fact: &Fact) -> Option<&Hold> {
    match fact {
        Fact::Hold(hold) => Some(hold),
        Fact::Role(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_) => None,
    }
}

/// Whether a hold is live.
const fn live(hold: &Hold) -> bool {
    match hold {
        Hold::Live(_) => true,
        Hold::Ended(_) => false,
    }
}

/// The name of `question`'s kind, and its answer from `keyed` and from the driver's `answers`,
/// where it is one a store answers from the keys it keeps.
fn both(
    keyed: &Keyed,
    question: &Question,
    answers: &Answers,
) -> Option<(&'static str, Answer, Answer)> {
    let holds = |found: &Vec<Hold>| Answer::Holds(sorted(found.iter()));
    let found = |keep: &dyn Fn(&Hold, &Keys) -> bool| {
        Answer::Holds(sorted(keyed.facts.iter().filter_map(|(_, hold, keys)| {
            hold.as_ref().filter(|hold| keep(hold, keys))
        })))
    };
    if let Question::Holders(seat) = question {
        let by_keys = found(&|hold, keys| {
            live(hold) && keys.regions.iter().any(|region| covers(region, seat))
        });
        let by_driver = answers.get::<kind::Holders>(seat).map(holds)?;
        return Some(("Holders", by_keys, by_driver));
    }
    if let Question::Held(seat) = question {
        let party = Party::Seat(seat.clone());
        let by_keys = found(&|hold, keys| live(hold) && keys.parties.contains(&party));
        let by_driver = answers.get::<kind::Held>(seat).map(holds)?;
        return Some(("Held", by_keys, by_driver));
    }
    if let Question::Overlapping(at) = question {
        let by_keys = found(&|_, keys| keys.regions.iter().any(|region| overlaps(region, at)));
        let by_driver = answers.get::<kind::Overlapping>(at).map(holds)?;
        return Some(("Overlapping", by_keys, by_driver));
    }
    if let Question::Measure(key) = question {
        let (measure, group, now) = key;
        let by_keys = counted(keyed, (measure, group), *now, None);
        let by_driver = *answers.get::<kind::Measure>(key)?;
        return Some(("Measure", Answer::Count(by_keys), Answer::Count(by_driver)));
    }
    if let Question::Without(key) = question {
        let (measure, group, now, without) = key;
        let by_keys = counted(keyed, (measure, group), *now, Some(without));
        let by_driver = *answers.get::<kind::Without>(key)?;
        return Some(("Without", Answer::Count(by_keys), Answer::Count(by_driver)));
    }
    None
}

/// The holds `found`, in the order of their ids, as the facts are kept.
fn sorted<'a>(found: impl Iterator<Item = &'a Hold>) -> Vec<Hold> {
    let mut holds: Vec<Hold> = found.cloned().collect();
    holds.sort_by(|a, b| id_of(a).cmp(id_of(b)));
    holds
}

/// A hold's id.
const fn id_of(hold: &Hold) -> &Id {
    match hold {
        Hold::Live(live) => &live.id,
        Hold::Ended(ended) => &ended.id,
    }
}

/// The count of one group of `measure` at `now` from `keyed`, the fact `without` left out: the
/// distinct ids its facts count there, each where what it counts began inside the measure's
/// window, the space's `repeats` line for the repeats guard and none for any other.
fn counted(
    keyed: &Keyed,
    (measure, group): (&Measure, &[Grouped]),
    now: Time,
    without: Option<&Id>,
) -> i64 {
    let window = (*measure == guards::repeats())
        .then_some(keyed.repeats.map(Window::Rolling))
        .flatten();
    let once: BTreeSet<&Id> = keyed
        .facts
        .iter()
        .filter(|(id, _, _)| Some(id) != without)
        .flat_map(|(_, _, keys)| keys.counts.iter())
        .filter(|counts| counts.measure == *measure && counts.group == group)
        .filter(|counts| window.is_none_or(|window| within(window, now, counts.since)))
        .map(|counts| &counts.once)
        .collect();
    i64::try_from(once.len()).unwrap_or(i64::MAX)
}

/// Whether what began to count at `since` counts in `window` read at `now`: the rule of
/// `store::kept::count::within`.
const fn within(window: Window, now: Time, since: Time) -> bool {
    match window {
        Window::Rolling(length) => since.0.saturating_add(length.0) > now.0,
        Window::Fixed { from, to } => since.0 >= from.0 && since.0 < to.0,
    }
}

/// The floor's file, joined to the crate's folder by a written path, as each file these tests read
/// is, of the file or of the folder that holds it, so that `verify` sees that they read it.
fn floor_file() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/passed.txt")
}

/// The folder of the kit's vectors, joined as [`floor_file`] says.
fn vectors() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/vectors")
}

/// How many parts the floor is replayed in, each in a test of its own, so that each takes a share
/// of the time.
const PARTS: usize = 8;

/// What a part of the floor came to: the vectors that did not pass, each answer from the keys
/// that was not the driver's, and whether any question was answered both ways.
#[derive(Debug, PartialEq, Eq)]
struct Agreed {
    /// The names of the vectors that did not pass.
    failed: Vec<String>,
    /// Each difference, in words.
    differences: Vec<String>,
    /// Whether any question was answered both ways.
    asked: bool,
}

/// A part in which every vector passed, the keys answered each question as the driver did, and
/// some question was asked.
const AGREED: Agreed = Agreed {
    failed: Vec::new(),
    differences: Vec::new(),
    asked: true,
};

/// Replays the vectors of the floor whose place in `spec/passed.txt` is `part` past a multiple of
/// [`PARTS`] on the agreeing driver, and says what it came to.
fn agree_over(part: usize) -> Agreed {
    let floor = std::fs::read_to_string(floor_file()).unwrap_or_default();
    let mut agreeing = Agreeing {
        driver: KernelDriver,
        transcript: Transcript::listening(),
        keyed: None,
        asked: BTreeMap::new(),
        differences: Vec::new(),
    };
    let mut failed = Vec::new();
    for (_, name) in floor::names(&floor).into_iter().skip(part).step_by(PARTS) {
        let path = vectors().join(format!("{name}.jsonl"));
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let replayed = form::read(&text).map(|read| vector(&mut agreeing, &read));
        if !matches!(replayed, Ok(Replayed::Passed { .. })) {
            failed.push(name);
        }
    }
    Agreed {
        failed,
        differences: agreeing.differences,
        asked: agreeing.asked.values().sum::<usize>() > 0,
    }
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the first part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 0 past a multiple of eight,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held`, `Overlapping`, `Measure` and `Without` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_first_part_of_the_floor() {
    assert_eq!(agree_over(0), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the second part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 1 past a multiple of eight,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held`, `Overlapping`, `Measure` and `Without` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_second_part_of_the_floor() {
    assert_eq!(agree_over(1), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the third part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 2 past a multiple of eight,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held`, `Overlapping`, `Measure` and `Without` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_third_part_of_the_floor() {
    assert_eq!(agree_over(2), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the fourth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 3 past a multiple of eight,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held`, `Overlapping`, `Measure` and `Without` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_fourth_part_of_the_floor() {
    assert_eq!(agree_over(3), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the fifth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 4 past a multiple of eight,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held`, `Overlapping`, `Measure` and `Without` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_fifth_part_of_the_floor() {
    assert_eq!(agree_over(4), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the sixth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 5 past a multiple of eight,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held`, `Overlapping`, `Measure` and `Without` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_sixth_part_of_the_floor() {
    assert_eq!(agree_over(5), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the seventh part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 6 past a multiple of eight,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held`, `Overlapping`, `Measure` and `Without` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_seventh_part_of_the_floor() {
    assert_eq!(agree_over(6), AGREED);
}

/// The keys the kernel gives each fact answer each question a store answers from them as the
/// driver answers it, over the eighth part of the floor.
///
/// Scenario: each vector of `spec/passed.txt` whose place is 7 past a multiple of eight,
/// replayed on the kernel's driver; at each step and each read, each question of `Holders`,
/// `Held`, `Overlapping`, `Measure` and `Without` answered again over the space it was asked of,
/// from the keys of its facts.
///
/// Expected behavior:
/// - every vector still passes;
/// - each answer from the keys is the driver's;
/// - some question was answered both ways.
#[test]
fn the_keys_answer_as_the_driver_over_the_eighth_part_of_the_floor() {
    assert_eq!(agree_over(7), AGREED);
}
