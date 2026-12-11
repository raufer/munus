// SPDX-License-Identifier: Apache-2.0
//! What serves a start of `serve`, composed: the embedded store and its anchor, in memory or in
//! the data directory ([`kept`]); the store's clock, the system's or the held one ([`clock`]);
//! one machine for the one space, made where it is new; the seam that nudges the space's follower
//! and the courier's loop, each by its own listener ([`seam`]); the follower and the loop, each
//! started again after a pause when it fails, the failure told to the log ([`loops`]), as is a
//! call's, said once and then counted while it repeats ([`repeats`]); and `api-http` on
//! `127.0.0.1` at the start's port, on a runtime of tokio's on several threads, until `SIGINT` or
//! `SIGTERM`. On the system's clock, a data directory that keeps a time ahead of it is refused
//! ([`clock::ahead`]).
//!
//! [`Composed`]'s start makes all of it and listens before it returns, so `server.ready`, which
//! the command tree writes once it returns, says a port that is listened on. Every rule it meets
//! is the crate's that owns it; this module only joins them.

mod clock;
mod kept;
mod loops;
mod repeats;
mod seam;

use std::future::poll_fn;
use std::io::ErrorKind;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use api_http::{Clock, HeldClock, Mode, Server, Token};
use cli::serve::{Event, Logs, Serve, Serving, Storage, Why};
use cli::{Error, Unstarted};
use kernel::shape::ledger::{Name, Space};
use kernel::shape::parties::Principal;
use machine::{Machine, Setting};
use store::{Anchor, Ledger};
use store_embedded::Embedded;
use tokio::net::TcpListener;
use tokio::runtime::Runtime;
use tokio::signal::unix::{Signal, SignalKind, signal};

use self::clock::Hands;
use self::kept::{Locked, Place};
use self::repeats::Repeats;
use self::seam::Seam;

/// How long a stopped server's runtime waits for its tasks to end before it leaves them.
const ENDING: Duration = Duration::from_secs(1);

/// The program's composition: what serves each start that the line asks for.
pub struct Composed;

impl cli::serve::Server for Composed {
    fn start(&self, start: &Serve, log: Arc<dyn Logs>) -> Result<Box<dyn Serving>, Error> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|_| Error::Unstarted(Unstarted::Unrun))?;
        let space = Space(Name(start.space().to_owned()));
        let seam = Seam::new(std::slice::from_ref(&space), start.clock());
        let held = match start.clock() {
            cli::serve::Clock::System => None,
            cli::serve::Clock::Held => Some(Arc::new(HeldClock::new(clock::seconds(), {
                let seam = seam.clone();
                move || seam.nudge_every()
            }))),
        };
        let hands = held.clone().map_or(Hands::System, Hands::Held);
        match start.storage() {
            Storage::Memory => {
                let (place, anchor) = kept::memory(hands)?;
                listening(runtime, start, (place, anchor, None, held, seam), log)
            }
            Storage::Directory(directory) => {
                let (place, anchor, lock) = runtime.block_on(kept::directory(directory, hands))?;
                listening(runtime, start, (place, anchor, Some(lock), held, seam), log)
            }
        }
    }
}

/// What a start is served on: where the store is kept, the anchor, the data directory's lock where
/// it holds one, the held clock where there is one, and the seam.
type Composing<A> = (Place, A, Option<Locked>, Option<Arc<HeldClock>>, Seam);

/// What serves a start once it listens: the runtime, the server and the place it keeps the
/// store at, which the store's handles need while they stand.
struct Listening<A: Anchor + Send + Sync + 'static> {
    /// The runtime every task runs on.
    runtime: Runtime,
    /// The server, listening.
    server: Server<Machine<Embedded<Hands>, A>>,
    /// The port its listener holds.
    port: u16,
    /// The signals that stop it, `SIGINT` and `SIGTERM`.
    signals: (Signal, Signal),
    /// The failures told to the log, whose counts are written at the stop.
    repeats: Arc<Repeats>,
    /// Where the store is kept, held while the server stands.
    _place: Place,
}

