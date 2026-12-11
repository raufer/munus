// SPDX-License-Identifier: Apache-2.0
//! The kit's driver through a running munus: each run starts the built program, `munus serve` on
//! `127.0.0.1` at a port the system chooses, on the held clock with its store in memory, and makes
//! every call through the client, over HTTP, as a runtime of the fleet would. It keeps the
//! server's process, its token, the time the held clock last answered, the literal retry of each
//! act left unsure and what each session's runtime owes before it attends: every answer is the
//! server's, so that a journey judges the program and not the driver. The server is killed when
//! the driver is dropped.
//!
//! Its space is `kit`, owned by `owner`, who declares the role `agent`, as the in-process driver
//! makes it; an agent named `ana` is the principal `ana` at the seat `agent/ana`. Each act, signal
//! and read is written as the wire's JSON, so that the wire's spelling is what the server reads,
//! and every answer is read from the JSON the server wrote. Time moves through the clock's route
//! alone, whose move answers once the courier's loop has passed at the time moved to; the courier
//! is the server's own loop, so a pass of it is a move to the time the clock holds, answered once
//! the loop has passed there. The driver makes no wait: the server times a wait in the held
//! clock's seconds, which only the driver's own move passes, while the client times its call in
//! real seconds, so a wait would hold the run to the client's limit; every read it makes is
//! answered at once. An act whose call was left unsure is sent again through the client's retry
//! of it, byte for byte, never as a new act.
//!
//! The client makes one attempt of each call, and is called on the run's own thread, never inside
//! an asynchronous runtime. A fault is armed in the relay between the client and the server
//! (`http/relay.rs`), for the next act or signal, which are the calls that write: a connection
//! dropped after the server's whole answer loses it, and one dropped before the server has read
//! the call whole fails it. A fault in the courier's own pass, and a start again over the same
//! store, are not built through this driver, and say so.

mod calls;
mod reads;
mod relay;
mod runtime;

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::num::NonZeroU32;
use std::thread;
use std::time::Duration;

use client::{Client, Retry};
use kit::journey::JOURNEYS;
use kit::scoreboard::{Run, Tier};
use kit::{Agent, Answer, Driver, Ending, Fault, Said, Sent, Shown, Task};
use serde_json::json;
use wire::{AgentSeat, Signalled, Text};

use self::calls::{then, unanswered, unopened};
use self::relay::Relay;
use self::runtime::Runtime;
use crate::serve::running::Running;

/// The space the driver's server serves.
const SPACE: &str = "kit";

/// The principal that owns the space.
const OWNER: &str = "owner";

/// The line the driver starts `munus serve` with: a port the system chooses, the held clock, the
/// store in memory, the space and its owner.
const START: [&str; 8] = [
    "--port", "0", "--clock", "held", "--space", "kit", "--owner", "owner",
];

/// How long the client waits for an answer: the held clock answers a move within the server's
/// 10 s for the courier's pass, and every other call at once.
const ANSWER: Duration = Duration::from_secs(20);

/// The status of a plane's refusal.
const REFUSED: u16 = 409;

/// The status of a stop as not built.
const NOT_BUILT: u16 = 501;

/// The most pulls in a row a runtime makes unanswered, to meet its duty before an attend.
const DUTY: usize = 8;

/// What the driver answers for a fault armed for the courier's pass.
const COURIER: &str = "the courier's pass is the server's own loop, which no call starts, so no fault can be armed in it through the server's interface";

/// What the driver answers for a start again over the same store.
const RESTART: &str = "the driver starts the server with its store in memory, which keeps nothing across a start again; a start again over a kept directory is not built";

/// A server the driver started, and what it reaches it by.
struct Served {
    /// The program's process, killed when it is dropped.
    running: Running,
    /// The relay the client calls through.
    relay: Relay,
    /// The development token the server printed in its ready line.
    token: String,
    /// The time the held clock last answered, in the store's seconds.
    now: u64,
}

impl Served {
    /// A client of the server by the principal `who`, seated at `agent/<who>`, making one attempt
    /// of each call.
    fn client(&self, who: &str) -> Client {
        Client::new(self.relay.address(), &self.token, &text(who))
            .unwrap()
            .seated(AgentSeat::new(text(&at(who))))
            .attempts(NonZeroU32::MIN)
            .answer_within(ANSWER)
    }
}

