// SPDX-License-Identifier: Apache-2.0
//! A space that answers the kernel's questions from its own state, as a store and the seams
//! would, for the tests of saying and owing: each act goes through admission, and its verdict is
//! folded by the kernel's own `apply`. It decides nothing.

use std::collections::BTreeMap;

use munus_kernel::acts::{Made, Stated, Taking};
use munus_kernel::admit::Admit;
use munus_kernel::ledger::{State, apply};
use munus_kernel::saying::{task, turn};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::{Answers, Asked, NotBuilt, Question, Verdict, decide, kind};
use munus_kernel::shape::ledger::{
    Bookmark, Digest, Entry, Fact, Generation, Grouped, Id, Revision, Time,
};
use munus_kernel::shape::machine::Refusal;
use munus_kernel::shape::parties::{
    Attributes, Author, Capacity, Chain, Credential, Party, Principal,
};
use munus_kernel::shape::seats::{Eligible, Hold, Holder, Live, Places, Region, Seat};
use munus_kernel::shape::task::Task;

use crate::talk::{declaration, line, name, principal, scope, seat, space};

mod turns;

/// The most rounds an act is given.
pub(super) const ROUNDS: usize = 16;

/// A space: its state, the ids made of each kind, the lines in force, and the time.
#[derive(Clone, Debug, Default)]
pub struct World {
    /// The fold of every verdict from the start.
    pub state: State,
    /// The ids made of each kind, by its word.
    pub made: BTreeMap<String, u32>,
    /// The acts made, for their ids.
    pub acts: u32,
    /// The time.
    pub now: Time,
    /// The cursors reported, shown through, by registration and seat.
    pub shown: BTreeMap<(Id, Seat), u64>,
    /// The lines of the grammar in force beside the repeats guard, by their names.
    pub lines: Vec<munus_kernel::shape::ledger::Name>,
    /// The clauses of the charter in force after the grammar's lines, those that gate a send.
    pub charter: Vec<munus_kernel::shape::rules::Clause>,
}

/// What an act came to: admitted or gated, with its verdict; refused, with its refusal; or a
/// check not built.
pub type Came = Result<Result<Verdict, Refusal>, NotBuilt>;

impl World {
    /// A space whose owner declared `agent`, an agent's role, and `review`, a role of two places,
    /// in which each of `agents` registered its own agent's seat, and each of `reviewers` bound
    /// `review/space` as its agent's seat.
    pub fn new(agents: &[&str], reviewers: &[&str]) -> Self {
        let mut world = Self::default();
        let mut review = declaration();
        review.keys = false;
        review.places = Some(Places {
            lower: 1,
            upper: Some(2),
        });
        review.eligible = Some(Eligible::Any);
        let roles = [
            munus_kernel::acts::rule::Rule::Role {
                name: name("agent"),
                declaration: declaration(),
            },
            munus_kernel::acts::rule::Rule::Role {
                name: name("review"),
                declaration: review,
            },
        ];
        for rule in roles {
            world.must("owner", None, Stated::Rule(rule));
        }
        for who in agents {
            let take = Take {
                seat: seat("agent", who),
                incarnation: None,
            };
            world.must(who, None, Stated::Take(Taking::Seat(take)));
        }
        for who in reviewers {
            let take = Take {
                seat: seat("review", "space"),
                incarnation: None,
            };
            world.must(
                who,
                Some(seat("agent", who)),
                Stated::Take(Taking::Seat(take)),
            );
        }
        world
    }

    /// Makes an act that must be admitted.
    pub fn must(&mut self, who: &str, seat: Option<Seat>, stated: Stated) -> Verdict {
        match self.act(who, seat, stated) {
            Ok(Ok(verdict)) => verdict,
            Ok(Err(refusal)) => panic!("refused {refusal:?}"),
            Err(what) => panic!("not built: {what:?}"),
        }
    }

    /// Makes an act by `who`, as `seat`, under the next id, and folds what it came to.
    pub fn act(&mut self, who: &str, seat: Option<Seat>, stated: Stated) -> Came {
        self.acts += 1;
        let made = Made {
            credential: Credential(who.to_owned()),
            space: space(),
            seat,
            capacity: None,
            id: Id(format!("act-{}", self.acts)),
            digest: Digest(format!("act-{}'s", self.acts)),
            stated,
        };
        self.decided(&made)
    }

