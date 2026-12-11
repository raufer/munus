// SPDX-License-Identifier: Apache-2.0
//! The kit's driver through a running munus: each run starts the built program, `munus serve` on
//! `127.0.0.1` at a port the system chooses, on the held clock, and makes every call through the
//! client, over HTTP, as a runtime of the fleet would. The server keeps its store in memory, or,
//! for a journey that starts it again ([`Http::kept`]), in a directory of the run's own: a start
//! again kills it and starts it over that directory, and the relay carries the client's calls to
//! it at its new port. The driver keeps the server's process, its token, the time the held clock
//! last answered, each act it sent and its literal retry where it was left unsure, and what each
//! session's runtime owes before it attends: every answer is the server's, so that a journey
//! judges the program and not the driver. The server is killed, and its directory removed, when
//! the driver is dropped.
//!
//! Its space is `kit`, owned by `owner`, who declares the role `agent`, as the in-process driver
//! makes it; an agent named `ana` is the principal `ana` at the seat `agent/ana`. Each act, signal
//! and read is written as the wire's JSON, so that the wire's spelling is what the server reads,
//! and every answer is read from the JSON the server wrote. Time moves through the clock's route
//! alone, whose move answers once the courier's loop has passed at the time moved to; the courier
//! is the server's own loop, so a pass of it is a move to the time the clock holds, answered once
//! the loop has passed there; such a move starts no pass of its own, as the clock's rule says, and
//! is answered on the loop's last pass at that time. The driver makes no wait: the server times a wait in the held
//! clock's seconds, which only the driver's own move passes, while the client times its call in
//! real seconds, so a wait would hold the run to the client's limit; every read it makes is
//! answered at once. An act sent again is the act first sent, byte for byte: through the client's
//! retry of it where its call was left unsure, never as a new act. What the server answers that
//! the kit does not read, each cursor's kept position and each act's outcome, is kept for the line
//! to compare with the in-process tier.
//!
//! The client makes one attempt of each call, and is called on the run's own thread, never inside
//! an asynchronous runtime. A fault is armed in the relay between the client and the server
//! (`http/relay.rs`), for the next act or signal, which are the calls that write: a connection
//! dropped after the server's whole answer loses it, and one dropped before the server has read
//! the call whole fails it. A fault in the courier's own pass is not built through this driver, at
//! the step the kit declares and in its words.

mod apart;
mod calls;
mod reads;
mod relay;
mod runtime;

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::time::Duration;

use client::{Client, Retry};
use kit::scoreboard::Declared;
use kit::{Agent, Answer, Driver, Ending, Fault, Said, Sent, Shown, Task};
use serde_json::json;
use wire::{AgentSeat, Natural, Signalled, Text};

pub use self::apart::beside;
use self::calls::{then, unanswered, unopened};
use self::relay::Relay;
use self::runtime::Runtime;
use super::unread::Unread;
use crate::serve::running::Running;

/// The space the driver's server serves.
const SPACE: &str = "kit";

/// The principal that owns the space.
const OWNER: &str = "owner";

/// The line the driver starts `munus serve` with: a port the system chooses, the held clock, the
/// space and its owner; then, where the store is kept on disk, `--data` and its directory.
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

/// A server the driver started, the directory it keeps its store in, and what it reaches it by.
struct Served {
    /// The program's process, killed when it is dropped.
    running: Running,
    /// The directory the server keeps its store, its anchor and its token in, removed when it is
    /// dropped; none where it keeps them in memory.
    data: Option<PathBuf>,
    /// The relay the client calls through.
    relay: Relay,
    /// The development token the server printed in its ready line.
    token: String,
    /// The time the held clock last answered, in the store's seconds.
    now: u64,
}

impl Drop for Served {
    fn drop(&mut self) {
        self.running.killed();
        if let Some(data) = &self.data {
            let _removed = std::fs::remove_dir_all(data);
        }
    }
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

/// An act the driver sent: what it says, in the kit's words, the act as it was first sent, and its
/// literal retry where a call of it was left unsure.
struct Made {
    /// What it says: to whom and what, for a send, else its line.
    says: String,
    /// The act, as it was first sent.
    act: wire::Act,
    /// Its literal retry, where a call of it was left unsure.
    retry: Option<Retry>,
}

/// The kit's driver through a running munus.
#[derive(Default)]
pub struct Http {
    /// Whether the server keeps its store in a directory, where a start again finds it, and not
    /// in memory.
    kept: bool,
    /// The server, once opened.
    served: Option<Served>,
    /// The fault armed for the next call that writes.
    armed: Option<Fault>,
    /// The acts the driver made, which name the ids of those its journey gives none.
    acts: u64,
    /// Each act sent, by its principal and id: what it says, its bytes, and its literal retry
    /// where its call was left unsure.
    sent: BTreeMap<(String, String), Made>,
    /// What each agent's session's runtime keeps, by the agent's name.
    runtimes: BTreeMap<String, Runtime>,
    /// What its calls answered that the kit does not read, in order.
    unread: Vec<Unread>,
}

impl Http {
    /// A driver whose server keeps its store in a directory of the run's own, removed when the
    /// driver is dropped, so that a start again finds it; [`Http::default`] keeps it in memory.
    pub fn kept() -> Self {
        Self {
            kept: true,
            ..Self::default()
        }
    }