/// The kit's driver through a running munus.
#[derive(Default)]
pub struct Http {
    /// The server, once opened.
    served: Option<Served>,
    /// The fault armed for the next call that writes.
    armed: Option<Fault>,
    /// The acts the driver made, which name the ids of those its journey gives none.
    acts: u64,
    /// The literal retry of each act left unsure, with what it says, by its principal and id.
    unsure: BTreeMap<(String, String), (String, Retry)>,
    /// What each agent's session's runtime keeps, by the agent's name.
    runtimes: BTreeMap<String, Runtime>,
}

impl Http {
    /// The next id of the driver's own acts.
    fn next(&mut self) -> String {
        self.acts += 1;
        format!("kit-{}", self.acts)
    }

    /// The runtime of `agent`'s session.
    fn runtime(&mut self, agent: &Agent) -> &mut Runtime {
        self.runtimes.entry(agent.0.clone()).or_default()
    }

    /// The address of the server the driver started, where it started one.
    pub fn address(&self) -> Option<SocketAddr> {
        self.served.as_ref().map(|served| served.running.address())
    }
}

impl Driver for Http {
    fn open(&mut self) -> Answer<()> {
        let running = Running::start(&START);
        let Some(ready) = running.ready() else {
            return Answer::Failed(format!(
                "the server printed no ready line: {}",
                running.err()
            ));
        };
        let token = ready["token"].as_str().map(str::to_owned);
        let api = ready["api"]
            .as_str()
            .and_then(|api| api.strip_prefix("http://"));
        let (Some(token), Some(Ok(server))) = (token, api.map(str::parse::<SocketAddr>)) else {
            return Answer::Failed(format!(
                "the server's ready line names no token or address: {ready}"
            ));
        };
        let relay = match Relay::start(server) {
            Ok(relay) => relay,
            Err(error) => return Answer::Failed(format!("the relay: {error}")),
        };
        self.served = Some(Served {
            running,
            relay,
            token,
            now: 0,
        });
        if let other @ (Answer::Refused(_)
        | Answer::Unsure
        | Answer::Failed(_)
        | Answer::NotBuilt(_)) = self.moved(0)
        {
            return unanswered(other);
        }
        let id = self.next();
        let rule = json!({"id": id, "act": "rule", "as": "owner",
            "declared": ["agent", ["eligible", "any"], ["scope", "key"]]});
        self.unit(OWNER, &rule)
    }

    fn register(&mut self, agent: &Agent) -> Answer<()> {
        let id = self.next();
        let take = json!({"id": id, "act": "take", "as": {"seat": at(&agent.0)},
            "declared": [at(&agent.0)]});
        let came = self.unit(&agent.0, &take);
        if matches!(came, Answer::Done(()) | Answer::Unsure) {
            self.runtimes.remove(&agent.0);
        }
        came
    }

    fn send(&mut self, from: &Agent, said: &Said) -> Answer<Sent> {
        let Some(served) = &self.served else {
            return unopened();
        };
        let deadline = served.now.saturating_add(said.within);
        let send = json!({"id": said.id, "act": "send", "as": {"seat": at(&from.0)},
            "declared": [at(&said.to.0), ["deadline", deadline.to_string()]],
            "content": said.text});
        let says = json!({"to": said.to.0, "text": said.text, "within": said.within});
        then(
            self.act(&from.0, &send, &says.to_string()),
            |receipt| match receipt.opened.as_slice() {
                [one] => Answer::Done(Sent {
                    task: Task(one.fact.as_str().to_owned()),
                }),
                other => {
                    Answer::Failed(format!("a send to one seat whose receipt names {other:?}"))
                }
            },
        )
    }

    fn take(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        let id = self.next();
        let take = json!({"id": id, "act": "take", "as": {"seat": at(&agent.0)},
            "declared": [["task", task.0]]});
        let came = self.unit(&agent.0, &take);
        if matches!(came, Answer::Done(()) | Answer::Unsure) {
            self.runtime(agent).took(task);
        }
        came
    }

    fn pull(&mut self, agent: &Agent, turn: &str, tasks: &[Task]) -> Answer<Vec<Shown>> {
        let ids: Vec<&str> = tasks.iter().map(|task| task.0.as_str()).collect();
        let pull = json!({"pull": {"as": {"seat": at(&agent.0)}, "turn": turn, "tasks": ids}});
        let came = then(self.signal(&agent.0, &pull), |signalled| {
            let Signalled::Pull(kept) = &signalled else {
                return Answer::Failed(format!("a pull answered {signalled:?}"));
            };
            Answer::Done(
                (kept.shown.iter())
                    .map(|shown| Shown {
                        task: Task(shown.task.as_str().to_owned()),
                        text: (shown.message.text.as_ref())
                            .and_then(|text| text.value().as_str().map(str::to_owned)),
                    })
                    .collect(),
            )
        });
        self.runtime(agent).pulled(turn, tasks, &came);
        came
    }