    /// What `who`, reading as `at`, sees of `thing`, decided by projection over the state.
    pub fn seen(
        &self,
        who: &str,
        at: &Seat,
        thing: munus_kernel::project::Thing,
    ) -> munus_kernel::project::Seen {
        let read = munus_kernel::project::Read {
            reader: munus_kernel::project::Reader {
                credential: Credential(who.to_owned()),
                seat: at.clone(),
                capacity: None,
            },
            of: thing,
        };
        let mut known = Answers::default();
        let mut handed = BTreeMap::new();
        for _ in 0..ROUNDS {
            match decide::<munus_kernel::project::Project>(&read, self.now, &known)
                .expect("answers that fit")
            {
                Asked::Output(seen) => return seen,
                Asked::NotBuilt(what) => panic!("not built: {what:?}"),
                Asked::Questions(questions) => {
                    for question in &questions {
                        self.answer(question, &mut handed, &mut known);
                    }
                }
            }
        }
        panic!("no read in {ROUNDS} rounds")
    }

    /// Decides `made` and folds its verdict.
    pub fn decided(&mut self, made: &Made) -> Came {
        let mut known = Answers::default();
        let mut handed = BTreeMap::new();
        for _ in 0..ROUNDS {
            match decide::<Admit>(made, self.now, &known).expect("answers that fit") {
                Asked::Output(verdict) => {
                    // An id is made only for what an act that was admitted makes.
                    if verdict.act.is_ok() {
                        for (kind, most) in handed {
                            *self.made.entry(kind).or_default() += most;
                        }
                    }
                    self.state = apply(std::mem::take(&mut self.state), &verdict);
                    return Ok(match &verdict.act {
                        Ok(_) => Ok(verdict),
                        Err(refusal) => Err(refusal.clone()),
                    });
                }
                Asked::NotBuilt(what) => return Err(what),
                Asked::Questions(questions) => {
                    for question in &questions {
                        self.answer(question, &mut handed, &mut known);
                    }
                }
            }
        }
        panic!("no verdict in {ROUNDS} rounds")
    }

    /// The task `id`, at its last value.
    pub fn task(&self, id: &Id) -> Option<&Task> {
        match self.state.facts.get(id) {
            Some(Fact::Task(found)) => Some(found),
            Some(Fact::Role(_) | Fact::Hold(_) | Fact::Message(_) | Fact::Gated(_)) | None => None,
        }
    }

    /// Every task, at its last value.
    pub fn tasks(&self) -> Vec<&Task> {
        self.state
            .facts
            .values()
            .filter_map(|fact| match fact {
                Fact::Task(found) => Some(found),
                Fact::Role(_) | Fact::Hold(_) | Fact::Message(_) | Fact::Gated(_) => None,
            })
            .collect()
    }

    /// The place of the last entry.
    fn head(&self) -> Bookmark {
        self.state.entries.last().map_or(
            Bookmark {
                generation: Generation(1),
                revision: Revision(0),
            },
            |entry| Bookmark {
                generation: entry.generation,
                revision: entry.revision,
            },
        )
    }

