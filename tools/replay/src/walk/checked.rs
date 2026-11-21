// SPDX-License-Identifier: Apache-2.0
//! The kernel's own state, read after each step: a driver over the kernel's that holds, after
//! every step it takes, that the state it leaves is the fold of the verdicts, and that each law
//! its caller gives holds of it.
//!
//! The verdict of each step is the kernel's decider's, asked again over the state the step was
//! given, apart from the driver that took the step: so a state that a driver, or a store, moved
//! otherwise than by the verdict differs from the fold. The fold is held from the start at every
//! step, and so from every point a backup could be taken: each state before a step is itself the
//! fold of the verdicts up to it, and folding the rest onto it gives the fold of them all.
//! A step that is no act (a signal, the clock, the courier) has no verdict of admission: the
//! laws alone read it, a signal's two states by the laws of a signal too, and the fold starts
//! again from the state it leaves. The state is read from a stated step on, so that a walk that
//! replays its vector again for each new step reads only that step; the fold from the start then
//! finds a fault planted at any step before it.
//!
//! What breaks is kept with its step, and [`judged`] gives a replay's result with it: a break
//! at a step before the replay's first difference, or at the same step where no observation
//! differs, is the walk's difference there.

use std::marker::PhantomData;

use kernel::acts::Made;
use kernel::admit::Admit;
use kernel::ledger::{State, apply};
use kernel::shape::ask::{Decider, Verdict};
use serde_json::{Map, Value};

use crate::driver::{Built, Driver, Fault, Observation};
use crate::form::{Query, Vector};
use crate::kernel::{self as kernel_driver, Kernel};
use crate::names::Mismatch;
use crate::replay::{self, Replayed};

/// A law over the state a step leaves: what broke, or nothing.
pub type Law = fn(&State) -> Result<(), String>;

/// A law over the state before a signal and the state it leaves.
pub type Moved = fn(&State, &State) -> Result<(), String>;

/// What broke after a step: the step, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    /// The step, from 1.
    pub step: u64,
    /// Why, as a sentence.
    pub why: String,
}

/// The laws a walk holds of the kernel's state after each step, beside the fold. What a law says
/// when it breaks names the law.
#[derive(Clone, Debug, Default)]
pub struct Laws {
    /// Each law over the state a step leaves.
    pub after: Vec<Law>,
    /// Each law over a signal's two states.
    pub signal: Vec<Moved>,
}

/// A driver over the kernel's, `D`, whose every step is read against the fold of the verdicts
/// that the kernel's decider of an act, `A`, gives, and against `laws`, from the step `from` on.
#[derive(Debug)]
pub struct Checked<D, A = Admit> {
    inner: D,
    laws: Laws,
    from: u64,
    taken: u64,
    folded: State,
    broken: Option<Broken>,
    decider: PhantomData<A>,
}

impl<D, A> Checked<D, A> {
    /// Returns `inner`, read against the fold and `laws` at every step from `from` on, from 1.
    #[must_use]
    pub fn new(inner: D, laws: Laws, from: u64) -> Self {
        Self {
            inner,
            laws,
            from,
            taken: 0,
            folded: State::default(),
            broken: None,
            decider: PhantomData,
        }
    }

    /// What broke first, if anything did.
    #[must_use]
    pub const fn broken(&self) -> Option<&Broken> {
        self.broken.as_ref()
    }

    /// Reads the state a step left, `after`, against the fold with the step's verdict, and keeps
    /// the first thing that breaks.
    fn read(&mut self, after: &State, verdict: &Verdict) {
        self.folded = apply(std::mem::take(&mut self.folded), verdict);
        if self.taken < self.from || self.broken.is_some() {
            return;
        }
        let why = differs(&self.folded, after)
            .map(|part| format!("the kernel's state is not the fold of its verdicts from the start: its {part} differ"))
            .or_else(|| self.after(after));
        self.keep(why);
    }

