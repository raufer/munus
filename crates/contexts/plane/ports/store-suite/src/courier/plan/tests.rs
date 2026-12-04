// SPDX-License-Identifier: Apache-2.0
//! The courier's plans against the judgment of what is due: what each plan asks is what a right
//! store answers from what the plan wrote, so that the plans and the judgment cannot drift apart;
//! and each wrong rule of the due list gives an answer that some plan finds.

use std::collections::BTreeMap;

use kernel::shape::ledger::{Bookmark, Signal, Time};
use store::Due;

use super::{
    Ask, Stage, after, answer, asked, judged, kept_alone, kinds, moved, moves, read_on, spread,
};
use crate::fixture::{EMPTY, at, id, space};
use crate::judge;

/// Names how a store keeps the due list: the right rule, or one wrong in one way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rule {
    /// A fact's one due time, which a step makes, moves or removes and a signal moves only where
    /// it stands and the fact's last move is at or before the signal's bookmark.
    Right,
    /// An item for a fact and one for each kind of signal kept about it.
    EachKind,
    /// The later of a fact's due time and every signal's about it.
    Later,
    /// A signal with a due time makes one where none stands.
    Makes,
    /// The fact's last move compared before the bookmark strictly.
    Strictly,
    /// The space's head compared with the bookmark in place of the fact's last move.
    Head,
    /// The revisions compared alone.
    RevisionAlone,
    /// The revision compared first, then the generation.
    RevisionFirst,
    /// A value that states no due time clears the fact's.
    NoneClears,
    /// A step that states no due time keeps the old one.
    StepNoneKeeps,
    /// A step that states the same due time again is no move.
    SameIsNoMove,
    /// A signal moves the fact of its id in every space.
    EverySpace,
    /// What is due by a time leaves out what falls due at it.
    BeforeTime,
    /// What is read on after an item holds the item.
    AfterHolds,
    /// What is read on after an item is what falls due after its time alone.
    AfterItsTime,
    /// Those due at one time come in the order of id, then space.
    IdBeforeSpace,
}

/// Every wrong rule.
const WRONG: [Rule; 15] = [
    Rule::EachKind,
    Rule::Later,
    Rule::Makes,
    Rule::Strictly,
    Rule::Head,
    Rule::RevisionAlone,
    Rule::RevisionFirst,
    Rule::NoneClears,
    Rule::StepNoneKeeps,
    Rule::SameIsNoMove,
    Rule::EverySpace,
    Rule::BeforeTime,
    Rule::AfterHolds,
    Rule::AfterItsTime,
    Rule::IdBeforeSpace,
];

