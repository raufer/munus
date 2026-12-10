// SPDX-License-Identifier: Apache-2.0
//! The kit's driver in process: each call made through the machine, over the embedded store
//! opened in memory behind the storage suite's wrapper that injects faults, with a clock the
//! driver moves. It keeps nothing of what it was told but the clock and the count of its own
//! acts: every answer is the machine's, so that a journey judges the machine and not the driver.
//!
//! Its space is `kit`, owned by `owner`, who declares the role `agent`, whose seats are keys and
//! open to any principal; an agent named `ana` is the principal `ana` at the seat `agent/ana`.
//! The lines that stand are those of §6.7 that a send meets, at their defaults. A store in memory
//! answers each call at its first poll, so each future is polled once, with no runtime.

use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll, Waker};

use kernel::acts::rule::Rule;
use kernel::acts::{Made, Stated, Taking};
use kernel::project::{Read, Reader, Seen, Thing};
use kernel::saying::send::{Addressed, Send};
use kernel::seats::declare::Declaration;
use kernel::seats::take::Take;
use kernel::shape::ledger::{Digest, Generation, Id, Name, Space, Time};
use kernel::shape::machine::Referred;
use kernel::shape::parties::{Credential, Principal};
use kernel::shape::rules::{Bound, Line, Share};
use kernel::shape::seats::{Eligible, Seat};
use kernel::shape::task;
use kernel::shape::turn::Item;
use kit::{Agent, Answer, Driver, Ending, Fault, Refusal, Said, Sent, Task};
use machine::{Admission, Failed, Machine, Pass, Setting, Standing};
use store::{Advance, Anchor, Anchored, Checkpoint, Error, MemoryAnchor};
use store_embedded::{Clock, Embedded, Memory};
use store_suite::{Faults, Point};

/// The clock of the driver's store: it reads what the driver moved it to.
#[derive(Clone, Debug, Default)]
struct Hands(Arc<AtomicU64>);

impl Clock for Hands {
    fn now(&self) -> Time {
        Time(self.0.load(Ordering::SeqCst))
    }
}

/// The anchor in memory that every machine the driver starts shares, so that one started again
/// finds the counts of made ids and the generations the last one left.
#[derive(Clone, Debug, Default)]
struct Shared(Arc<MemoryAnchor>);

impl Anchor for Shared {
    fn read(&self) -> impl Future<Output = Result<Anchored, Error>> + std::marker::Send {
        self.0.read()
    }

    fn advance(
        &self,
        to: Advance,
    ) -> impl Future<Output = Result<Anchored, Error>> + std::marker::Send {
        self.0.advance(to)
    }

    fn record(
        &self,
        checkpoint: Checkpoint,
    ) -> impl Future<Output = Result<Anchored, Error>> + std::marker::Send {
        self.0.record(checkpoint)
    }
}

/// The space the driver opened: the machine, the place that keeps its store, the anchor, and the
/// clock.
struct Opened {
    machine: Machine<Faults<Embedded<Hands>>, Shared>,
    /// The store in memory, kept while a machine's handle on it stands, and across a restart.
    place: Memory<Hands>,
    anchor: Shared,
    hands: Hands,
}

impl Opened {
    /// A machine over a new handle on the store, behind a wrapper with no fault armed, sharing
    /// the anchor.
    fn machine(
        place: &Memory<Hands>,
        anchor: &Shared,
    ) -> Result<Machine<Faults<Embedded<Hands>>, Shared>, String> {
        let store = place
            .open()
            .map_err(|error| format!("the store: {error:?}"))?;
        let setting = Setting {
            space: space(),
            owner: principal(OWNER),
            standing: lines(),
        };
        Ok(Machine::new(Faults::new(store), anchor.clone(), setting))
    }
}

/// The kit's driver in process.
pub struct InProcess {
    /// The name its store in memory is kept under, one store's while it stands.
    name: String,
    /// The space, once opened.
    opened: Option<Opened>,
    /// The acts the driver made, which name the ids of those its journey gives none.
    acts: u64,
}