/// Makes the space of `start` where it is new, on the store at `place` and the anchor `anchor`,
/// then gives back the data directory's lock where it holds one; starts the follower and the
/// courier's loop; and listens on the start's address, all on `runtime`; the clock held where
/// `held` is one, which starts at the store's own time, and refused on the system's clock where
/// the store keeps a time ahead of it.
fn listening<A: Anchor + Send + Sync + 'static>(
    runtime: Runtime,
    start: &Serve,
    (place, anchor, lock, held, seam): Composing<A>,
    log: Arc<dyn Logs>,
) -> Result<Box<dyn Serving>, Error> {
    let (unopened, unmade) = kept::unserved(start.storage());
    let unopened = |_| Error::Unstarted(unopened);
    let (store, courier) = (
        place.open().map_err(unopened)?,
        place.open().map_err(unopened)?,
    );
    let setting = Setting::new(
        Space(Name(start.space().to_owned())),
        Principal(Name(start.owner().to_owned())),
    );
    let machine = Machine::new(store, anchor, setting).nudging(seam.clone());
    let unmade = Error::Unstarted(unmade);
    let kept = runtime
        .block_on(machine.store().time())
        .map_err(|_| unmade)?;
    match &held {
        Some(held) => {
            held.moved(kept.0);
        }
        None if clock::ahead(kept, clock::seconds()) => {
            return Err(Error::Unstarted(Unstarted::Ahead));
        }
        None => {}
    }
    runtime.block_on(machine.make()).map_err(|_| unmade)?;
    drop(lock);
    let listener = runtime
        .block_on(TcpListener::bind(start.address()))
        .map_err(|error| Error::Unstarted(unlistened(error.kind())))?;
    let port = listener
        .local_addr()
        .map_err(|_| Error::Unstarted(Unstarted::Unbound))?
        .port();
    let signals = {
        let _entered = runtime.enter();
        let unrun = |_| Error::Unstarted(Unstarted::Unrun);
        (
            signal(SignalKind::interrupt()).map_err(unrun)?,
            signal(SignalKind::terminate()).map_err(unrun)?,
        )
    };
    let machine = Arc::new(machine);
    let space = start.space().to_owned();
    let repeats = Arc::new(Repeats::new(log));
    loops::spawn(
        &runtime,
        (&machine, courier, &seam, held.as_ref()),
        (&space, &repeats),
    );
    let clock = held.map_or(Clock::System, Clock::Held);
    let token = Token::new(start.token().as_str());
    let telling = Arc::clone(&repeats);
    let server = Server::new(listener, machine, token, Mode::Development, clock)
        .telling(move |failed| loops::told(&telling, &space, Event::CallFailed, failed));
    Ok(Box::new(Listening {
        runtime,
        server,
        port,
        signals,
        repeats,
        _place: place,
    }))
}

impl<A: Anchor + Send + Sync + 'static> Serving for Listening<A> {
    fn port(&self) -> u16 {
        self.port
    }

    fn serve(self: Box<Self>) -> Result<Why, Error> {
        let Self {
            runtime,
            server,
            signals: (mut interrupt, mut terminate),
            repeats,
            ..
        } = *self;
        let mut why = None;
        let ran = runtime.block_on(server.run(async {
            why = Some(stopped(&mut interrupt, &mut terminate).await);
        }));
        runtime.shutdown_timeout(ENDING);
        repeats.ended();
        ran.map_err(|_| Error::Unstarted(Unstarted::Unbound))?;
        why.ok_or(Error::Ended)
    }
}

/// Returns why a start did not come to listen where its bind failed as `kind` says: another
/// program at the port, which another port clears; or a refusal of the system's own, which no port
/// named is sure to clear.
fn unlistened(kind: ErrorKind) -> Unstarted {
    if kind == ErrorKind::AddrInUse {
        Unstarted::Taken
    } else {
        Unstarted::Unbound
    }
}

/// Returns once `interrupt` or `terminate` is received, saying which.
async fn stopped(interrupt: &mut Signal, terminate: &mut Signal) -> Why {
    poll_fn(|context| {
        if interrupt.poll_recv(context).is_ready() {
            Poll::Ready(Why::Interrupted)
        } else if terminate.poll_recv(context).is_ready() {
            Poll::Ready(Why::Terminated)
        } else {
            Poll::Pending
        }
    })
    .await
}

#[cfg(test)]
mod tests;
