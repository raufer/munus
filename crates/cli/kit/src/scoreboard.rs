// SPDX-License-Identifier: Apache-2.0
//! The scoreboard: every run of every journey, by the tier of driver it went through, folded
//! with the floors into the line a person reads ([`Scoreboard::text`]) and the JSON an agent
//! reads ([`Scoreboard::json`]). A tier with no run, and an invariant of the first rung that no
//! run has shown or broken, is written `not yet counted`, never as a zero.

mod write;

use crate::driver::Driver;
use crate::floor::Floors;
use crate::invariant::{FIRST_RUNG, Invariant};
use crate::journey::{Came, JOURNEYS, Journey, Under};

/// What the scoreboard writes of what was not counted.
pub const NOT_YET_COUNTED: &str = "not yet counted";

/// The tier of driver a run went through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// The implementation, in the driver's own process.
    InProcess,
    /// A running program, through its interface: the headline.
    ThroughARunningMunus,
}

/// Every tier, in the scoreboard's order.
pub const TIERS: [Tier; 2] = [Tier::InProcess, Tier::ThroughARunningMunus];

impl Tier {
    /// Returns its name, as the line writes it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::InProcess => "in process",
            Self::ThroughARunningMunus => "through a running munus",
        }
    }

    /// Returns its key, as the JSON writes it.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::InProcess => "in_process",
            Self::ThroughARunningMunus => "through_a_running_munus",
        }
    }
}

/// A step at which a run through a running munus may come to not built, with its reason: the one
/// closed list. Each is a step the program does not serve, or a fault its interface cannot carry.
/// A run through a running munus that comes to not built at any other step is not a want of reach
/// but a fault of the program or its driver, a server that answers 501 where it should not among
/// them, and [`Scoreboard::undeclared`] lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Declared {
    /// The courier's pass under a fault, in `expiry-to-an-absent-sender`.
    CouriersPassUnderAFault,
    /// A restart, in `retry-after-a-restart`.
    RestartOfAStoreInMemory,
    /// The owner's read of what it was told, in `a-task-set-aside`.
    OwnersRead,
}

/// Every declared step, in the list's order.
pub const DECLARED: [Declared; 3] = [
    Declared::CouriersPassUnderAFault,
    Declared::RestartOfAStoreInMemory,
    Declared::OwnersRead,
];

impl Declared {
    /// Returns the journey it is a step of, by its name.
    #[must_use]
    pub const fn journey(self) -> &'static str {
        match self {
            Self::CouriersPassUnderAFault => "expiry-to-an-absent-sender",
            Self::RestartOfAStoreInMemory => "retry-after-a-restart",
            Self::OwnersRead => "a-task-set-aside",
        }
    }

    /// Returns the step, in its journey's words.
    #[must_use]
    pub const fn step(self) -> &'static str {
        match self {
            Self::CouriersPassUnderAFault => "the courier's pass under the fault",
            Self::RestartOfAStoreInMemory => "restart",
            Self::OwnersRead => "read what the owner was told",
        }
    }

    /// Returns why a run through a running munus may come to not built there.
    #[must_use]
    pub const fn why(self) -> &'static str {
        match self {
            Self::CouriersPassUnderAFault => {
                "the courier's pass is the server's own loop, which no call starts, so no fault can be armed in it through the server's interface"
            }
            Self::RestartOfAStoreInMemory => {
                "the driver starts the server with its store in memory, which keeps nothing across a start again; a start again over a kept directory is not built"
            }
            Self::OwnersRead => {
                "the server does not serve a read made as the owner, since the kernel's projection reads as a seat; the driver never reads around the server"
            }
        }
    }

    /// Returns the declared step that `run`, through a running munus, came to not built at; none
    /// where it came to anything else, went through another tier, or stopped at a step the list
    /// does not hold for its journey.
    #[must_use]
    pub fn of(run: &Run) -> Option<Self> {
        let Came::NotBuilt { step, .. } = &run.came else {
            return None;
        };
        DECLARED.into_iter().find(|declared| {
            run.tier == Tier::ThroughARunningMunus
                && declared.journey() == run.journey.word
                && declared.step() == *step
        })
    }
}

/// One run of a journey: through which tier, under what, and what it came to.
#[derive(Clone, Debug)]
pub struct Run {
    /// The journey.
    pub journey: &'static Journey,
    /// The tier of driver it went through.
    pub tier: Tier,
    /// What it was run under.
    pub under: Under,
    /// What it came to.
    pub came: Came,
}

