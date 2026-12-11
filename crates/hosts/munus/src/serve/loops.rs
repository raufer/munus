// SPDX-License-Identifier: Apache-2.0
//! The server's two loops, the space's follower and the courier's loop, each kept running: a loop
//! that fails is told to the log, `follower.failed` or `courier.failed`, and started again
//! after a pause that doubles at each failure, to at most [`LONGEST`]; a space's pass that fails
//! within the courier's loop is told too, and the loop goes on. Each failure is told through
//! [`Repeats`], which says it once and then counts it while it repeats, and whose ticks run
//! beside the loops. The courier's reports tell the held clock each pass's time.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use api_http::HeldClock;
use cli::serve::{Event, Failed as Said, Failure};
use machine::{Failed, Machine, courier, follow};
use store::Anchor;
use store_embedded::Embedded;
use tokio::runtime::Runtime;

use super::clock::Hands;
use super::repeats::{Repeats, ticking};
use super::seam::Seam;

/// The first pause before a loop that failed starts again.
const FIRST: Duration = Duration::from_millis(100);

/// The longest pause before a loop that failed starts again.
const LONGEST: Duration = Duration::from_secs(5);

/// The machine served, as the loops share it.
type Served<A> = Arc<Machine<Embedded<Hands>, A>>;

/// Spawns on `runtime` the follower of the space `machine` serves and the courier's loop over
/// `courier`, a handle of the same store, both on `seam`, telling `held` each pass's time where
/// the clock is held; each failure told to `repeats` for `space`, whose ticks are spawned too.
pub fn spawn<A: Anchor + Send + Sync + 'static>(
    runtime: &Runtime,
    (machine, courier, seam, held): (&Served<A>, Embedded<Hands>, &Seam, Option<&Arc<HeldClock>>),
    (space, repeats): (&str, &Arc<Repeats>),
) {
    drop(runtime.spawn(ticking(Arc::clone(repeats), tokio::time::sleep)));
    let following = (Arc::clone(machine), seam.clone());
    let logged = (Arc::clone(repeats), space.to_owned());
    drop(runtime.spawn(kept(
        move || {
            let (machine, seam) = following.clone();
            async move { follow::follow(&*machine, &seam).await }
        },
        move |failed| told(&logged.0, &logged.1, Event::FollowerFailed, &failed),
        tokio::time::sleep,
    )));
    let passing = (Arc::new(courier), Arc::clone(machine), seam.clone());
    let reporting = (held.cloned(), Arc::clone(repeats), space.to_owned());
    let logged = (Arc::clone(repeats), space.to_owned());
    drop(runtime.spawn(kept(
        move || {
            let (store, machine, seam) = passing.clone();
            let (held, repeats, space) = reporting.clone();
            async move {
                let machines = [&*machine];
                courier::run(&*store, &machines, &seam, |passes| {
                    if let Some(held) = &held {
                        held.reported(passes.at.0);
                    }
                    for passed in passes.spaces {
                        if let Err(failed) = passed.pass {
                            told(&repeats, &space, Event::CourierFailed, &failed);
                        }
                    }
                })
                .await
            }
        },
        move |failed| told(&logged.0, &logged.1, Event::CourierFailed, &failed),
        tokio::time::sleep,
    )));
}

/// Runs what `run` starts, again each time it ends, which it does only on a failure: tells
/// `failed` of it, then waits `pause` for [`FIRST`], doubled at each failure, to at most
/// [`LONGEST`].
pub async fn kept<R, P>(
    mut run: impl FnMut() -> R,
    mut failed: impl FnMut(Failed),
    pause: impl Fn(Duration) -> P,
) where
    R: Future<Output = Failed>,
    P: Future<Output = ()>,
{
    let mut after = FIRST;
    loop {
        failed(run().await);
        pause(after).await;
        after = after.saturating_mul(2).min(LONGEST);
    }
}

/// Tells `repeats` the event `event` makes of `failed` in `space`.
pub fn told(repeats: &Repeats, space: &str, event: fn(Said) -> Event, failed: &Failed) {
    repeats.told(event, said(space, failed));
}

/// Returns `failed`, in `space`, as an event of the log says it: its kind and its own words.
fn said(space: &str, failed: &Failed) -> Said {
    let (kind, note) = match failed {
        Failed::NotBuilt(words) => (Failure::NotBuilt, words.clone()),
        Failed::Fault(words) => (Failure::Fault, words.clone()),
        Failed::Store(error) => (Failure::Store, error.to_string()),
        Failed::Unsure(error) => (Failure::Unsure, error.to_string()),
    };
    Said {
        space: space.to_owned(),
        kind,
        note,
        repeated: 0,
    }
}

#[cfg(test)]
mod tests;