impl InProcess {
    /// A driver whose store in memory is named `name`, which no other driver in the process may
    /// hold at once.
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            opened: None,
            acts: 0,
        }
    }

    /// The space opened, or what the driver answers where none is.
    fn opened<T>(&self) -> Result<&Opened, Answer<T>> {
        self.opened
            .as_ref()
            .ok_or_else(|| Answer::Failed("the driver has opened no space".to_owned()))
    }

    /// Admits `stated` by `who`, as `seat`, under `id`, through the machine.
    fn admit(
        &self,
        who: &str,
        seat: Option<Seat>,
        id: &str,
        stated: Stated,
        content: &[u8],
    ) -> Result<Admission, Answer<Sent>> {
        let opened = self.opened()?;
        let made = Made {
            credential: Credential(who.to_owned()),
            space: space(),
            seat,
            capacity: None,
            id: Id(id.to_owned()),
            digest: Digest(format!("{who}/{id}/{}", String::from_utf8_lossy(content))),
            stated,
        };
        answered(opened.machine.admit(&principal(who), &made, content)).map_err(failed)
    }

    /// Reads `thing` as `agent`, at its own seat, through the machine.
    fn read<T>(&self, agent: &Agent, thing: Thing) -> Result<Seen, Answer<T>> {
        let opened = self.opened()?;
        let read = Read {
            reader: Reader {
                credential: Credential(agent.0.clone()),
                seat: seat(&agent.0),
                capacity: None,
            },
            of: thing,
        };
        answered(opened.machine.read(&principal(&agent.0), &read)).map_err(failed)
    }

    /// The next id of the driver's own acts.
    fn next(&mut self) -> String {
        self.acts += 1;
        format!("kit-{}", self.acts)
    }
}

impl Driver for InProcess {
    fn open(&mut self) -> Answer<()> {
        let hands = Hands::default();
        let place = match Memory::new(&self.name, hands.clone()) {
            Ok(place) => place,
            Err(error) => return Answer::Failed(format!("the store: {error:?}")),
        };
        let anchor = Shared::default();
        let first = Advance {
            generations: vec![(space(), Generation(1))],
            ..Advance::default()
        };
        if let Err(error) = answered(anchor.advance(first)) {
            return Answer::Failed(format!("the anchor: {error:?}"));
        }
        let machine = match Opened::machine(&place, &anchor) {
            Ok(machine) => machine,
            Err(what) => return Answer::Failed(what),
        };
        self.opened = Some(Opened {
            machine,
            place,
            anchor,
            hands,
        });
        let id = self.next();
        unit(self.admit(OWNER, None, &id, declare(), b""))
    }

    fn register(&mut self, agent: &Agent) -> Answer<()> {
        let id = self.next();
        let take = Stated::Take(Taking::Seat(Take {
            seat: seat(&agent.0),
            incarnation: None,
        }));
        unit(self.admit(&agent.0, None, &id, take, b""))
    }

    fn send(&mut self, from: &Agent, said: &Said) -> Answer<Sent> {
        let now = match self.opened() {
            Ok(opened) => opened.hands.now().0,
            Err(answer) => return answer,
        };
        let send = Stated::Send(Send {
            to: Addressed::Seat(seat(&said.to.0)),
            content: Digest(said.text.clone()),
            deadline: Some(Time(now.saturating_add(said.within))),
            expires: None,
            budget: Vec::new(),
            turn: None,
            parent: None,
            about: None,
            reply_by: None,
            copies: 1,
            set: None,
        });
        let admitted = self.admit(
            &from.0,
            Some(seat(&from.0)),
            &said.id,
            send,
            said.text.as_bytes(),
        );
        match admitted {
            // A retry under its id is answered as the act it retries was (the machine's
            // `Retried`), so it reads as the first answer did.
            Ok(Admission::Landed { verdict, .. } | Admission::Retried { verdict }) => {
                match verdict.receipt.map(|receipt| receipt.refers) {
                    Some(Referred::One(task)) => Answer::Done(Sent { task: Task(task.0) }),
                    other @ (Some(Referred::Several(_)) | None) => Answer::Failed(format!(
                        "a send to one seat whose receipt refers to {other:?}"
                    )),
                }
            }
            Ok(Admission::Refused { verdict, .. }) => refused(&verdict.act),
            Err(answer) => answer,
        }
    }