/// Runs every journey written under each thing it runs under, each through a fresh driver that
/// `make` gives for it, and returns the runs in the kit's order.
pub fn run_each<D: Driver>(tier: Tier, mut make: impl FnMut(&Journey, Under) -> D) -> Vec<Run> {
    let mut runs = Vec::new();
    for journey in JOURNEYS {
        for under in journey.under {
            let mut driver = make(journey, *under);
            let came = (journey.run)(&mut driver, *under);
            runs.push(Run {
                journey,
                tier,
                under: *under,
                came,
            });
        }
    }
    runs
}

/// What the runs of one tier came to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// The runs.
    pub runs: usize,
    /// Those that held.
    pub held: usize,
    /// Those that broke.
    pub broke: usize,
    /// Those the driver could not make.
    pub not_built: usize,
}

/// Where an invariant of the first rung stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// A run of a journey that holds it broke.
    Broke,
    /// No run broke it, and a run of a journey that holds it held in each of these tiers.
    Shown(Vec<Tier>),
    /// No run of a journey that holds it held or broke.
    NotYetCounted,
}

/// The runs and the floors, ready to be written.
#[derive(Clone, Debug)]
pub struct Scoreboard {
    /// Every run, in any tier.
    pub runs: Vec<Run>,
    /// The floors, read from their files.
    pub floors: Floors,
}

impl Scoreboard {
    /// Returns what the runs of `tier` came to; none where the tier has no run.
    #[must_use]
    pub fn counts(&self, tier: Tier) -> Option<Counts> {
        let mut counts = Counts::default();
        for run in self.runs.iter().filter(|run| run.tier == tier) {
            counts.runs += 1;
            match run.came {
                Came::Held => counts.held += 1,
                Came::Broke { .. } => counts.broke += 1,
                Came::NotBuilt { .. } => counts.not_built += 1,
            }
        }
        (counts.runs > 0).then_some(counts)
    }

    /// Returns where `invariant` stands, by the runs of the journeys that hold it.
    #[must_use]
    pub fn standing(&self, invariant: Invariant) -> Standing {
        let holding = || {
            self.runs
                .iter()
                .filter(move |run| run.journey.holds.contains(&invariant))
        };
        if holding().any(|run| matches!(run.came, Came::Broke { .. })) {
            return Standing::Broke;
        }
        let tiers: Vec<Tier> = TIERS
            .into_iter()
            .filter(|tier| holding().any(|run| run.tier == *tier && run.came == Came::Held))
            .collect();
        if tiers.is_empty() {
            Standing::NotYetCounted
        } else {
            Standing::Shown(tiers)
        }
    }

    /// Returns the invariants of the first rung whose standing `keep` keeps, in the list's order.
    fn first_rung(&self, keep: impl Fn(&Standing) -> bool) -> Vec<Invariant> {
        FIRST_RUNG
            .iter()
            .map(|(invariant, _)| *invariant)
            .filter(|invariant| keep(&self.standing(*invariant)))
            .collect()
    }

    /// Returns the invariants of the first rung that a run broke.
    #[must_use]
    pub fn broke(&self) -> Vec<Invariant> {
        self.first_rung(|standing| *standing == Standing::Broke)
    }

    /// Returns the invariants of the first rung that a run of `tier` showed and none broke.
    #[must_use]
    pub fn shown(&self, tier: Tier) -> Vec<Invariant> {
        self.first_rung(|standing| match standing {
            Standing::Shown(tiers) => tiers.contains(&tier),
            Standing::Broke | Standing::NotYetCounted => false,
        })
    }

    /// Returns each run through a running munus that came to not built at a step that
    /// [`DECLARED`] does not hold for its journey, in the runs' order.
    #[must_use]
    pub fn undeclared(&self) -> Vec<&Run> {
        (self.runs.iter())
            .filter(|run| {
                run.tier == Tier::ThroughARunningMunus
                    && matches!(run.came, Came::NotBuilt { .. })
                    && Declared::of(run).is_none()
            })
            .collect()
    }

    /// Returns the invariants of the first rung that no run has shown or broken.
    #[must_use]
    pub fn not_yet_counted(&self) -> Vec<Invariant> {
        self.first_rung(|standing| *standing == Standing::NotYetCounted)
    }
}
