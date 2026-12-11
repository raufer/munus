// SPDX-License-Identifier: Apache-2.0
//! The rule a pull and an `attend` keep between them, on walks drawn from a seed through the wire:
//! whatever an attend ends, an answer its agent received in that turn showed, where the agent keeps
//! to what the wire says, at a pull's `tasks`, a runtime owes before it attends.

use std::collections::BTreeSet;

use munus_machine::{Acted, Heard};
use store_suite::Point as Lost;
use wire::{Refusal, Signalled};

use super::lived::attending;
use super::moved::{acting, field, lands, position};
use super::signals::{ANA, BO, RULE, pulling, reporting, signalled};
use super::spoken;
use crate::space::{World, lines};

/// How many walks, and how many steps each takes.
const WALKS: u64 = 8;
const STEPS: usize = 48;

/// The most tasks ana sends in a walk.
const TASKS: usize = 5;

/// Where the answer of a pull goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    /// To bo.
    Received,
    /// Nowhere: the store kept the turn, and lost its answer.
    LostByTheStore,
    /// Nowhere: the machine gave it, and it never reached bo.
    LostToTheClient,
    /// Nowhere: bo gave the pull up, and it lands later, after others.
    GivenUp,
}

/// One walk: the space, where its numbers are drawn from, and what bo's runtime knows.
struct Walk {
    /// The space.
    world: World,
    /// The number the next is drawn from.
    drawn: u64,
    /// The time.
    now: u64,
    /// Each task ana sent, by its id.
    tasks: Vec<String>,
    /// The acts and the turns so far, which name the next.
    made: usize,
    /// The turn bo is in, by its name.
    turn: String,
    /// The tasks shown in an answer bo received in that turn.
    shown: BTreeSet<String>,
    /// Each task a pull of that turn named, whatever its answer.
    named: BTreeSet<String>,
    /// Each task a pull of that turn that went unanswered named, and each task the turn may have
    /// fetched that bo took again since: what he pulls again before he attends.
    owed: BTreeSet<String>,
    /// The pulls given up that have not landed yet.
    late: Vec<String>,
    /// The steps taken, in words.
    steps: Vec<String>,
}

impl Walk {
    /// A walk drawn from `seed`, in a space where the owner declared `agent` and bo and ana
    /// registered.
    fn new(seed: u64) -> Self {
        let world = World::new(&format!("walk-{seed}"), lines());
        for (by, line) in [("owner", RULE), ("bo", BO), ("ana", ANA)] {
            lands(&world, by, line);
        }
        Self {
            world,
            drawn: seed,
            now: 0,
            tasks: Vec::new(),
            made: 0,
            turn: "turn-0".to_owned(),
            shown: BTreeSet::new(),
            named: BTreeSet::new(),
            owed: BTreeSet::new(),
            late: Vec::new(),
            steps: Vec::new(),
        }
    }