    fn advance(&mut self, seconds: u64) -> Answer<()> {
        match self.opened() {
            Ok(opened) => {
                opened.hands.0.fetch_add(seconds, Ordering::SeqCst);
                Answer::Done(())
            }
            Err(answer) => answer,
        }
    }

    fn courier(&mut self) -> Answer<()> {
        match self.opened() {
            Ok(opened) => match answered(opened.machine.react()) {
                Ok(Pass::Quiet | Pass::Landed { .. }) => Answer::Done(()),
                Err(failed) => self::failed(failed),
            },
            Err(answer) => answer,
        }
    }

    fn endings(&mut self, agent: &Agent, task: &Task) -> Answer<Vec<Ending>> {
        let id = Id(task.0.clone());
        let served = match self.read(agent, Thing::Head(seat(&agent.0))) {
            Ok(Seen::Head(served)) => served
                .iter()
                .filter(|served| served.word == Item::Ending && served.fact == id)
                .count(),
            Ok(seen) => return Answer::Failed(format!("a head read as {seen:?}")),
            Err(answer) => return answer,
        };
        if served == 0 {
            return Answer::Done(Vec::new());
        }
        match self.read(agent, Thing::Task(id)) {
            Ok(Seen::Task {
                task: task::Task::Closed(closed),
                ..
            }) => Answer::Done(vec![ending(closed.ending); served]),
            Ok(seen) => Answer::Failed(format!("a task served as ended read as {seen:?}")),
            Err(answer) => answer,
        }
    }

    fn waiting(&mut self, agent: &Agent) -> Answer<usize> {
        match self.read(agent, Thing::Seat(seat(&agent.0))) {
            Ok(Seen::Seat {
                unattended, gated, ..
            }) => usize::try_from(unattended.saturating_add(gated)).map_or_else(
                |_| {
                    Answer::Failed(format!(
                        "a seat read as {unattended} unattended and {gated} gated"
                    ))
                },
                Answer::Done,
            ),
            Ok(seen) => Answer::Failed(format!("a seat read as {seen:?}")),
            Err(answer) => answer,
        }
    }

    fn waits(&mut self, sender: &Agent, task: &Task) -> Answer<bool> {
        match self.read(sender, Thing::Task(Id(task.0.clone()))) {
            Ok(seen) => Answer::Done(matches!(
                seen,
                Seen::Task {
                    unattended: true,
                    ..
                }
            )),
            Err(answer) => answer,
        }
    }

    fn restart(&mut self) -> Answer<()> {
        let Some(opened) = self.opened.as_mut() else {
            return Answer::Failed("the driver has opened no space".to_owned());
        };
        match Opened::machine(&opened.place, &opened.anchor) {
            Ok(machine) => {
                opened.machine = machine;
                Answer::Done(())
            }
            Err(what) => Answer::Failed(what),
        }
    }

    fn arm(&mut self, fault: Fault) -> Answer<()> {
        match self.opened() {
            Ok(opened) => {
                opened.machine.store().arm(match fault {
                    Fault::LoseTheNextAnswer => Point::BeforeTheAnswer,
                    Fault::FailTheNextCommit => Point::BeforeTheCommit,
                });
                Answer::Done(())
            }
            Err(answer) => answer,
        }
    }
}

/// The principal that owns the space.
const OWNER: &str = "owner";

/// The length of a day, in seconds.
const DAY: u64 = 86_400;