    /// Reads the state a step that is no act left: a signal, the clock or the courier. The fold
    /// takes no verdict of it, so it starts again from the state the step leaves, and only the
    /// laws read it, a signal's two states, `before` and `after`, by the laws of a signal too.
    fn moved(&mut self, signalled: Option<&State>, after: &State) {
        self.folded = after.clone();
        if self.taken < self.from || self.broken.is_some() {
            return;
        }
        let why = self.after(after).or_else(|| {
            signalled.and_then(|before| {
                self.laws
                    .signal
                    .iter()
                    .find_map(|law| law(before, after).err())
            })
        });
        self.keep(why);
    }

    /// What the first law over a step's state that breaks says.
    fn after(&self, after: &State) -> Option<String> {
        self.laws.after.iter().find_map(|law| law(after).err())
    }

    /// Keeps what broke at the step taken last.
    fn keep(&mut self, why: Option<String>) {
        if let Some(why) = why {
            self.broken = Some(Broken {
                step: self.taken,
                why,
            });
        }
    }
}

/// The first part of a state in which `one` and `other` differ, by its name.
fn differs(one: &State, other: &State) -> Option<&'static str> {
    [
        ("entries", one.entries == other.entries),
        ("facts", one.facts == other.facts),
        ("roles", one.roles == other.roles),
        ("heads", one.heads == other.heads),
        ("budgets", one.budgets == other.budgets),
        ("measures", one.measures == other.measures),
        ("signals", one.signals == other.signals),
        ("turns", one.turns == other.turns),
    ]
    .into_iter()
    .find_map(|(part, same)| (!same).then_some(part))
}

impl<D, A> Driver for Checked<D, A>
where
    D: Driver<State = Kernel>,
    A: Decider<Happened = Made, Output = Verdict>,
{
    type State = Kernel;

    fn new(&mut self, settings: &Map<String, Value>) -> Result<Built<Kernel>, Fault> {
        self.taken = 0;
        self.folded = State::default();
        self.broken = None;
        self.inner.new(settings)
    }

    fn step(
        &mut self,
        space: Kernel,
        input: &Map<String, Value>,
    ) -> Result<Built<(Kernel, Observation)>, Fault> {
        let before = space.clone();
        let taken = self.inner.step(space, input)?;
        if let Built::Answered((after, _)) = &taken {
            self.taken = self.taken.saturating_add(1);
            let what = input.get("do").and_then(Value::as_str);
            if what != Some("act") {
                let signalled = (what == Some("signal")).then_some(&before.state);
                self.moved(signalled, &after.state);
                return Ok(taken);
            }
            match kernel_driver::verdict::<A>(&before, input)? {
                Built::Answered((verdict, _)) => {
                    self.read(&after.state, &verdict);
                }
                Built::NotBuilt(what) => {
                    self.broken.get_or_insert(Broken {
                        step: self.taken,
                        why: format!(
                            "the driver took a step that the kernel's decider answers as not built: {what}"
                        ),
                    });
                }
            }
        }
        Ok(taken)
    }

    fn read(&mut self, space: &Kernel, query: &Query) -> Result<Built<Value>, Fault> {
        self.inner.read(space, query)
    }
}

/// Replays `vector` through `driver`, and returns its result with what broke in the kernel's
/// state: the difference of the two that comes first.
pub fn judged<D, A>(driver: &mut Checked<D, A>, vector: &Vector) -> Replayed
where
    D: Driver<State = Kernel>,
    A: Decider<Happened = Made, Output = Verdict>,
{
    let replayed = replay::vector(driver, vector);
    let Some(broken) = driver.broken().cloned() else {
        return replayed;
    };
    let stopped = |line: usize| {
        vector
            .steps
            .iter()
            .find(|step| step.line == line)
            .map_or(u64::MAX, |step| step.number)
    };
    let first = match &replayed {
        Replayed::Passed { .. } => u64::MAX,
        Replayed::Failed { line, .. } => stopped(*line).saturating_sub(1),
        Replayed::OutOfScope { line, .. } => stopped(*line),
    };
    if broken.step > first {
        return replayed;
    }
    let line = vector
        .steps
        .iter()
        .find(|step| step.number == broken.step)
        .map_or(1, |step| step.line);
    Replayed::Failed {
        line,
        mismatch: Mismatch {
            at: format!("step {} state", broken.step),
            why: broken.why,
        },
    }
}
