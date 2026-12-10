// SPDX-License-Identifier: Apache-2.0
//! A space's one follower in this process: the waits it holds, each on the facts whose entries
//! wake it and until its deadline, and the last entry it read through, in memory alone. A wait is
//! held while its [`Listening`] stands, and let go when it is dropped, so that a call its caller
//! gave up leaves nothing behind.

use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use kernel::shape::ledger::{Bookmark, Id, Time};

/// The waits a space's follower holds, and where it has read through.
#[derive(Debug, Default)]
pub(crate) struct Follower {
    /// What it holds, behind one lock.
    state: Mutex<Following>,
}

/// What a follower holds.
#[derive(Debug, Default)]
struct Following {
    /// The last entry read through; none before its first read, and after a failure.
    through: Option<Bookmark>,
    /// Each wait held, by its number.
    listeners: BTreeMap<u64, Listener>,
    /// The number the next wait is held under.
    next: u64,
}

/// One wait held.
#[derive(Debug)]
struct Listener {
    /// The facts an entry wakes it by naming.
    on: Vec<Id>,
    /// Its deadline, by the store's time.
    deadline: Time,
    /// Whether it was woken since it last looked.
    woken: bool,
    /// What wakes the call that holds it.
    waker: Option<Waker>,
}

impl Follower {
    /// Returns a follower that holds no wait and has read nothing.
    pub(crate) const fn new() -> Self {
        Self {
            state: Mutex::new(Following {
                through: None,
                listeners: BTreeMap::new(),
                next: 0,
            }),
        }
    }

    /// Holds a wait on the facts `on` until `deadline`, until what it returns is dropped.
    pub(crate) fn listen(&self, on: Vec<Id>, deadline: Time) -> Listening<'_> {
        let mut state = self.state();
        let number = state.next;
        state.next = number.saturating_add(1);
        state.listeners.insert(
            number,
            Listener {
                on,
                deadline,
                woken: false,
                waker: None,
            },
        );
        Listening {
            follower: self,
            number,
        }
    }

    /// Returns the earlier of `at` and the earliest deadline of a wait held that is still to come
    /// after `now`. Its caller has woken the waits whose deadline came by `now` ([`Self::reached`]),
    /// so no deadline is left out, and the time returned is never one that has passed.
    pub(crate) fn by(&self, now: Time, at: Time) -> Time {
        let state = self.state();
        (state.listeners.values())
            .map(|listener| listener.deadline)
            .filter(|deadline| *deadline > now)
            .fold(at, Time::min)
    }

    /// Returns the last entry read through, where it has read one.
    pub(crate) fn through(&self) -> Option<Bookmark> {
        self.state().through
    }

    /// Notes that it has read through `at`.
    pub(crate) fn read_through(&self, at: Bookmark) {
        self.state().through = Some(at);
    }

    /// Forgets where it has read through, so that its next read starts at the head, and wakes
    /// every wait held, each to read again.
    pub(crate) fn forget(&self) {
        self.state().through = None;
        self.wake_all();
    }

    /// Starts at `head`, and wakes every wait held, each to read once again.
    pub(crate) fn started(&self, head: Bookmark) {
        self.state().through = Some(head);
        self.wake_all();
    }

    /// Wakes every wait held.
    fn wake_all(&self) {
        let woken = wake(self.state().listeners.values_mut());
        woken.into_iter().for_each(Waker::wake);
    }

    /// Wakes the waits on any of the facts `named`, which one entry names.
    pub(crate) fn named(&self, named: &[&Id]) {
        let mut state = self.state();
        let woken = wake(
            (state.listeners.values_mut())
                .filter(|listener| listener.on.iter().any(|id| named.contains(&id))),
        );
        drop(state);
        woken.into_iter().for_each(Waker::wake);
    }

    /// Wakes the waits whose deadline has come by `now`.
    pub(crate) fn reached(&self, now: Time) {
        let mut state = self.state();
        let woken =
            wake((state.listeners.values_mut()).filter(|listener| listener.deadline <= now));
        drop(state);
        woken.into_iter().for_each(Waker::wake);
    }

    /// What it holds, locked; a lock a panic left is taken as it stands, since every change
    /// under it is whole.
    fn state(&self) -> MutexGuard<'_, Following> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Marks each of `listeners` woken, and returns what wakes the calls among them that wait.
fn wake<'a>(listeners: impl Iterator<Item = &'a mut Listener>) -> Vec<Waker> {
    listeners
        .filter_map(|listener| {
            listener.woken = true;
            listener.waker.take()
        })
        .collect()
}

/// A wait held by its follower: it is ready each time the follower wakes it, and lets the wait go
/// when dropped.
#[derive(Debug)]
pub(crate) struct Listening<'a> {
    /// The follower that holds it.
    follower: &'a Follower,
    /// Its number there.
    number: u64,
}

impl Future for Listening<'_> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let mut state = self.follower.state();
        match state.listeners.get_mut(&self.number) {
            Some(listener) if listener.woken => {
                listener.woken = false;
                Poll::Ready(())
            }
            Some(listener) => {
                listener.waker = Some(context.waker().clone());
                Poll::Pending
            }
            None => Poll::Ready(()),
        }
    }
}

impl Drop for Listening<'_> {
    fn drop(&mut self) {
        self.follower.state().listeners.remove(&self.number);
    }
}