    /// A number below `bound`, drawn by a linear congruence, the same each time for one seed.
    fn below(&mut self, bound: usize) -> usize {
        self.drawn = (self.drawn)
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.drawn >> 33).unwrap() % bound
    }

    /// The next name for an act or a turn.
    fn next(&mut self, of: &str) -> String {
        self.made += 1;
        format!("{of}-{}", self.made)
    }

    /// The tasks ana reads at one of `positions`.
    fn at(&self, positions: &[&str]) -> Vec<String> {
        (self.tasks.iter())
            .filter(|task| positions.contains(&position(&self.world, task).as_str()))
            .cloned()
            .collect()
    }

    /// One of `tasks`, drawn; none where there is none.
    fn one(&mut self, tasks: &[String]) -> Option<String> {
        (!tasks.is_empty()).then(|| tasks[self.below(tasks.len())].clone())
    }

    /// The act `act` of `task` by `who`, through the wire.
    fn act(&mut self, who: &str, act: &str, task: &str) {
        let content = if act == "answer" {
            r#","content":"done""#
        } else {
            ""
        };
        let id = self.next("act");
        lands(&self.world, who, &acting(who, &id, act, task, content));
        self.steps.push(format!("{who} {act} {task}"));
    }

    /// Ana sends bo a task, with a deadline or none.
    fn send(&mut self) {
        let id = self.next("send");
        let deadline = if self.below(3) == 0 {
            format!(r#",["deadline","{}"]"#, self.now + 600)
        } else {
            String::new()
        };
        let line = format!(
            r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"{deadline}],"content":"{id}"}}"#
        );
        lands(&self.world, "ana", &line);
        self.tasks.push(format!("task-{}", self.tasks.len() + 1));
        self.steps.push("ana sends".to_owned());
    }

    /// Bo pulls `fetch` into his turn, its answer going where `answer` says; returns whether it was
    /// refused `not_held`. Any other refusal leaves the turn.
    fn pull(&mut self, fetch: &[String], answer: Answer) -> bool {
        let named: Vec<&str> = fetch.iter().map(String::as_str).collect();
        let line = pulling(&self.turn, &named);
        self.steps
            .push(format!("bo pulls {named:?} into {}, {answer:?}", self.turn));
        self.named.extend(fetch.iter().cloned());
        if answer != Answer::Received {
            self.owed.extend(fetch.iter().cloned());
        }
        if answer == Answer::GivenUp {
            self.late.push(line);
            return false;
        }
        if answer == Answer::LostByTheStore {
            (self.world.machine.store().inner()).arm(Lost::BeforeTheAnswer);
        }
        match signalled(&self.world, "bo", &line) {
            Ok(Heard::Kept(Signalled::Pull(kept))) if answer == Answer::Received => {
                (self.shown).extend(
                    kept.shown
                        .iter()
                        .map(|shown| shown.task.as_str().to_owned()),
                );
            }
            Ok(Heard::Refused { refusal, .. }) if refusal == Refusal::not_held() => return true,
            Ok(Heard::Refused { .. }) => self.leave(),
            _ => {}
        }
        false
    }

    /// Bo takes `task`; where a pull of his turn named it, so that the turn may have fetched it, he
    /// owes it a pull again before he attends.
    fn take(&mut self, task: &str) {
        self.act("bo", "take", task);
        if self.named.contains(task) {
            self.owed.insert(task.to_owned());
        }
    }

    /// A pull bo gave up lands, if one is still on its way, its answer reaching nobody.
    fn land(&mut self) {
        if let Some(line) = self.late.pop() {
            let came = signalled(&self.world, "bo", &line);
            self.steps
                .push(format!("late, {line} lands: {}", came.is_ok()));
        }
    }

    /// Bo leaves his turn as it stands, and goes on in a new one.
    fn leave(&mut self) {
        self.turn = self.next("turn");
        self.shown.clear();
        self.named.clear();
        self.owed.clear();
    }

    /// Bo attends his turn, as the wire says a runtime does: he first pulls again, at his own seat,
    /// the tasks he owes it that he still holds, and is answered; where that pull is refused
    /// `not_held`, he makes it again a task at a time, giving up each refused; where he holds none of
    /// them, he owes nothing. A pull given up may land after his. Returns how many tasks the attend
    /// ended, each of which an answer bo received in the turn showed.
    fn attend(&mut self) -> usize {
        let held = self.at(&["taken", "working"]);
        let owed: Vec<String> = (held.iter())
            .filter(|task| self.owed.contains(*task))
            .cloned()
            .collect();
        if !owed.is_empty() && self.pull(&owed, Answer::Received) {
            for task in &owed {
                self.pull(std::slice::from_ref(task), Answer::Received);
            }
        }
        self.land();
        let id = self.next("attend");
        let came = spoken(&self.world, "bo", &attending(&id, &self.turn));
        self.steps
            .push(format!("bo attends {}: {}", self.turn, came.is_ok()));
        let mut ended = 0;
        if matches!(came, Ok(Acted::Receipt(_))) {
            for task in &held {
                if field(&self.world, task, "detail").as_deref() == Some("attention") {
                    assert!(
                        self.shown.contains(task),
                        "{task} was ended, and bo was never shown it in {}: {:#?}",
                        self.turn,
                        self.steps
                    );
                    ended += 1;
                }
            }
        }
        self.leave();
        ended
    }

    /// Takes one step, drawn, and returns how many tasks it ended by attention.
    fn step(&mut self) -> usize {
        match self.below(16) {
            0 | 1 if self.tasks.len() < TASKS => self.send(),
            0..=3 => {
                let waiting = self.at(&["waiting"]);
                if let Some(task) = self.one(&waiting) {
                    self.take(&task);
                }
            }
            4..=7 => {
                let held = self.at(&["taken", "working"]);
                let first = self.one(&held);
                let fetch: BTreeSet<String> = first.into_iter().chain(self.one(&held)).collect();
                let answer = match self.below(6) {
                    0 => Answer::LostToTheClient,
                    1 => Answer::LostByTheStore,
                    2 => Answer::GivenUp,
                    _ => Answer::Received,
                };
                if !fetch.is_empty() {
                    self.pull(&fetch.into_iter().collect::<Vec<_>>(), answer);
                }
            }
            8..=10 => {
                let held = self.at(&["taken", "working"]);
                if let Some(task) = self.one(&held) {
                    signalled(&self.world, "bo", &reporting("agent/bo", &task)).unwrap();
                    self.steps.push(format!("bo reports a cursor of {task}"));
                }
            }
            11 => {
                let held = self.at(&["taken", "working"]);
                if let Some(task) = self.one(&held) {
                    let act = ["report", "release", "answer", "cancel"][self.below(4)];
                    self.act(if act == "cancel" { "ana" } else { "bo" }, act, &task);
                }
            }
            12 if self.below(2) == 0 => {
                let id = self.next("session");
                let line = BO.replace(r#""id":"b1""#, &format!(r#""id":"{id}""#));
                lands(&self.world, "bo", &line);
                self.steps.push("a new session of bo's".to_owned());
                self.leave();
            }
            12 => {
                self.now += 700;
                self.world.at(self.now);
                self.world.react().unwrap();
                self.steps.push(format!("the time is {}", self.now));
            }
            13 if self.below(2) == 0 => self.leave(),
            13 => self.land(),
            _ => return self.attend(),
        }
        0
    }
}

/// Whatever an `attend` ends, an answer its agent received in that turn showed.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: eight walks drawn from a seed, each of 48 steps through the wire: ana sends bo up to five
/// tasks, some with a deadline, and cancels some; bo takes them, pulls one or two into his turn,
/// the answer received, or lost for good on its way from the store or to him, or given up, the pull
/// landing after others; he reports a cursor of any task he holds, reports on one, releases or
/// answers it, attends or leaves his turn, or dies and starts again at his seat; and the clock
/// moves on, and the courier passes. Bo attends as the wire says a runtime does: he first pulls
/// again the tasks that a pull of the turn that went unanswered named, and those of the turn he
/// took again, that he still holds, and is answered, and a pull he gave up may land between that
/// answer and his attend.
///
/// Expected behavior:
/// - each task an attend ends was shown in an answer bo received in that turn;
/// - the walks end at least ten tasks so, or they would hold nothing.
#[test]
fn whatever_an_attend_ends_an_answer_received_in_its_turn_showed() {
    let mut ended = 0;
    for seed in 0..WALKS {
        let mut walk = Walk::new(seed);
        for _ in 0..STEPS {
            ended += walk.step();
        }
    }
    assert!(ended >= 10, "the walks ended {ended} tasks by attention");
}