/// The space.
fn space() -> Space {
    Space(Name("kit".to_owned()))
}

/// The principal named `who`.
fn principal(who: &str) -> Principal {
    Principal(Name(who.to_owned()))
}

/// The seat of the role `agent` at `point`.
fn seat(point: &str) -> Seat {
    Seat {
        space: space(),
        role: Name("agent".to_owned()),
        point: Name(point.to_owned()),
    }
}

/// The owner's declaration of the role `agent`: its seats are its keys, any principal eligible.
fn declare() -> Stated {
    Stated::Rule(Rule::Role {
        name: Name("agent".to_owned()),
        declaration: Declaration {
            keys: Some(true),
            eligible: Some(Eligible::Any),
            places: None,
            carries: Vec::new(),
            lease: None,
            term: None,
            delay: None,
            matching: None,
            keepalive: None,
        },
    })
}

/// The lines of §6.7 that a send meets, each at its default.
fn lines() -> Vec<Standing> {
    let per = |count, window| Bound::PerWindow {
        count,
        window: Time(window),
    };
    let half = Share::new(1, 2).map(Bound::Share);
    [
        ("hops", Some(Bound::Count(4))),
        ("repeats", Some(Bound::Length(Time(DAY)))),
        ("rate", Some(per(30, 3_600))),
        ("burst", Some(per(10, 60))),
        ("limit for a pair", Some(per(20, DAY))),
        ("unattended", Some(Bound::Count(20))),
        ("gated", Some(Bound::Count(100))),
        ("share", half),
    ]
    .into_iter()
    .filter_map(|(guard, bound)| {
        bound.map(|bound| Standing {
            guard: Name(guard.to_owned()),
            line: Line { bound },
        })
    })
    .collect()
}

/// The kit's word for how a task ended.
const fn ending(ending: task::Ending) -> Ending {
    match ending {
        task::Ending::Completed(_) => Ending::Completed,
        task::Ending::Refused(_) => Ending::Refused,
        task::Ending::Canceled(_) => Ending::Canceled,
        task::Ending::Expired => Ending::Expired,
    }
}

/// What the driver answers for an act that landed, where it gives nothing back.
fn unit(admitted: Result<Admission, Answer<Sent>>) -> Answer<()> {
    match admitted {
        Ok(Admission::Landed { .. } | Admission::Retried { .. }) => Answer::Done(()),
        Ok(Admission::Refused { verdict, .. }) => refused(&verdict.act),
        Err(answer) => match answer {
            Answer::Done(_) => Answer::Failed("an act answered twice".to_owned()),
            Answer::Refused(refusal) => Answer::Refused(refusal),
            Answer::Unsure => Answer::Unsure,
            Answer::Failed(what) => Answer::Failed(what),
            Answer::NotBuilt(what) => Answer::NotBuilt(what),
        },
    }
}

/// What the driver answers for a refused act: its code and its rule.
fn refused<T, E: std::fmt::Debug>(act: &Result<E, kernel::shape::machine::Refusal>) -> Answer<T> {
    match act {
        Err(refusal) => Answer::Refused(Refusal {
            code: refusal.code.0.clone(),
            rule: refusal.rule.as_ref().map(|rule| rule.0.clone()),
        }),
        Ok(entry) => Answer::Failed(format!("a refusal that carries the entry {entry:?}")),
    }
}

/// What the driver answers where the machine took a call to no answer.
fn failed<T>(failed: Failed) -> Answer<T> {
    match failed {
        Failed::NotBuilt(what) => Answer::NotBuilt(what),
        Failed::Unsure(_) => Answer::Unsure,
        Failed::Fault(what) => Answer::Failed(what),
        Failed::Store(error) => Answer::Failed(format!("the store: {error:?}")),
    }
}

/// The value of a future of the store in memory, which answers each call at its first poll.
fn answered<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("a store in memory answers at the first poll"),
    }
}