    fn cursor(&mut self, agent: &Agent, task: &Task) -> Answer<()> {
        let cursor = json!({"cursor": {"as": {"seat": at(&agent.0)}, "task": task.0}});
        then(self.signal(&agent.0, &cursor), |signalled| {
            if let Signalled::Cursor(_) = signalled {
                Answer::Done(())
            } else {
                Answer::Failed(format!("a cursor answered {signalled:?}"))
            }
        })
    }

    fn attend(&mut self, agent: &Agent, turn: &str) -> Answer<()> {
        if let Err(came) = self.duty(agent, turn) {
            return came;
        }
        let id = self.next();
        let attend = json!({"id": id, "act": "attend", "as": {"seat": at(&agent.0)},
            "declared": [turn]});
        self.unit(&agent.0, &attend)
    }

    fn answer(&mut self, agent: &Agent, task: &Task, id: &str, text: &str) -> Answer<()> {
        let answer = json!({"id": id, "act": "answer", "as": {"seat": at(&agent.0)},
            "declared": [["task", task.0]], "content": text});
        let came = self.unit(&agent.0, &answer);
        if came == Answer::Done(()) {
            self.runtime(agent).answered(task);
        }
        came
    }

    fn advance(&mut self, seconds: u64) -> Answer<()> {
        let Some(served) = &self.served else {
            return unopened();
        };
        let to = served.now.saturating_add(seconds);
        then(self.moved(to), |_| Answer::Done(()))
    }

    fn courier(&mut self) -> Answer<()> {
        if self.armed.take().is_some() {
            return Answer::NotBuilt(COURIER.to_owned());
        }
        let Some(served) = &self.served else {
            return unopened();
        };
        then(self.moved(served.now), |_| Answer::Done(()))
    }

    fn endings(&mut self, agent: &Agent, task: &Task) -> Answer<Vec<Ending>> {
        self.endings_read(agent, task)
    }

    fn asides(&mut self, at: &kit::Address, task: &Task) -> Answer<usize> {
        self.asides_read(at, task)
    }

    fn waiting(&mut self, agent: &Agent) -> Answer<usize> {
        self.waiting_read(agent)
    }

    fn waits(&mut self, sender: &Agent, task: &Task) -> Answer<bool> {
        self.waits_read(sender, task)
    }

    fn arm(&mut self, fault: Fault) -> Answer<()> {
        self.armed = Some(fault);
        Answer::Done(())
    }

    fn restart(&mut self) -> Answer<()> {
        Answer::NotBuilt(RESTART.to_owned())
    }
}

/// Every journey's runs through a running munus, each through a fresh driver on a thread of its
/// own, so that their servers serve at once; in the kit's order.
pub fn runs() -> Vec<Run> {
    let started: Vec<_> = JOURNEYS
        .iter()
        .flat_map(|journey| journey.under.iter().map(move |under| (journey, *under)))
        .map(|(journey, under)| {
            thread::spawn(move || Run {
                journey,
                tier: Tier::ThroughARunningMunus,
                under,
                came: (journey.run)(&mut Http::default(), under),
            })
        })
        .collect();
    started.into_iter().map(|run| run.join().unwrap()).collect()
}

/// The wire's seat of the agent named `agent`.
fn at(agent: &str) -> String {
    format!("agent/{agent}")
}

/// `value` as the wire's text.
fn text(value: &str) -> Text {
    Text::new(value).unwrap()
}

/// A server the driver started is killed when the driver is dropped, so that no run leaves one
/// listening.
///
/// Scenario: a driver through a running munus opens its space, which starts the built program on
/// a port the system chooses; the test reads the address the server listens on, connects to it,
/// then drops the driver and connects again.
///
/// Expected behavior:
/// - the open is done;
/// - a connection to the server's address is made while the driver stands;
/// - none is made once the driver is dropped.
#[test]
fn a_server_the_driver_started_is_killed_when_the_driver_is_dropped() {
    let mut driver = Http::default();
    let opened = driver.open();
    let address = driver.address().unwrap();

    let standing = std::net::TcpStream::connect(address).is_ok();
    drop(driver);
    let dropped = std::net::TcpStream::connect(address).is_ok();

    assert_eq!(opened, Answer::Done(()));
    assert!(standing);
    assert!(!dropped);
}
