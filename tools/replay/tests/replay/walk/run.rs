// SPDX-License-Identifier: Apache-2.0
//! A run of walks: the command line it takes, the exit of what it said, and the judge it replays
//! each walk with, which reads the kernel's state at the newest step against the fold from the
//! start.

use std::path::PathBuf;

use kernel::shape::ledger::Name;
use replay::driver::{Built, Driver, Fault, Observation};
use replay::form::Query;
use replay::kernel::{Kernel, KernelDriver};
use replay::names::Mismatch;
use replay::replay::Replayed;
use replay::walk::run::{Asked, Said, exit, judge};
use serde_json::{Map, Value};

use crate::walk::{Planted, recorded};

/// The command line of a run of walks, its words split at each space.
fn read(line: &str) -> Result<Asked, String> {
    let words: Vec<String> = line.split(' ').map(str::to_owned).collect();
    Asked::read(&words)
}

/// What every refused command line's fix says.
const FIX: &str = " — fix: Give `--walk FIRST[-LAST] --steps N --record FOLDER`, the seeds from the first to the last, the last no smaller than the first.";

/// A run's command line is read whatever the order of its flags, one seed as a range of one, and
/// each command line it does not take is refused with why.
///
/// Scenario: a table of command lines of a run of walks: seeds 5 to 9 of 60 steps into `walks`;
/// one seed, its flags in another order; the range `5-5`; seeds that run back, by four and by
/// one; walks of 0 steps; no folder; a word beyond the flags; seeds that are no numbers; and no
/// number of steps. What varies is the line.
///
/// Expected behavior:
/// - the first three are read as their seeds, their steps and their folder, `5-5` as the one
///   seed 5;
/// - each other is refused, with why and the one fix.
#[test]
fn a_run_s_command_line_is_read_and_each_it_does_not_take_is_refused() {
    let asked = |first, last, steps, record: &str| Asked {
        first,
        last,
        steps,
        record: PathBuf::from(record),
    };
    let refused = |why: &str| Err(format!("{why}.{FIX}"));

    assert_eq!(
        read("--walk 5-9 --steps 60 --record walks"),
        Ok(asked(5, 9, 60, "walks"))
    );
    assert_eq!(
        read("--record out --steps 3 --walk 7"),
        Ok(asked(7, 7, 3, "out"))
    );
    assert_eq!(
        read("--walk 5-5 --steps 60 --record walks"),
        Ok(asked(5, 5, 60, "walks"))
    );
    assert_eq!(
        read("--walk 9-5 --steps 60 --record walks"),
        refused("The seeds `9-5` run back, from 9 to 5")
    );
    assert_eq!(
        read("--walk 6-5 --steps 60 --record walks"),
        refused("The seeds `6-5` run back, from 6 to 5")
    );
    assert_eq!(
        read("--walk 5-9 --steps 0 --record walks"),
        refused("The walks are of 0 steps, so none would walk anything")
    );
    assert_eq!(
        read("--walk 5-9 --steps 60"),
        refused("The command line names no folder to write the walks to")
    );
    assert_eq!(
        read("--walk 5-9 --steps 60 --record walks again"),
        refused("The word `again` is no part of a run of walks")
    );
    assert_eq!(
        read("--walk five --steps 60 --record walks"),
        refused("The seeds `five` are no numbers")
    );
    assert_eq!(
        read("--walk 5 --record walks"),
        refused("The command line names no number of steps")
    );
}

/// A run's exit is 0 where no walk differed, 1 where one did, and 2 where the model could not be
/// run.
///
/// Scenario: a run that said nothing but notes; one that said a finding; and one that failed, its
/// model not started (§13).
///
/// Expected behavior:
/// - their exits are 0, 1 and 2.
#[test]
fn a_run_s_exit_is_0_where_none_differed_1_where_one_did_and_2_where_the_model_failed() {
    let notes = Said {
        findings: Vec::new(),
        notes: vec!["the walk's seeds are 1 to 1, of 6 steps each".to_owned()],
    };
    let found = Said {
        findings: vec!["[replay] walks/walk-1.jsonl:3: The walk of seed 1 differed.".to_owned()],
        ..notes.clone()
    };

    assert_eq!(
        [
            exit(&Ok(notes)),
            exit(&Ok(found)),
            exit(&Err(Fault("the model cannot be started".to_owned())))
        ],
        [0, 1, 2]
    );
}

/// Makes the role `agent` one whose seats are not keys.
fn agent_not_keys(space: &mut Kernel) {
    if let Some(role) = space.state.roles.get_mut(&Name("agent".to_owned())) {
        role.keys = false;
    }
}

/// The kernel's driver, with the state its first step leaves wrong and every later step's right:
/// a fault that comes and goes before the newest step.
#[derive(Clone, Copy, Debug, Default)]
struct Passing {
    taken: u64,
}

impl Driver for Passing {
    type State = Kernel;

    fn new(&mut self, settings: &Map<String, Value>) -> Result<Built<Kernel>, Fault> {
        self.taken = 0;
        KernelDriver.new(settings)
    }

    fn step(
        &mut self,
        mut space: Kernel,
        input: &Map<String, Value>,
    ) -> Result<Built<(Kernel, Observation)>, Fault> {
        if self.taken == 1
            && let Some(role) = space.state.roles.get_mut(&Name("agent".to_owned()))
        {
            role.keys = true;
        }
        let taken = KernelDriver.step(space, input)?;
        let Built::Answered((mut after, observed)) = taken else {
            return Ok(taken);
        };
        self.taken = self.taken.saturating_add(1);
        if self.taken == 1 {
            agent_not_keys(&mut after);
        }
        Ok(Built::Answered((after, observed)))
    }

    fn read(&mut self, space: &Kernel, query: &Query) -> Result<Built<Value>, Fault> {
        KernelDriver.read(space, query)
    }
}

/// The judge a run replays each walk with reads the kernel's state at the newest step, and only
/// there.
///
/// Scenario: the first 8 steps of the walk recorded with the seed 15, replayed by the run's own
/// judge as a run replays the vector made so far: once by a driver that plants a role whose seats
/// are no keys into the state the newest step, 8, leaves; once by one that plants it at step 1
/// and puts it right at step 2, before the steps the judge reads (§13).
///
/// Expected behavior:
/// - the fault at the newest step is found there, the fold from the start differing in its roles;
/// - the fault put right before the newest step is not read, and the vector passes.
#[test]
fn the_run_s_judge_reads_the_state_at_the_newest_step_and_only_there() {
    let mut vector = recorded(15);
    vector.steps.truncate(8);

    let newest = judge(Planted::state(8, agent_not_keys), &vector);
    let earlier = judge(Passing::default(), &vector);

    assert_eq!(
        newest,
        Replayed::Failed {
            line: 9,
            mismatch: Mismatch {
                at: "step 8 state".to_owned(),
                why: "the kernel's state is not the fold of its verdicts from the start: its roles differ".to_owned(),
            },
        }
    );
    assert_eq!(earlier, Replayed::Passed { steps: 8 });
}