    /// Every live hold.
    fn live(&self) -> impl Iterator<Item = &Live> {
        self.state.facts.values().filter_map(|fact| match fact {
            Fact::Hold(Hold::Live(live)) => Some(live),
            Fact::Hold(Hold::Ended(_))
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_) => None,
        })
    }

    /// `who`'s live registration of `at`.
    fn registration(&self, who: &Principal, at: &Seat) -> Option<&Live> {
        self.live().find(|live| {
            live.holder == Holder::Principal(who.clone()) && live.region == Region::Seat(at.clone())
        })
    }

    /// Answers one question from the state into `known`.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each kind of question, closed"
    )]
    pub fn answer(
        &self,
        question: &Question,
        handed: &mut BTreeMap<String, u32>,
        known: &mut Answers,
    ) {
        let state = &self.state;
        match question {
            Question::Principal(credential) => known.put::<kind::Principal>(
                credential.clone(),
                (Principal(name(&credential.0)), Attributes::new()),
            ),
            Question::Entry(key) => {
                let found = state
                    .entries
                    .iter()
                    .find(|entry| entry.id == key.2 && by(entry, &key.0, key.1.as_ref()));
                known.put::<kind::Entry>(key.clone(), found.cloned());
            }
            Question::Owner(_) => known.put::<kind::Owner>(scope(), Some(principal("owner"))),
            Question::Chain(key) => {
                let (who, at, capacity) = key;
                let mut held = self
                    .live()
                    .filter(|live| live.holder == Holder::Seat(at.clone()));
                let binding = capacity.as_ref().and_then(|capacity| match capacity {
                    Capacity::Hold(id) => held.find(|live| live.id == *id),
                    Capacity::Seat(named) => held
                        .filter(|live| munus_kernel::seats::region::covers(&live.region, named))
                        .min_by_key(|live| {
                            (live.region != Region::Seat(named.clone()), live.taken)
                        }),
                    Capacity::Grant(_) => None,
                });
                let chain = self.registration(who, at).map(|registration| Chain {
                    registration: registration.clone(),
                    binding: binding.cloned(),
                });
                known.put::<kind::Chain>(key.clone(), chain);
            }
            Question::Hold(id) => {
                let found = match state.facts.get(id) {
                    Some(Fact::Hold(hold)) => Some(hold.clone()),
                    Some(Fact::Role(_) | Fact::Message(_) | Fact::Task(_) | Fact::Gated(_))
                    | None => None,
                };
                known.put::<kind::Hold>(id.clone(), found);
            }
            Question::Begun(at) => {
                let begun = state
                    .facts
                    .values()
                    .filter(|fact| match fact {
                        Fact::Hold(Hold::Live(live)) => live.region == *at,
                        Fact::Hold(Hold::Ended(ended)) => ended.region == *at,
                        Fact::Role(_) | Fact::Message(_) | Fact::Task(_) | Fact::Gated(_) => false,
                    })
                    .count();
                known.put::<kind::Begun>(at.clone(), u64::try_from(begun).unwrap_or(u64::MAX));
            }
            Question::Revoked(key) => known.put::<kind::Revoked>(key.clone(), false),
            Question::Offered(key) => known.put::<kind::Offered>(key.clone(), false),
            Question::Holders(at) => {
                let holders = self
                    .live()
                    .filter(|live| live.region == Region::Seat(at.clone()))
                    .map(|live| Hold::Live(live.clone()))
                    .collect();
                known.put::<kind::Holders>(at.clone(), holders);
            }
            Question::Held(at) => {
                let held = self
                    .live()
                    .filter(|live| live.holder == Holder::Seat(at.clone()))
                    .map(|live| Hold::Live(live.clone()))
                    .collect();
                known.put::<kind::Held>(at.clone(), held);
            }
            Question::Overlapping(at) => {
                let met = self
                    .live()
                    .filter(|live| munus_kernel::seats::region::overlaps(&live.region, at))
                    .map(|live| Hold::Live(live.clone()))
                    .collect();
                known.put::<kind::Overlapping>(at.clone(), met);
            }
            Question::Role(named) => {
                known.put::<kind::Role>(named.clone(), state.roles.get(named).cloned());
            }
            Question::Roles(()) => {
                known.put::<kind::Roles>((), state.roles.keys().cloned().collect());
            }
            Question::Rules(key) => {
                let mut lines = vec![line("repeats")];
                lines.extend(self.lines.iter().map(|named| line(&named.0)));
                lines.extend(self.charter.iter().cloned());
                known.put::<kind::Rules>(key.clone(), lines);
            }
            Question::Measure(key) => {
                let counted = match key.1.as_slice() {
                    [
                        Grouped::Party(from),
                        Grouped::Party(to),
                        Grouped::Digest(content),
                        Grouped::About(_),
                    ] => self
                        .tasks()
                        .into_iter()
                        .filter(|found| {
                            task::unattended(found)
                                && task::sender(task::envelope(found)) == Some(from)
                                && Party::Seat(task::to(found).clone()) == *to
                                && self.content(task::message(found)) == Some(content)
                        })
                        .count(),
                    [Grouped::Party(Party::Seat(at))] => self
                        .tasks()
                        .into_iter()
                        .filter(|found| task::to(found) == at && task::unattended(found))
                        .count(),
                    _ => 0,
                };
                known.put::<kind::Measure>(key.clone(), i64::try_from(counted).unwrap_or(i64::MAX));
            }
            Question::Sum(key) => known.put::<kind::Sum>(key.clone(), 0),
            Question::Budget(key) => {
                known.put::<kind::Budget>(key.clone(), state.budgets.get(key).cloned());
            }
            Question::Meter(named) => known.put::<kind::Meter>(named.clone(), None),
            Question::Task(id) => known.put::<kind::Task>(id.clone(), self.task(id).cloned()),
            Question::Sourced(id) => {
                let held = state
                    .facts
                    .values()
                    .filter_map(|fact| match fact {
                        Fact::Task(found) => Some(found),
                        Fact::Role(_) | Fact::Message(_) | Fact::Hold(_) | Fact::Gated(_) => None,
                    })
                    .filter(|found| task::custody(found).is_some_and(|held| held.source == *id))
                    .cloned()
                    .collect();
                known.put::<kind::Sourced>(id.clone(), held);
            }
            Question::Message(id) => {
                let found = match state.facts.get(id) {
                    Some(Fact::Message(message)) => Some(message.clone()),
                    Some(Fact::Role(_) | Fact::Hold(_) | Fact::Task(_) | Fact::Gated(_)) | None => {
                        None
                    }
                };
                known.put::<kind::Message>(id.clone(), found);
            }
            Question::Head(at) => known
                .put::<kind::Head>(at.clone(), state.heads.get(at).cloned().unwrap_or_default()),
            Question::Turn(key) => {
                known.put::<kind::Turn>(key.clone(), state.turns.get(key).cloned());
            }
            Question::Shown(id) => {
                let shown = state
                    .turns
                    .values()
                    .filter(|found| {
                        turn::fetched(found)
                            .iter()
                            .any(|fetched| fetched.task == *id)
                    })
                    .cloned()
                    .collect();
                known.put::<kind::Shown>(id.clone(), shown);
            }
            Question::OpenTurn(key) => {
                let open = state
                    .turns
                    .iter()
                    .find_map(|((registration, _, named), found)| {
                        (*registration == key.0 && turn::open(found, self.now))
                            .then(|| named.clone())
                    });
                known.put::<kind::OpenTurn>(key.clone(), open);
            }
            Question::Cursor(key) => {
                let reported = self
                    .shown
                    .get(key)
                    .copied()
                    .or_else(|| self.state.cursors.get(key).map(|head| head.0));
                let shown = reported
                    .as_ref()
                    .map(|through| munus_kernel::shape::turn::Cursor {
                        generation: Generation(1),
                        position: munus_kernel::shape::turn::Head(*through),
                    });
                known.put::<kind::Cursor>(key.clone(), (None, shown));
            }
            Question::Door(id) => known.put::<kind::Door>(id.clone(), None),
            Question::Revision(()) => known.put::<kind::Revision>((), self.head()),
            Question::Worked(key) => {
                known.put::<kind::Worked>(key.clone(), state.worked.get(key).copied());
            }
            Question::Signal(key) => {
                known.put::<kind::Signal>(key.clone(), state.signals.get(key).map(|kept| kept.at));
            }
            Question::Made(key) => {
                let count = self.made.get(&key.0.0).copied().unwrap_or_default();
                let most = handed.entry(key.0.0.clone()).or_default();
                *most = (*most).max(key.1);
                known.put::<kind::Made>(key.clone(), Id(format!("{}-{}", key.0.0, count + key.1)));
            }
            Question::Epochs(_)
            | Question::Authorization(_)
            | Question::Members(_)
            | Question::Grant(_)
            | Question::Copies(_)
            | Question::Set(_)
            | Question::Gated(_)
            | Question::Without(_)
            | Question::Waiting(_)
            | Question::Due(_)
            | Question::Hands(_)
            | Question::Live(_)
            | Question::Nearest(_)
            | Question::Condition(_)
            | Question::Digest(_)
            | Question::Draw(_) => panic!("the world answers no {question:?}"),
        }
    }

    /// The digest of a message's content.
    fn content(&self, id: &Id) -> Option<&Digest> {
        match self.state.facts.get(id) {
            Some(Fact::Message(message)) => Some(&message.content),
            Some(Fact::Role(_) | Fact::Hold(_) | Fact::Task(_) | Fact::Gated(_)) | None => None,
        }
    }
}

/// Whether `entry` is `who`'s act as `at`, or as none for the owner.
fn by(entry: &Entry, who: &Principal, at: Option<&Seat>) -> bool {
    match &entry.author {
        Author::Principal {
            principal,
            seat,
            capacity: _,
            chain: _,
        } => at.is_some_and(|at| principal == who && seat == at),
        Author::Owner(owner) => at.is_none() && owner == who,
        Author::Plane(_) => false,
    }
}