/// Returns every plan of the courier's clauses, by name, with the far time of the first.
fn plans() -> [(&'static str, Vec<Stage>); 7] {
    [
        ("asked", asked(1_000_007)),
        ("spread", spread()),
        ("read_on", read_on()),
        ("moved", moved()),
        ("moves", moves()),
        ("kept_alone", kept_alone()),
        ("kinds", kinds()),
    ]
}

/// What a store keeps of a plan under a rule: each fact's due time and last move, each space's
/// head, and each signal's due time by its kind.
#[derive(Default)]
struct Kept {
    /// Each fact, by space and id: its due time and its last move.
    facts: BTreeMap<(&'static str, &'static str), (Option<u64>, Bookmark)>,
    /// Each space's head.
    heads: BTreeMap<&'static str, Bookmark>,
    /// Each signal's due time, by space, what it names and its kind.
    signals: BTreeMap<(&'static str, &'static str, Signal), Option<u64>>,
}

impl Kept {
    /// Applies a stage's landed steps under a rule.
    fn stepped(&mut self, stage: &Stage, rule: Rule) {
        if stage.refused {
            return;
        }
        let mut spaces: Vec<&str> = stage.facts.iter().map(|timed| timed.space).collect();
        spaces.sort_unstable();
        spaces.dedup();
        for name in spaces {
            let on = self.heads.get(name).copied().unwrap_or(EMPTY);
            let head = after(on, stage);
            self.heads.insert(name, head);
            for timed in stage.facts.iter().filter(|timed| timed.space == name) {
                let before = self.facts.get(&(timed.space, timed.id)).copied();
                let due = match (rule, before) {
                    (Rule::StepNoneKeeps, Some((old, _))) if timed.due.is_none() => old,
                    _ => timed.due,
                };
                let moved = match (rule, before) {
                    (Rule::SameIsNoMove, Some((old, last))) if old == due => last,
                    _ => head,
                };
                self.facts.insert((timed.space, timed.id), (due, moved));
            }
        }
    }

    /// Applies a stage's signals under a rule, in order.
    fn signalled(&mut self, stage: &Stage, rule: Rule) {
        for signal in &stage.signals {
            let decided = at(signal.decided.0, signal.decided.1);
            self.signals
                .insert((signal.space, signal.id, signal.kind), signal.due);
            if matches!(rule, Rule::EachKind | Rule::Later) {
                continue;
            }
            let head = self.heads.get(signal.space).copied().unwrap_or(EMPTY);
            let named: Vec<(&'static str, &'static str)> = self
                .facts
                .keys()
                .filter(|(s, about)| {
                    *about == signal.id && (*s == signal.space || rule == Rule::EverySpace)
                })
                .copied()
                .collect();
            for thing in named {
                let Some((due, moved)) = self.facts.get(&thing).copied() else {
                    continue;
                };
                let since = match rule {
                    Rule::Strictly => moved < decided,
                    Rule::Head => head <= decided,
                    Rule::RevisionAlone => moved.revision <= decided.revision,
                    Rule::RevisionFirst => {
                        (moved.revision, moved.generation) <= (decided.revision, decided.generation)
                    }
                    Rule::Right
                    | Rule::EachKind
                    | Rule::Later
                    | Rule::Makes
                    | Rule::NoneClears
                    | Rule::StepNoneKeeps
                    | Rule::SameIsNoMove
                    | Rule::EverySpace
                    | Rule::BeforeTime
                    | Rule::AfterHolds
                    | Rule::AfterItsTime
                    | Rule::IdBeforeSpace => moved <= decided,
                };
                let stands = due.is_some() || rule == Rule::Makes;
                let new = match signal.due {
                    Some(time) => Some(time),
                    None if rule == Rule::NoneClears => None,
                    None => continue,
                };
                if since && stands {
                    self.facts.insert(thing, (new, moved));
                }
            }
        }
    }

    /// Returns what falls due by a time under a rule, after the item a question names where it
    /// names one, in the order of due time, space and id, at most its limit.
    fn due(&self, ask: &Ask, limit: usize, rule: Rule) -> Vec<(u64, &'static str, &'static str)> {
        let by = ask.by;
        let facts = self
            .facts
            .iter()
            .filter_map(|(thing, (due, _))| due.map(|due| (*thing, due)));
        let mut items: Vec<(u64, &str, &str)> = match rule {
            Rule::EachKind => facts
                .chain(
                    self.signals
                        .iter()
                        .filter_map(|((s, about, _), due)| due.map(|due| ((*s, *about), due))),
                )
                .map(|((s, about), due)| (due, s, about))
                .collect(),
            Rule::Later => {
                let mut later: BTreeMap<(&str, &str), u64> = facts.collect();
                for ((s, about, _), due) in &self.signals {
                    if let (Some(due), Some(standing)) = (due, later.get_mut(&(*s, *about))) {
                        *standing = (*standing).max(*due);
                    }
                }
                later
                    .into_iter()
                    .map(|((s, about), due)| (due, s, about))
                    .collect()
            }
            Rule::Right
            | Rule::Makes
            | Rule::Strictly
            | Rule::Head
            | Rule::RevisionAlone
            | Rule::RevisionFirst
            | Rule::NoneClears
            | Rule::StepNoneKeeps
            | Rule::SameIsNoMove
            | Rule::EverySpace
            | Rule::BeforeTime
            | Rule::AfterHolds
            | Rule::AfterItsTime
            | Rule::IdBeforeSpace => facts.map(|((s, about), due)| (due, s, about)).collect(),
        };
        items.retain(|(due, _, _)| {
            if rule == Rule::BeforeTime {
                *due < by
            } else {
                *due <= by
            }
        });
        if rule == Rule::IdBeforeSpace {
            items.sort_unstable_by_key(|(due, s, about)| (*due, *about, *s));
        } else {
            items.sort_unstable();
        }
        if let Some((s, about, at)) = ask.after {
            let item = (at, s, about);
            items.retain(|one| match rule {
                Rule::AfterHolds => *one >= item,
                Rule::AfterItsTime => one.0 > at,
                Rule::IdBeforeSpace => (one.0, one.2, one.1) > (at, about, s),
                Rule::Right
                | Rule::EachKind
                | Rule::Later
                | Rule::Makes
                | Rule::Strictly
                | Rule::Head
                | Rule::RevisionAlone
                | Rule::RevisionFirst
                | Rule::NoneClears
                | Rule::StepNoneKeeps
                | Rule::SameIsNoMove
                | Rule::EverySpace
                | Rule::BeforeTime => *one > item,
            });
        }
        items.truncate(limit);
        items
    }
}

/// Returns, for each stage of a plan replayed under a rule, what is due for each question, and
/// whether a limit of a question from the start cuts between two items due at one time.
fn replayed(plan: &[Stage], rule: Rule) -> Vec<(Vec<Vec<Due>>, bool)> {
    let mut kept = Kept::default();
    let mut stages = Vec::new();
    for stage in plan {
        kept.stepped(stage, rule);
        kept.signalled(stage, rule);
        let mut answers = Vec::new();
        let mut cut = false;
        for ask in &stage.asks {
            let whole = kept.due(ask, usize::MAX, rule);
            if let (None, Some(last), Some(next)) = (
                ask.after,
                whole.get(ask.limit.wrapping_sub(1)),
                whole.get(ask.limit),
            ) {
                cut |= last.0 == next.0;
            }
            let due = kept.due(ask, ask.limit, rule);
            answers.push(
                due.into_iter()
                    .map(|(time, s, about)| Due {
                        space: space(s),
                        about: id(about),
                        at: Time(time),
                    })
                    .collect(),
            );
        }
        stages.push((answers, cut));
    }
    stages
}

/// What each plan asks is what a right store answers from what it wrote.
///
/// Scenario: the seven plans of the courier's clauses, each replayed as a right store keeps it:
/// each fact's one due time, which the landed steps make, move or remove, and which a signal with
/// a due time moves where it stands and the fact's last step is at or before the bookmark the
/// signal was decided at; and what falls due at or before each time asked, after the item it
/// names where it names one, in the order of due time, space and id, at most its limit.
///
/// Expected behavior:
/// - the judgment of each answer the plan states holds it against the replayed one, in its order
///   exactly where the question reads on after an item;
/// - no limit asked from the start cuts between two items due at one time.
#[test]
fn what_each_plan_asks_is_what_a_right_store_answers_from_what_it_wrote() {
    for (name, plan) in plans() {
        let replayed = replayed(&plan, Rule::Right);

        for (n, (stage, (answers, cut))) in plan.iter().zip(&replayed).enumerate() {
            for (ask, right) in stage.asks.iter().zip(answers) {
                let what = format!("plan `{name}`, stage {n}, by {}", ask.by);
                assert_eq!(judged(&what, right, ask), Ok(()));
            }
            assert!(!cut, "plan `{name}` cuts a tie at stage {n}");
        }
    }
}

/// Each wrong rule of the due list gives an answer that some plan finds.
///
/// Scenario: the seven plans of the courier's clauses replayed under each wrong rule: an item for
/// each kind of signal beside the fact's; the later of the fact's and the signals' times; a signal
/// making a due time where none stands; the last move compared strictly, by the space's head, by
/// the revision alone, or by the revision first; a value stating none clearing the due time; a
/// step stating none keeping the old one; a step stating the same time being no move; a signal
/// moving the fact of its id in every space; what is due by a time leaving out that time; what is
/// read on after an item holding it, or reading on after its time alone; and those due at one
/// time ordered by id before space.
///
/// Expected behavior:
/// - for each wrong rule, the judgment of the plans finds at least one answer.
#[test]
fn each_wrong_rule_of_the_due_list_gives_an_answer_that_some_plan_finds() {
    let unseen: Vec<Rule> = WRONG
        .into_iter()
        .filter(|rule| {
            plans().iter().all(|(_, plan)| {
                plan.iter()
                    .zip(replayed(plan, *rule))
                    .all(|(stage, (answers, _))| {
                        (stage.asks.iter().zip(&answers))
                            .all(|(ask, wrong)| judged("wrong", wrong, ask).is_ok())
                    })
            })
        })
        .collect();

    assert_eq!(unseen, Vec::<Rule>::new());
}

/// An answer by the store's own clock is found by the plan that asks by the time given.
///
/// Scenario: the plan that asks by 2, by a far time and by 0, answered by a store whose clock
/// reads 3 and which gives what is due by its clock whatever time is asked.
///
/// Expected behavior:
/// - each of the three answers is found.
#[test]
fn an_answer_by_the_store_s_own_clock_is_found() {
    let plan = asked(1_000_007);
    let by_its_clock = |ask: &Ask| -> Vec<Due> {
        let mut own = ask.clone();
        own.due = [("a", "d1", 1), ("a", "d2", 2), ("a", "d3", 3)].to_vec();
        answer(&own)
    };

    let found: Vec<_> = plan
        .iter()
        .flat_map(|stage| &stage.asks)
        .map(|ask| judge::due("asked", &by_its_clock(ask), &answer(ask)))
        .collect();

    assert_eq!(found.len(), 3);
    assert!(found.iter().all(Result::is_err), "{found:?}");
}