    /// The next id of the driver's own acts.
    fn next(&mut self) -> String {
        self.acts += 1;
        format!("kit-{}", self.acts)
    }

    /// The runtime of `agent`'s session.
    fn runtime(&mut self, agent: &Agent) -> &mut Runtime {
        self.runtimes.entry(agent.0.clone()).or_default()
    }

    /// The id of the process of the server the driver started, where it started one.
    pub fn pid(&self) -> Option<u32> {
        self.served.as_ref().map(|served| served.running.pid())
    }

    /// What its calls answered that the kit does not read, in order: each cursor's kept position
    /// and each act's outcome.
    pub fn unread(&self) -> &[Unread] {
        &self.unread
    }

    /// The address of the server the driver started, where it started one.
    pub fn address(&self) -> Option<SocketAddr> {
        self.served.as_ref().map(|served| served.running.address())
    }
}

impl Driver for Http {
    fn open(&mut self) -> Answer<()> {
        let data = match self.kept.then(made).transpose() {
            Ok(data) => data,
            Err(error) => return Answer::Failed(format!("the run's directory: {error}")),
        };
        let (running, token, server) = match started(data.as_deref()) {
            Ok(started) => started,
            Err(what) => return Answer::Failed(what),
        };
        let relay = match Relay::start(server) {
            Ok(relay) => relay,
            Err(error) => return Answer::Failed(format!("the relay: {error}")),
        };
        self.served = Some(Served {
            running,
            data,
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
            if let Signalled::Cursor(kept) = &signalled {
                let position = kept.kept.as_ref().map(Natural::get);
                self.unread.push(Unread::Kept(position));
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
            return Answer::NotBuilt(Declared::CouriersPassUnderAFault.why().to_owned());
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
        let Some(served) = &mut self.served else {
            return unopened();
        };
        let Some(data) = served.data.clone() else {
            return Answer::Failed(
                "the server keeps its store in memory, as the journey says it starts nothing again"
                    .to_owned(),
            );
        };
        served.running.killed();
        let (running, token, address) = match started(Some(&data)) {
            Ok(started) => started,
            Err(what) => return Answer::Failed(what),
        };
        served.running = running;
        if token != served.token {
            return Answer::Failed("the server started again gave another token".to_owned());
        }
        served.relay.retarget(address);
        then(self.moved(0), |_| Answer::Done(()))
    }
}

/// Makes a directory of the run's own for the server to keep its store in, open to its user alone,
/// under the test's folder: the first of `kit-http-<process>-<n>` that is not there yet, made at
/// once so that no other run takes it.
fn made() -> std::io::Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt as _;

    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let mut builder = std::fs::DirBuilder::new();
    builder.mode(0o700);
    let mut number = 0_u32;
    loop {
        let data = folder.join(format!("kit-http-{}-{number}", std::process::id()));
        match builder.create(&data) {
            Ok(()) => return Ok(data),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    }
}

/// Starts `munus serve` keeping its store in `data`, or in memory where none is given, and returns
/// it, the token its ready line gives and the address it listens on.
fn started(data: Option<&Path>) -> Result<(Running, String, SocketAddr), String> {
    let data = match data {
        Some(data) => Some(data.to_str().ok_or("a directory whose path is not text")?),
        None => None,
    };
    let kept = data.map(|data| ["--data", data]);
    let words: Vec<&str> = START
        .iter()
        .copied()
        .chain(kept.into_iter().flatten())
        .collect();
    let running = Running::start(&words);
    let Some(ready) = running.ready() else {
        return Err(format!(
            "the server printed no ready line: {}",
            running.err()
        ));
    };
    let token = ready["token"].as_str().map(str::to_owned);
    let api = ready["api"]
        .as_str()
        .and_then(|api| api.strip_prefix("http://"));
    match (token, api.map(str::parse::<SocketAddr>)) {
        (Some(token), Some(Ok(server))) => Ok((running, token, server)),
        _ => Err(format!(
            "the server's ready line names no token or address: {ready}"
        )),
    }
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
